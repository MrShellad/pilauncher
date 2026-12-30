package org.orelauncher.android.bridge

import android.net.LocalServerSocket
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.Process
import android.system.Os
import android.util.Log
import org.json.JSONObject
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.File
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.security.SecureRandom
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Private Main-Process <-> `:game` / `:worker` IPC hub over an app-private filesystem UDS
 * (`<filesDir>/run/game-link.sock`, verified by kernel `SO_PEERCRED` UID + one-time 256-bit
 * `session_id`).
 *
 * Security guarantee: Launch payloads containing `--accessToken` NEVER touch Android `Intent`
 * extras; `:game` receives ONLY `session_id`, fetches the payload once over this private socket,
 * and the payload is immediately wiped from main-process memory.
 */
class GameProcessLink(
    private val socketFile: File,
) {
    interface GameSessionListener {
        fun onStarted(pid: Int?)
        fun onLog(stream: String, line: String)
        fun onExited(exitCode: Int?, signal: Int?, oomKilled: Boolean)
    }

    interface HeadlessSessionListener {
        fun onCompleted(exitCode: Int?, stdout: String, stderr: String, error: String?)
    }

    private class PendingGameSession(
        val instanceId: String,
        var payloadJson: JSONObject?,
        val listener: GameSessionListener,
        @Volatile var pid: Int? = null,
        val exited: AtomicBoolean = AtomicBoolean(false),
    )

    private class PendingHeadlessSession(
        var payloadJson: JSONObject?,
        val listener: HeadlessSessionListener,
        val finished: AtomicBoolean = AtomicBoolean(false),
    )

    private val random = SecureRandom()
    private val executor: ExecutorService = Executors.newCachedThreadPool()
    private val running = AtomicBoolean(false)

    private val gameSessions = ConcurrentHashMap<String, PendingGameSession>()
    private val activeInstanceToSession = ConcurrentHashMap<String, String>()
    private val headlessSessions = ConcurrentHashMap<String, PendingHeadlessSession>()

    @Volatile
    private var serverSocket: LocalServerSocket? = null

    @Volatile
    private var boundSocket: LocalSocket? = null

    val socketPath: String
        get() = socketFile.absolutePath

    fun start() {
        if (!running.compareAndSet(false, true)) return
        val parent = socketFile.parentFile
        if (parent != null && !parent.exists()) {
            parent.mkdirs()
        }
        if (parent != null) {
            runCatching { Os.chmod(parent.absolutePath, 0x1c0) } // 0700
        }
        if (socketFile.exists()) {
            socketFile.delete()
        }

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
                        Log.w(TAG, "GameProcessLink accept interrupted: ${e.message}")
                    }
                    break
                }
                executor.execute { handleChildClient(client) }
            }
        }
        Log.i(TAG, "GameProcessLink listening on private UDS")
    }

    fun registerGameSession(
        request: BridgeProtocol.SpawnGameRequest,
        listener: GameSessionListener,
    ): String {
        val sessionId = generateSessionId()
        gameSessions[sessionId] = PendingGameSession(
            instanceId = request.instanceId,
            payloadJson = request.toChildPayloadJson(),
            listener = listener,
        )
        activeInstanceToSession[request.instanceId] = sessionId
        return sessionId
    }

    fun registerHeadlessSession(
        request: BridgeProtocol.HeadlessJavaRequest,
        listener: HeadlessSessionListener,
    ): String {
        val sessionId = generateSessionId()
        headlessSessions[sessionId] = PendingHeadlessSession(
            payloadJson = request.toChildPayloadJson(),
            listener = listener,
        )
        return sessionId
    }

    fun cancelGameSessionBeforeStart(sessionId: String, instanceId: String) {
        gameSessions.remove(sessionId)
        activeInstanceToSession.remove(instanceId, sessionId)
    }

    fun terminateInstance(instanceId: String): Boolean {
        val sessionId = activeInstanceToSession[instanceId] ?: return false
        val session = gameSessions[sessionId] ?: return false
        val pid = session.pid ?: return false
        if (pid == Process.myPid()) return false
        Log.i(TAG, "Terminating :game process pid=$pid for instance=$instanceId")
        Process.killProcess(pid)
        return true
    }

    fun stop() {
        running.set(false)
        runCatching { serverSocket?.close() }
        runCatching { boundSocket?.close() }
        if (socketFile.exists()) {
            socketFile.delete()
        }
        executor.shutdownNow()
    }

    private fun handleChildClient(client: LocalSocket) {
        client.use { sock ->
            val peerUid = runCatching { sock.peerCredentials.uid }.getOrNull()
            if (peerUid != Process.myUid()) {
                Log.w(TAG, "Rejected GameProcessLink connection from foreign UID=$peerUid")
                return
            }

            val reader = BufferedReader(InputStreamReader(sock.inputStream, StandardCharsets.UTF_8))
            val writer = BufferedWriter(OutputStreamWriter(sock.outputStream, StandardCharsets.UTF_8))

            val firstLine = reader.readLine() ?: return
            val hello = runCatching { JSONObject(firstLine) }.getOrNull() ?: return
            val kind = hello.optString("type", "")
            val sessionId = hello.optString("session_id", "")

            when (kind) {
                "claim_game" -> handleGameChild(sessionId, reader, writer)
                "claim_headless" -> handleHeadlessChild(sessionId, reader, writer)
                else -> {
                    writeLine(writer, JSONObject().put("type", "error").put("message", "unknown child handshake"))
                }
            }
        }
    }

    private fun handleGameChild(
        sessionId: String,
        reader: BufferedReader,
        writer: BufferedWriter,
    ) {
        val session = gameSessions[sessionId]
        val payload = synchronized(this) {
            val p = session?.payloadJson
            if (session != null) {
                session.payloadJson = null // Single-use: wipe token payload from main process immediately.
            }
            p
        }
        if (session == null || payload == null) {
            writeLine(writer, JSONObject().put("type", "error").put("message", "invalid or already claimed session"))
            return
        }

        writeLine(writer, JSONObject().put("type", "launch_payload").put("payload", payload))

        try {
            while (true) {
                val line = reader.readLine() ?: break
                val msg = runCatching { JSONObject(line) }.getOrNull() ?: continue
                when (msg.optString("type", "")) {
                    "game_started" -> {
                        val pid = if (msg.has("pid") && !msg.isNull("pid")) msg.optInt("pid") else null
                        session.pid = pid
                        session.listener.onStarted(pid)
                    }
                    "game_log" -> {
                        val stream = msg.optString("stream", "stdout")
                        val text = msg.optString("line", "")
                        session.listener.onLog(stream, text)
                    }
                    "game_exited" -> {
                        if (session.exited.compareAndSet(false, true)) {
                            val code = if (msg.has("exit_code") && !msg.isNull("exit_code")) {
                                msg.optInt("exit_code")
                            } else {
                                null
                            }
                            val sig = if (msg.has("signal") && !msg.isNull("signal")) {
                                msg.optInt("signal")
                            } else {
                                null
                            }
                            val oom = msg.optBoolean("oom_killed", false)
                            session.listener.onExited(code, sig, oom)
                        }
                        break
                    }
                }
            }
        } finally {
            gameSessions.remove(sessionId)
            activeInstanceToSession.remove(session.instanceId, sessionId)
            if (session.exited.compareAndSet(false, true)) {
                // Child socket dropped abruptly (SIGKILL / Android LMK / native crash).
                session.listener.onExited(exitCode = null, signal = 9, oomKilled = true)
            }
        }
    }

    private fun handleHeadlessChild(
        sessionId: String,
        reader: BufferedReader,
        writer: BufferedWriter,
    ) {
        val session = headlessSessions[sessionId]
        val payload = synchronized(this) {
            val p = session?.payloadJson
            if (session != null) {
                session.payloadJson = null
            }
            p
        }
        if (session == null || payload == null) {
            writeLine(writer, JSONObject().put("type", "error").put("message", "invalid headless session"))
            return
        }

        writeLine(writer, JSONObject().put("type", "headless_payload").put("payload", payload))

        try {
            val line = reader.readLine()
            val msg = line?.let { runCatching { JSONObject(it) }.getOrNull() }
            if (msg != null && msg.optString("type") == "headless_exited") {
                if (session.finished.compareAndSet(false, true)) {
                    val code = if (msg.has("exit_code") && !msg.isNull("exit_code")) {
                        msg.optInt("exit_code")
                    } else {
                        null
                    }
                    session.listener.onCompleted(
                        exitCode = code,
                        stdout = msg.optString("stdout", ""),
                        stderr = msg.optString("stderr", ""),
                        error = if (msg.has("error") && !msg.isNull("error")) {
                            msg.optString("error")
                        } else {
                            null
                        },
                    )
                }
            }
        } finally {
            headlessSessions.remove(sessionId)
            if (session.finished.compareAndSet(false, true)) {
                session.listener.onCompleted(
                    exitCode = null,
                    stdout = "",
                    stderr = "",
                    error = "Android :worker process disconnected unexpectedly",
                )
            }
        }
    }

    private fun writeLine(writer: BufferedWriter, obj: JSONObject) {
        writer.write(obj.toString())
        writer.newLine()
        writer.flush()
    }

    private fun generateSessionId(): String {
        val bytes = ByteArray(32)
        random.nextBytes(bytes)
        return bytes.joinToString("") { "%02x".format(it) }
    }

    companion object {
        private const val TAG = "OreGameProcessLink"
        const val EXTRA_SESSION_ID = "org.orelauncher.android.extra.SESSION_ID"
        const val EXTRA_LINK_SOCK = "org.orelauncher.android.extra.LINK_SOCK"
    }
}
