package org.orelauncher.android.runtime

import android.app.Service
import android.content.Intent
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.IBinder
import android.os.Process
import android.util.Log
import org.json.JSONObject
import org.orelauncher.android.bridge.BridgeProtocol
import org.orelauncher.android.bridge.GameProcessLink
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.util.concurrent.Executors

/**
 * Isolated `:worker` process Service dedicated to running short-lived Forge / NeoForge
 * installer processors via Android OpenJDK JNI (`JreLauncher.launchHeadlessJvm`).
 */
class HeadlessJavaService : Service() {
    private val workerExecutor = Executors.newSingleThreadExecutor()

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val sessionId = intent?.getStringExtra(GameProcessLink.EXTRA_SESSION_ID)
        val linkSockPath = intent?.getStringExtra(GameProcessLink.EXTRA_LINK_SOCK)
        if (sessionId.isNullOrBlank() || linkSockPath.isNullOrBlank()) {
            stopSelf(startId)
            return START_NOT_STICKY
        }

        workerExecutor.execute {
            try {
                LocalSocket().use { sock ->
                    sock.connect(LocalSocketAddress(linkSockPath, LocalSocketAddress.Namespace.FILESYSTEM))
                    val writer = BufferedWriter(OutputStreamWriter(sock.outputStream, StandardCharsets.UTF_8))
                    val reader = BufferedReader(InputStreamReader(sock.inputStream, StandardCharsets.UTF_8))

                    writer.write(
                        JSONObject()
                            .put("type", "claim_headless")
                            .put("session_id", sessionId)
                            .toString(),
                    )
                    writer.newLine()
                    writer.flush()

                    val payloadRaw = reader.readLine()
                        ?: throw IllegalStateException("GameProcessLink closed before headless payload")
                    val payloadMsg = JSONObject(payloadRaw)
                    if (payloadMsg.optString("type") != "headless_payload") {
                        throw IllegalStateException(
                            payloadMsg.optString("message", "headless payload rejected"),
                        )
                    }

                    val request = BridgeProtocol.HeadlessJavaRequest.fromJson(
                        payloadMsg.getJSONObject("payload"),
                    )
                    Log.i(TAG, "Claimed :worker headless session for mainClass=${request.mainClass}")

                    val result = JreLauncher.launchHeadlessJvm(applicationContext, request)

                    writer.write(
                        JSONObject()
                            .put("type", "headless_exited")
                            .put("exit_code", result.exitCode ?: JSONObject.NULL)
                            .put("stdout", result.stdout)
                            .put("stderr", result.stderr)
                            .put("error", result.error ?: JSONObject.NULL)
                            .toString(),
                    )
                    writer.newLine()
                    writer.flush()
                }
            } catch (e: Exception) {
                Log.e(TAG, "HeadlessJavaService execution failed: ${e.message}")
            } finally {
                stopSelf(startId)
                // Reclaim isolated :worker process cleanly after single-shot JVM execution.
                Process.killProcess(Process.myPid())
            }
        }
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        workerExecutor.shutdownNow()
        super.onDestroy()
    }

    companion object {
        private const val TAG = "OreHeadlessWorker"
    }
}
