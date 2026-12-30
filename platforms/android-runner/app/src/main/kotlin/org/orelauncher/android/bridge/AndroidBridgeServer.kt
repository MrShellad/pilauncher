package org.orelauncher.android.bridge

import android.content.Context
import android.content.Intent
import android.net.LocalServerSocket
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.Process
import android.system.Os
import android.util.Log
import org.json.JSONObject
import org.orelauncher.android.runtime.GameActivity
import org.orelauncher.android.runtime.HeadlessJavaService
import org.orelauncher.android.runtime.RendererRegistry
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.File
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.security.MessageDigest
import java.security.SecureRandom
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Main-process private Unix Domain Socket NDJSON server (`<filesDir>/run/android-bridge.sock`)
 * serving Rust's `AndroidBridgeClient`.
 *
 * Security controls:
 * 1. Lives inside `0700` app-private directory with `0600` socket permissions.
 * 2. Enforces kernel `SO_PEERCRED` (`peerCredentials.uid == Process.myUid()`).
 * 3. Requires per-launch 256-bit `ORE_ANDROID_BRIDGE_TOKEN` checked in constant time.
 * 4. Never writes raw JVM/game args or tokens to logcat or Android `Intent`s.
 */
class AndroidBridgeServer(
    private val appContext: Context,
    private val runDir: File,
    private val onInputMutedChanged: (Boolean) -> Unit = {},
) {
    private val random = SecureRandom()
    private val executor: ExecutorService = Executors.newCachedThreadPool()
    private val running = AtomicBoolean(false)

    val socketFile: File = File(runDir, "android-bridge.sock")
    val authToken: String = generateToken()
    private val gameLink = GameProcessLink(File(runDir, "game-link.sock"))
    private val gamepadSubscribers = CopyOnWriteArrayList<GamepadSubscriber>()

    private class GamepadSubscriber(
        val sendFrame: (String) -> Boolean,
        val closedLatch: CountDownLatch = CountDownLatch(1),
    )

    @Volatile
    private var serverSocket: LocalServerSocket? = null

    @Volatile
    private var boundSocket: LocalSocket? = null

    fun start() {
        if (!running.compareAndSet(false, true)) return
        if (!runDir.exists()) runDir.mkdirs()
        runCatching { Os.chmod(runDir.absolutePath, 0x1c0) } // 0700

        gameLink.start()

        if (socketFile.exists()) socketFile.delete()
        val local = LocalSocket()
        local.bind(LocalSocketAddress(socketFile.absolutePath, LocalSocketAddress.Namespace.FILESYSTEM))
        Os.listen(local.fileDescriptor, 16)
        runCatching { Os.chmod(socketFile.absolutePath, 0x180) } // 0600
        boundSocket = local
        val server = LocalServerSocket(local.fileDescriptor)
        serverSocket = server

        executor.execute {
            while (running.get()) {
                val client = try {
                    server.accept()
                } catch (e: Exception) {
                    if (running.get()) {
                        Log.w(TAG, "Bridge accept loop ended: ${e.message}")
                    }
                    break
                }
                executor.execute { handleRustClient(client) }
            }
        }
        Log.i(TAG, "AndroidBridgeServer ready (protocol v${BridgeProtocol.PROTOCOL_VERSION})")
    }

    fun stop() {
        running.set(false)
        gamepadSubscribers.forEach { it.closedLatch.countDown() }
        gamepadSubscribers.clear()
        runCatching { serverSocket?.close() }
        runCatching { boundSocket?.close() }
        if (socketFile.exists()) socketFile.delete()
        gameLink.stop()
        executor.shutdownNow()
    }

    /**
     * Pushes a physical controller event from `LauncherActivity` to all subscribed Rust
     * `ore-input` listeners without blocking the Android UI thread.
     */
    fun publishGamepadEvent(deviceName: String, kind: String, code: Int, value: Float) {
        if (gamepadSubscribers.isEmpty()) return
        val frame = BridgeProtocol.gamepadEvent(deviceName, kind, code, value)
        executor.execute {
            val dead = mutableListOf<GamepadSubscriber>()
            for (sub in gamepadSubscribers) {
                if (!sub.sendFrame(frame)) {
                    dead.add(sub)
                }
            }
            if (dead.isNotEmpty()) {
                dead.forEach { it.closedLatch.countDown() }
                gamepadSubscribers.removeAll(dead.toSet())
            }
        }
    }

    private fun handleRustClient(client: LocalSocket) {
        client.use { sock ->
            val peerUid = runCatching { sock.peerCredentials.uid }.getOrNull()
            if (peerUid != Process.myUid()) {
                Log.w(TAG, "Rejected bridge connection from foreign UID=$peerUid")
                return
            }

            val reader = BufferedReader(InputStreamReader(sock.inputStream, StandardCharsets.UTF_8))
            val writer = BufferedWriter(OutputStreamWriter(sock.outputStream, StandardCharsets.UTF_8))
            val writeLock = Any()

            fun sendFrameChecked(jsonLine: String): Boolean = synchronized(writeLock) {
                runCatching {
                    writer.write(jsonLine)
                    writer.newLine()
                    writer.flush()
                    true
                }.getOrDefault(false)
            }

            fun sendFrame(jsonLine: String) {
                sendFrameChecked(jsonLine)
            }

            val helloRaw = reader.readLine() ?: return
            val helloObj = runCatching { JSONObject(helloRaw) }.getOrNull()
            if (helloObj == null || helloObj.optString("type") != "hello") {
                sendFrame(BridgeProtocol.helloAck(ok = false, error = "expected hello frame"))
                return
            }
            val provided = helloObj.optString("token", "")
            val authorized = MessageDigest.isEqual(
                provided.toByteArray(StandardCharsets.UTF_8),
                authToken.toByteArray(StandardCharsets.UTF_8),
            )
            if (!authorized) {
                sendFrame(BridgeProtocol.helloAck(ok = false, error = "invalid bridge token"))
                return
            }
            sendFrame(BridgeProtocol.helloAck(ok = true))

            val reqRaw = reader.readLine() ?: return
            val reqObj = runCatching { JSONObject(reqRaw) }.getOrNull()
            if (reqObj == null) {
                sendFrame(BridgeProtocol.error("malformed JSON request"))
                return
            }

            when (reqObj.optString("type", "")) {
                "spawn_game" -> handleSpawnGame(reqObj, ::sendFrame)
                "terminate_game" -> handleTerminateGame(reqObj, ::sendFrame)
                "run_headless_java" -> handleRunHeadless(reqObj, ::sendFrame)
                "list_renderers" -> {
                    val reqId = reqObj.optString("request_id", "")
                    val renderers = RendererRegistry.listRenderers(appContext)
                    sendFrame(BridgeProtocol.renderersList(reqId, renderers))
                }
                "set_launcher_input_muted" -> {
                    val muted = reqObj.optBoolean("muted", false)
                    onInputMutedChanged(muted)
                }
                "subscribe_gamepad" -> {
                    val sub = GamepadSubscriber(sendFrame = ::sendFrameChecked)
                    gamepadSubscribers.add(sub)
                    try {
                        sub.closedLatch.await()
                    } catch (_: InterruptedException) {
                        // Server stopping.
                    } finally {
                        gamepadSubscribers.remove(sub)
                    }
                }
                else -> sendFrame(BridgeProtocol.error("unsupported bridge command"))
            }
        }
    }

    private fun handleSpawnGame(reqObj: JSONObject, sendFrame: (String) -> Unit) {
        val req = try {
            BridgeProtocol.SpawnGameRequest.fromJson(reqObj)
        } catch (e: Exception) {
            sendFrame(BridgeProtocol.error("invalid spawn_game payload: ${e.message}"))
            return
        }

        Log.i(
            TAG,
            "Spawning :game for instance=${req.instanceId} renderer=${req.rendererId} " +
                "scale=${req.resolutionScalePct}% redactedArgs=${req.spec.redactedArgs.size}",
        )

        val finishedLatch = CountDownLatch(1)
        val sessionId = gameLink.registerGameSession(
            req,
            object : GameProcessLink.GameSessionListener {
                override fun onStarted(pid: Int?) {
                    sendFrame(BridgeProtocol.gameStarted(req.requestId, req.instanceId, pid))
                }

                override fun onLog(stream: String, line: String) {
                    sendFrame(BridgeProtocol.gameLog(req.instanceId, stream, line))
                }

                override fun onExited(exitCode: Int?, signal: Int?, oomKilled: Boolean) {
                    sendFrame(BridgeProtocol.gameExited(req.instanceId, exitCode, signal, oomKilled))
                    finishedLatch.countDown()
                }
            },
        )

        try {
            // Security invariant: Intent contains ONLY single-use session_id & private socket path.
            val intent = Intent(appContext, GameActivity::class.java).apply {
                addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                putExtra(GameProcessLink.EXTRA_SESSION_ID, sessionId)
                putExtra(GameProcessLink.EXTRA_LINK_SOCK, gameLink.socketPath)
            }
            appContext.startActivity(intent)
        } catch (e: Exception) {
            gameLink.cancelGameSessionBeforeStart(sessionId, req.instanceId)
            sendFrame(BridgeProtocol.error("failed to start GameActivity: ${e.message}", req.requestId))
            return
        }

        // Hold this bridge stream open so `game_log` and `game_exited` stream cleanly back to Rust.
        runCatching { finishedLatch.await() }
    }

    private fun handleTerminateGame(reqObj: JSONObject, sendFrame: (String) -> Unit) {
        val reqId = reqObj.optString("request_id", "")
        val instanceId = reqObj.optString("instance_id", "")
        val ok = gameLink.terminateInstance(instanceId)
        sendFrame(
            BridgeProtocol.terminateAck(
                requestId = reqId,
                instanceId = instanceId,
                ok = ok,
                error = if (ok) null else "no active :game process found for instance",
            ),
        )
    }

    private fun handleRunHeadless(reqObj: JSONObject, sendFrame: (String) -> Unit) {
        val req = try {
            BridgeProtocol.HeadlessJavaRequest.fromJson(reqObj)
        } catch (e: Exception) {
            sendFrame(BridgeProtocol.error("invalid run_headless_java payload: ${e.message}"))
            return
        }

        Log.i(TAG, "Dispatching :worker headless Java mainClass=${req.mainClass}")
        val doneLatch = CountDownLatch(1)
        val sessionId = gameLink.registerHeadlessSession(
            req,
            object : GameProcessLink.HeadlessSessionListener {
                override fun onCompleted(
                    exitCode: Int?,
                    stdout: String,
                    stderr: String,
                    error: String?,
                ) {
                    sendFrame(
                        BridgeProtocol.headlessExited(
                            requestId = req.requestId,
                            exitCode = exitCode,
                            stdout = stdout,
                            stderr = stderr,
                            error = error,
                        ),
                    )
                    doneLatch.countDown()
                }
            },
        )

        try {
            val intent = Intent(appContext, HeadlessJavaService::class.java).apply {
                putExtra(GameProcessLink.EXTRA_SESSION_ID, sessionId)
                putExtra(GameProcessLink.EXTRA_LINK_SOCK, gameLink.socketPath)
            }
            appContext.startService(intent)
        } catch (e: Exception) {
            sendFrame(
                BridgeProtocol.headlessExited(
                    requestId = req.requestId,
                    exitCode = null,
                    stdout = "",
                    stderr = "",
                    error = "failed to start HeadlessJavaService: ${e.message}",
                ),
            )
            return
        }

        runCatching { doneLatch.await() }
    }

    private fun generateToken(): String {
        val bytes = ByteArray(32)
        random.nextBytes(bytes)
        return bytes.joinToString("") { "%02x".format(it) }
    }

    companion object {
        private const val TAG = "OreAndroidBridge"
    }
}
