package org.orelauncher.android.runtime

import android.app.Activity
import android.content.Context
import android.graphics.Color
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.Bundle
import android.os.Process
import android.util.Log
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import org.json.JSONObject
import org.orelauncher.android.bridge.BridgeProtocol
import org.orelauncher.android.bridge.GameProcessLink
import org.orelauncher.android.controls.ControlLayoutCodec
import org.orelauncher.android.controls.ControlOverlayView
import org.orelauncher.android.controls.GamepadInputHandler
import org.orelauncher.android.controls.NativeLwjglControlBridge
import org.orelauncher.android.controls.PointerCaptureHandler
import org.orelauncher.android.controls.TouchControllerBridge
import java.io.BufferedReader
import java.io.BufferedWriter
import java.io.File
import java.io.InputStreamReader
import java.io.OutputStreamWriter
import java.nio.charset.StandardCharsets
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Isolated `:game` process Activity hosting Minecraft Java Edition's `SurfaceView`,
 * OpenJDK JNI launcher (`JreLauncher`), OreUI virtual touch controls (`ControlOverlayView`),
 * Android 8+ PointerCapture KBM handler, dual-track physical gamepad handler, and optional
 * `TouchController` multi-touch proxy bridge.
 *
 * Security invariant: receives ONLY a single-use `session_id` + private UDS path via `Intent`,
 * claims the launch payload once over `GameProcessLink`, streams logs back to the main process,
 * and guarantees clean `game_exited` reporting on exit.
 */
class GameActivity : Activity() {
    private val ioExecutor = Executors.newSingleThreadExecutor()
    private val jvmExecutor = Executors.newSingleThreadExecutor()
    private val exitReported = AtomicBoolean(false)
    private val jvmStarted = AtomicBoolean(false)

    @Volatile
    private var linkSocket: LocalSocket? = null

    @Volatile
    private var linkWriter: BufferedWriter? = null

    @Volatile
    private var claimedRequest: BridgeProtocol.SpawnGameRequest? = null

    @Volatile
    private var surfaceReady = false

    @Volatile
    private var surfaceWidth = 0

    @Volatile
    private var surfaceHeight = 0

    private lateinit var rootLayout: FrameLayout
    private lateinit var surfaceView: SurfaceView
    private lateinit var statusLabel: TextView
    private lateinit var fallbackHud: LinearLayout

    private lateinit var controlBridge: NativeLwjglControlBridge
    private var overlayView: ControlOverlayView? = null
    private var pointerCaptureHandler: PointerCaptureHandler? = null
    private var gamepadHandler: GamepadInputHandler? = null
    private var touchControllerBridge: TouchControllerBridge? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enterImmersiveMode()

        val sessionId = intent?.getStringExtra(GameProcessLink.EXTRA_SESSION_ID)
        val linkSockPath = intent?.getStringExtra(GameProcessLink.EXTRA_LINK_SOCK)
        if (sessionId.isNullOrBlank() || linkSockPath.isNullOrBlank()) {
            Log.e(TAG, "GameActivity launched without valid session handshake extras")
            finish()
            return
        }

        controlBridge = NativeLwjglControlBridge { diag ->
            sendGameLog("launcher", "Control event: $diag")
        }

        rootLayout = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
        }

        surfaceView = SurfaceView(this)
        surfaceView.holder.addCallback(object : SurfaceHolder.Callback {
            override fun surfaceCreated(holder: SurfaceHolder) {
                surfaceReady = true
                val req = claimedRequest
                val scalePct = req?.resolutionScalePct ?: 100
                val rawW = surfaceView.width.coerceAtLeast(1)
                val rawH = surfaceView.height.coerceAtLeast(1)
                applyResolutionScale(holder, rawW, rawH, scalePct)
                JreLauncher.updateSurface(holder.surface, surfaceWidth, surfaceHeight)
                sendGameLog(
                    "launcher",
                    "Android :game SurfaceView created (pid=${Process.myPid()}, ${surfaceWidth}x${surfaceHeight})",
                )
                maybeStartJvm()
            }

            override fun surfaceChanged(holder: SurfaceHolder, format: Int, width: Int, height: Int) {
                surfaceWidth = width
                surfaceHeight = height
                JreLauncher.updateSurface(holder.surface, width, height)
            }

            override fun surfaceDestroyed(holder: SurfaceHolder) {
                surfaceReady = false
                JreLauncher.updateSurface(null, 0, 0)
                sendGameLog("launcher", "Android :game surface destroyed")
            }
        })
        rootLayout.addView(
            surfaceView,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            ),
        )

        pointerCaptureHandler = PointerCaptureHandler(
            targetView = surfaceView,
            sink = controlBridge,
            onHardwarePointerActive = {
                runOnUiThread { overlayView?.setAutoHiddenForGamepad(true) }
            },
        ).also { it.attach() }

        // Fallback verification HUD shown only while handshaking or when OpenJDK/LWJGL native
        // artifacts have not yet been staged on the device.
        fallbackHud = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            setPadding(48, 32, 48, 32)
            setBackgroundColor(Color.argb(190, 30, 30, 31))
        }
        statusLabel = TextView(this).apply {
            text = "OreLauncher :game process handshaking..."
            setTextColor(Color.WHITE)
            textSize = 15f
            gravity = Gravity.CENTER
        }
        val logButton = Button(this).apply {
            text = "Send Test Log to OreLauncher"
            setOnClickListener {
                sendGameLog("stdout", "[OreLauncher :game] Heartbeat test log from pid=${Process.myPid()}")
            }
        }
        val exitButton = Button(this).apply {
            text = "Exit :game Process (Code 0)"
            setOnClickListener {
                reportExitAndFinish(exitCode = 0)
            }
        }
        fallbackHud.addView(statusLabel)
        fallbackHud.addView(logButton)
        fallbackHud.addView(exitButton)

        rootLayout.addView(
            fallbackHud,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.WRAP_CONTENT,
                FrameLayout.LayoutParams.WRAP_CONTENT,
                Gravity.CENTER,
            ),
        )
        setContentView(rootLayout)

        connectAndClaimSession(linkSockPath, sessionId)
    }

    private fun applyResolutionScale(holder: SurfaceHolder, rawW: Int, rawH: Int, scalePct: Int) {
        val clamped = scalePct.coerceIn(50, 100)
        val scaledW = ((rawW * clamped) / 100).coerceAtLeast(320)
        val scaledH = ((rawH * clamped) / 100).coerceAtLeast(240)
        surfaceWidth = scaledW
        surfaceHeight = scaledH
        if (clamped < 100) {
            holder.setFixedSize(scaledW, scaledH)
        }
    }

    private fun attachControlsForSession(req: BridgeProtocol.SpawnGameRequest) {
        val layoutFile = File(filesDir, "controls/default-layout.json")
        val layout = ControlLayoutCodec.loadOrDefault(layoutFile)

        if (req.controlMode != "touch_controller") {
            val overlay = ControlOverlayView(
                context = this,
                sink = controlBridge,
                layout = layout,
                onRequestChatIme = { showSoftKeyboard() },
            )
            overlayView = overlay
            rootLayout.addView(
                overlay,
                FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.MATCH_PARENT,
                ),
            )
        }

        if (req.controlMode == "auto" || req.controlMode == "touch_controller") {
            touchControllerBridge = TouchControllerBridge().also { it.tryConnectAsync() }
        }

        gamepadHandler = GamepadInputHandler(
            sink = controlBridge,
            rawMode = req.gamepadMode,
            onPhysicalGamepadActive = {
                runOnUiThread { overlayView?.setAutoHiddenForGamepad(true) }
            },
        ).also { it.start() }
    }

    private fun connectAndClaimSession(linkSockPath: String, sessionId: String) {
        ioExecutor.execute {
            try {
                val sock = LocalSocket()
                sock.connect(LocalSocketAddress(linkSockPath, LocalSocketAddress.Namespace.FILESYSTEM))
                linkSocket = sock
                val writer = BufferedWriter(OutputStreamWriter(sock.outputStream, StandardCharsets.UTF_8))
                val reader = BufferedReader(InputStreamReader(sock.inputStream, StandardCharsets.UTF_8))
                linkWriter = writer

                writeLinkJson(
                    writer,
                    JSONObject()
                        .put("type", "claim_game")
                        .put("session_id", sessionId),
                )

                val responseRaw = reader.readLine()
                    ?: throw IllegalStateException("GameProcessLink closed before delivering launch payload")
                val response = JSONObject(responseRaw)
                if (response.optString("type") != "launch_payload") {
                    throw IllegalStateException(response.optString("message", "launch payload rejected"))
                }

                val request = BridgeProtocol.SpawnGameRequest.fromJson(
                    response.getJSONObject("payload"),
                )
                claimedRequest = request

                // Report started PID immediately so Rust `spawn()` resolves.
                writeLinkJson(
                    writer,
                    JSONObject()
                        .put("type", "game_started")
                        .put("pid", Process.myPid()),
                )

                sendGameLog(
                    "launcher",
                    "Claimed private launch payload (renderer=${request.rendererId}, " +
                        "scale=${request.resolutionScalePct}%, control=${request.controlMode}, " +
                        "gamepad=${request.gamepadMode}, args=${request.spec.redactedArgs.size})",
                )

                runOnUiThread {
                    attachControlsForSession(request)
                    if (surfaceReady && surfaceView.width > 0 && surfaceView.height > 0) {
                        applyResolutionScale(
                            surfaceView.holder,
                            surfaceView.width,
                            surfaceView.height,
                            request.resolutionScalePct,
                        )
                    }
                    statusLabel.text =
                        "OreLauncher :game Ready\n" +
                        "PID: ${Process.myPid()} · Renderer: ${request.rendererId} · Scale: ${request.resolutionScalePct}%\n" +
                        "Instance: ${request.instanceId}"
                    maybeStartJvm()
                }
            } catch (e: Exception) {
                Log.e(TAG, "Failed to claim :game launch session: ${e.message}")
                runOnUiThread {
                    reportExitAndFinish(exitCode = 1)
                }
            }
        }
    }

    private fun maybeStartJvm() {
        val req = claimedRequest ?: return
        if (!surfaceReady) return
        if (!jvmStarted.compareAndSet(false, true)) return

        val renderer = RendererRegistry.resolveRenderer(applicationContext, req.rendererId)
        val hasJre = JreLauncher.ensureNativeLoaded() &&
            JreLauncher.resolveRuntimeLayout(req.runtimeDir) != null
        if (!hasJre) {
            sendGameLog(
                "launcher",
                "OpenJDK runtime or libore_jre_exec.so not staged yet; keeping interactive :game verification HUD open",
            )
            return
        }

        runOnUiThread {
            fallbackHud.visibility = View.GONE
            pointerCaptureHandler?.requestCaptureIfGrabbed()
        }

        jvmExecutor.execute {
            val exitCode = JreLauncher.launchGameJvm(
                context = applicationContext,
                request = req,
                renderer = renderer,
                onLog = { stream, line -> sendGameLog(stream, line) },
            )
            reportExitAndFinish(exitCode = exitCode ?: 1)
        }
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        val tc = touchControllerBridge
        if (tc != null && tc.isActive()) {
            tc.dispatchTouchEvent(ev, surfaceWidth.coerceAtLeast(1), surfaceHeight.coerceAtLeast(1))
        }
        return super.dispatchTouchEvent(ev)
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (gamepadHandler?.handleKeyEvent(event) == true) return true
        if (pointerCaptureHandler?.handlePhysicalKey(event) == true) return true
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        if (gamepadHandler?.handleMotionEvent(ev) == true) return true
        if (pointerCaptureHandler?.handleGenericMouseMotion(ev) == true) return true
        return super.dispatchGenericMotionEvent(ev)
    }

    private fun showSoftKeyboard() {
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager ?: return
        @Suppress("DEPRECATION")
        imm.toggleSoftInput(InputMethodManager.SHOW_FORCED, 0)
    }

    private fun sendGameLog(stream: String, line: String) {
        ioExecutor.execute {
            val writer = linkWriter ?: return@execute
            runCatching {
                writeLinkJson(
                    writer,
                    JSONObject()
                        .put("type", "game_log")
                        .put("stream", stream)
                        .put("line", line),
                )
            }
        }
    }

    private fun reportExitAndFinish(exitCode: Int) {
        if (!exitReported.compareAndSet(false, true)) {
            finish()
            return
        }
        ioExecutor.execute {
            val writer = linkWriter
            if (writer != null) {
                runCatching {
                    writeLinkJson(
                        writer,
                        JSONObject()
                            .put("type", "game_exited")
                            .put("exit_code", exitCode)
                            .put("oom_killed", false),
                    )
                }
            }
            runCatching { linkSocket?.close() }
            runOnUiThread {
                finish()
                // Terminate isolated :game process cleanly so OpenJDK/EGL state never leaks across sessions.
                Process.killProcess(Process.myPid())
            }
        }
    }

    override fun onDestroy() {
        gamepadHandler?.stop()
        pointerCaptureHandler?.releaseCapture()
        touchControllerBridge?.close()
        JreLauncher.updateSurface(null, 0, 0)
        if (exitReported.compareAndSet(false, true)) {
            val writer = linkWriter
            if (writer != null) {
                runCatching {
                    writeLinkJson(
                        writer,
                        JSONObject()
                            .put("type", "game_exited")
                            .put("exit_code", 0)
                            .put("oom_killed", false),
                    )
                }
            }
            runCatching { linkSocket?.close() }
        }
        jvmExecutor.shutdownNow()
        ioExecutor.shutdownNow()
        super.onDestroy()
    }

    private fun writeLinkJson(writer: BufferedWriter, obj: JSONObject) {
        writer.write(obj.toString())
        writer.newLine()
        writer.flush()
    }

    @Suppress("DEPRECATION")
    private fun enterImmersiveMode() {
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            window.insetsController?.let { controller ->
                controller.hide(WindowInsets.Type.statusBars() or WindowInsets.Type.navigationBars())
                controller.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        } else {
            window.decorView.systemUiVisibility = (
                View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY
                    or View.SYSTEM_UI_FLAG_FULLSCREEN
                    or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                    or View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                    or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                    or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                )
        }
    }

    companion object {
        private const val TAG = "OreGameActivity"
    }
}
