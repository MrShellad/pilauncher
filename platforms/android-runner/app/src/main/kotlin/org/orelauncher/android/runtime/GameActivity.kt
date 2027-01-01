package org.orelauncher.android.runtime

import android.app.Activity
import android.content.Context
import android.content.pm.ActivityInfo
import android.graphics.Color
import android.graphics.SurfaceTexture
import android.net.LocalSocket
import android.net.LocalSocketAddress
import android.os.Build
import android.os.Bundle
import android.os.Process
import android.util.Log
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.Surface
import android.view.TextureView
import android.view.View
import android.view.WindowInsets
import android.view.WindowInsetsController
import android.view.WindowManager
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.movtery.zalithlauncher.bridge.ZLNativeInvoker
import com.movtery.zalithlauncher.game.sdl.SdlBridge
import org.json.JSONObject
import org.lwjgl.glfw.CallbackBridge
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
import java.util.ArrayDeque
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Isolated `:game` process Activity hosting Minecraft Java Edition's `SurfaceView`,
 * OpenJDK JNI launcher (`JreLauncher` / `libpojavexec.so`), OreUI virtual touch controls
 * (`ControlOverlayView`), Android 8+ PointerCapture KBM handler, dual-track physical gamepad
 * handler, and optional `TouchController` multi-touch proxy bridge.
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
    private val firstFrameShown = AtomicBoolean(false)

    @Volatile
    private var linkSocket: LocalSocket? = null

    @Volatile
    private var linkWriter: BufferedWriter? = null

    @Volatile
    private var claimedRequest: BridgeProtocol.SpawnGameRequest? = null

    @Volatile
    private var surfaceReady = false

    @Volatile
    private var rawSurfaceWidth = 0

    @Volatile
    private var rawSurfaceHeight = 0

    @Volatile
    private var surfaceWidth = 0

    @Volatile
    private var surfaceHeight = 0

    private var lastFixedWidth = 0
    private var lastFixedHeight = 0

    @Volatile
    private var activeSurfaceTexture: SurfaceTexture? = null

    @Volatile
    private var activeSurface: Surface? = null

    private val recentHudLines = ArrayDeque<String>(8)

    private lateinit var rootLayout: FrameLayout
    private lateinit var textureView: TextureView
    private lateinit var statusLabel: TextView
    private lateinit var logTailLabel: TextView
    private lateinit var fallbackHud: LinearLayout

    private lateinit var controlBridge: NativeLwjglControlBridge
    private var overlayView: ControlOverlayView? = null
    private var pointerCaptureHandler: PointerCaptureHandler? = null
    private var gamepadHandler: GamepadInputHandler? = null
    private var touchControllerBridge: TouchControllerBridge? = null

    override fun setRequestedOrientation(requestedOrientation: Int) {
        // SDL3 requests dynamic orientations from window dimensions (e.g. resizable MC window),
        // which can flip Android into portrait and squish the landscape framebuffer.
        // Force sensorLandscape at all times (matching ZalithLauncher 2's VMActivity).
        super.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        super.setRequestedOrientation(ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            window.attributes = window.attributes.apply {
                layoutInDisplayCutoutMode =
                    WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
            }
        }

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

        // Bind native exit & GLFW CallbackBridge hooks early so libpojavexec.so routes straight here.
        if (JreLauncher.ensurePojavBridgeLoaded()) {
            runCatching {
                ZLNativeInvoker.bindHost(applicationContext) { code, isSignal ->
                    val effective = if (isSignal) 128 + code else code
                    sendGameLog("launcher", "JVM exited via native exit hook (code=$code, signal=$isSignal)")
                    reportExitAndFinish(exitCode = effective)
                }
                CallbackBridge.bindHost(
                    applicationContext,
                    { grabbing ->
                        sendGameLog("launcher", "Cursor grab state -> $grabbing")
                        controlBridge.onNativeGrabChanged(grabbing)
                        overlayView?.onGrabStateChanged()
                        if (grabbing && !controlBridge.isManualMouseMode()) {
                            pointerCaptureHandler?.requestCaptureIfGrabbed()
                        } else {
                            pointerCaptureHandler?.releaseCapture()
                        }
                    },
                    {
                        if (firstFrameShown.compareAndSet(false, true)) {
                            fallbackHud.visibility = View.GONE
                        }
                    },
                )
                controlBridge.nativeBridgeActive = true
            }.onFailure { err ->
                Log.e(TAG, "CallbackBridge/ZLNativeInvoker bindHost failed: ${err.message}", err)
            }
        }

        rootLayout = FrameLayout(this).apply {
            setBackgroundColor(Color.BLACK)
        }

        // Use TextureView (matching ZalithLauncher 2 & PojavLauncher) instead of SurfaceView:
        // Android SurfaceView ANativeWindow buffers carry a 90-degree SurfaceFlinger pre-transform
        // under MobileGlues/ANGLE on portrait-natural panels, rotating the MC frame sideways.
        // TextureView's SurfaceTexture always allocates an upright landscape GPU buffer.
        textureView = TextureView(this).apply {
            isOpaque = true
            alpha = 1.0f
            surfaceTextureListener = object : TextureView.SurfaceTextureListener {
                override fun onSurfaceTextureAvailable(st: SurfaceTexture, width: Int, height: Int) {
                    activeSurfaceTexture = st
                    surfaceReady = true
                    val req = claimedRequest
                    val scalePct = req?.resolutionScalePct ?: 100
                    val rawW = width.coerceAtLeast(1)
                    val rawH = height.coerceAtLeast(1)
                    rawSurfaceWidth = rawW
                    rawSurfaceHeight = rawH
                    applyResolutionScale(st, rawW, rawH, scalePct)

                    activeSurface?.release()
                    val nativeSurface = Surface(st)
                    activeSurface = nativeSurface

                    runCatching {
                        SdlBridge.prepareSurface(this@GameActivity, nativeSurface, rootLayout)
                    }.onFailure { err ->
                        Log.w(TAG, "SdlBridge.prepareSurface warning: ${err.message}")
                    }
                    JreLauncher.updateSurface(nativeSurface, rawW, rawH, surfaceWidth, surfaceHeight)
                    sendGameLog(
                        "launcher",
                        "Android :game TextureView ready (pid=${Process.myPid()}, raw=${rawW}x${rawH}, scaled=${surfaceWidth}x${surfaceHeight})",
                    )
                    if (rawW >= rawH) {
                        maybeStartJvm()
                    }
                }

                override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, width: Int, height: Int) {
                    activeSurfaceTexture = st
                    val rawW = width.coerceAtLeast(1)
                    val rawH = height.coerceAtLeast(1)
                    rawSurfaceWidth = rawW
                    rawSurfaceHeight = rawH
                    val scalePct = claimedRequest?.resolutionScalePct ?: 100
                    applyResolutionScale(st, rawW, rawH, scalePct)
                    val surf = activeSurface
                    if (surf != null && surf.isValid) {
                        JreLauncher.updateSurface(surf, rawW, rawH, surfaceWidth, surfaceHeight)
                        runCatching { SdlBridge.onSurfaceChanged(surfaceWidth, surfaceHeight) }
                    }
                    if (rawW >= rawH) {
                        maybeStartJvm()
                    }
                }

                override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean {
                    surfaceReady = false
                    lastFixedWidth = 0
                    lastFixedHeight = 0
                    val surf = activeSurface
                    activeSurface = null
                    activeSurfaceTexture = null
                    runCatching { SdlBridge.unregisterSurface(surf) }
                    JreLauncher.updateSurface(null, 0, 0, 0, 0)
                    runCatching { surf?.release() }
                    return true
                }

                override fun onSurfaceTextureUpdated(st: SurfaceTexture) {
                    if (firstFrameShown.compareAndSet(false, true)) {
                        fallbackHud.visibility = View.GONE
                    }
                }
            }
        }

        rootLayout.addView(
            textureView,
            FrameLayout.LayoutParams(
                FrameLayout.LayoutParams.MATCH_PARENT,
                FrameLayout.LayoutParams.MATCH_PARENT,
            ),
        )

        pointerCaptureHandler = PointerCaptureHandler(
            targetView = textureView,
            sink = controlBridge,
            onHardwarePointerActive = {
                runOnUiThread { overlayView?.setAutoHiddenForGamepad(true) }
            },
        ).also { it.attach() }

        // Boot / diagnostic HUD shown while Minecraft initializes; hidden automatically on first GL frame.
        fallbackHud = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(40, 28, 40, 28)
            setBackgroundColor(Color.argb(205, 24, 24, 27))
        }
        statusLabel = TextView(this).apply {
            text = "PiLauncher :game initializing..."
            setTextColor(Color.WHITE)
            textSize = 14f
            gravity = Gravity.CENTER
        }
        logTailLabel = TextView(this).apply {
            text = ""
            setTextColor(Color.rgb(200, 206, 214))
            textSize = 11f
            setPadding(0, 12, 0, 12)
        }
        val exitButton = Button(this).apply {
            text = "Stop Game"
            setOnClickListener {
                reportExitAndFinish(exitCode = 0)
            }
        }
        fallbackHud.addView(statusLabel)
        fallbackHud.addView(logTailLabel)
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
        enterImmersiveMode()

        connectAndClaimSession(linkSockPath, sessionId)
    }

    private fun applyResolutionScale(st: SurfaceTexture, rawW: Int, rawH: Int, scalePct: Int) {
        val clamped = scalePct.coerceIn(50, 100)
        val scaledW = ((rawW * clamped) / 100).coerceAtLeast(320)
        val scaledH = ((rawH * clamped) / 100).coerceAtLeast(240)
        surfaceWidth = scaledW
        surfaceHeight = scaledH
        if (lastFixedWidth != scaledW || lastFixedHeight != scaledH) {
            lastFixedWidth = scaledW
            lastFixedHeight = scaledH
            st.setDefaultBufferSize(scaledW, scaledH)
        }
    }

    private fun appendHudLog(line: String) {
        if (firstFrameShown.get()) return
        runOnUiThread {
            if (firstFrameShown.get()) return@runOnUiThread
            synchronized(recentHudLines) {
                if (recentHudLines.size >= 8) recentHudLines.removeFirst()
                recentHudLines.addLast(line.take(140))
                logTailLabel.text = recentHudLines.joinToString("\n")
            }
        }
    }

    private fun attachControlsForSession(req: BridgeProtocol.SpawnGameRequest) {
        val layoutFile = File(filesDir, "controls/default-layout.json")
        val layout = ControlLayoutCodec.loadOrDefault(layoutFile)

        if (req.controlMode != "touch_controller") {
            val overlay = ControlOverlayView(
                context = this,
                sink = controlBridge,
                initialLayout = layout,
                layoutFile = layoutFile,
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
            overlay.onGrabStateChanged()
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
                    claimedRequest = request
                    attachControlsForSession(request)
                    val st = activeSurfaceTexture
                    val surf = activeSurface
                    if (surfaceReady && st != null && surf != null && surf.isValid && textureView.width > 0 && textureView.height > 0) {
                        rawSurfaceWidth = textureView.width
                        rawSurfaceHeight = textureView.height
                        applyResolutionScale(
                            st,
                            rawSurfaceWidth,
                            rawSurfaceHeight,
                            request.resolutionScalePct,
                        )
                        JreLauncher.updateSurface(
                            surf,
                            rawSurfaceWidth,
                            rawSurfaceHeight,
                            surfaceWidth,
                            surfaceHeight,
                        )
                        runCatching { SdlBridge.onSurfaceChanged(surfaceWidth, surfaceHeight) }
                    }
                    statusLabel.text =
                        "Launching Minecraft (${request.spec.env["ORE_ANDROID_MC_VERSION"] ?: "Java"})\n" +
                        "Renderer: ${request.rendererId} · Scale: ${request.resolutionScalePct}% · PID: ${Process.myPid()}"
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
        if (rawSurfaceWidth < rawSurfaceHeight) return
        if (!jvmStarted.compareAndSet(false, true)) return

        val renderer = RendererRegistry.resolveRenderer(applicationContext, req.rendererId)
        val check = JreLauncher.checkReadiness(applicationContext, req, renderer)

        val summary = buildString {
            append("Runtime Check -> ")
            append("Bridge=${if (check.pojavBridgeReady) "OK" else "MISSING"} | ")
            append("JRE=${if (check.jreReady) check.jrePathDetail else "MISSING(${check.jrePathDetail})"} | ")
            append("GL=${if (check.rendererReady) check.rendererDetail else "MISSING(${check.rendererDetail})"} | ")
            append("LWJGL=${if (check.lwjglReady) check.lwjglDetail else "MISSING(${check.lwjglDetail})"} | ")
            append("SDL3=${if (check.sdl3Ready) "OK" else "MISSING"} | ")
            append("Patcher=${if (check.patcherReady) "OK" else "MISSING"} | ")
            append("OpenAL=${if (check.openAlReady) "OK" else "MISSING"}")
        }
        sendGameLog("launcher", summary)
        appendHudLog(summary)
        JreLauncher.optionalBridgeWarnings?.let { warn ->
            sendGameLog("launcher", "Bridge optional warning: $warn")
            appendHudLog("Warn: $warn")
        }

        if (!check.canLaunchGame) {
            val errDetail = check.bridgeError
            if (!errDetail.isNullOrBlank()) {
                sendGameLog("launcher", "Bridge load error: $errDetail")
                appendHudLog("Error: $errDetail")
            }
            runOnUiThread {
                statusLabel.text = buildString {
                    append("Android Runtime Incomplete\n")
                    append("Bridge: ${if (check.pojavBridgeReady) "OK" else "MISSING"} · ")
                    append("JRE: ${if (check.jreReady) "OK" else "MISSING"}\n")
                    append("GL: ${check.rendererDetail} · LWJGL: ${check.lwjglDetail}")
                    if (!errDetail.isNullOrBlank()) {
                        append("\n$errDetail")
                    }
                }
            }
            return
        }

        // Keep fallbackHud visible with live startup logs until CallbackBridge.onGraphicOutput() fires.
        val launchW = surfaceWidth.coerceAtLeast(320)
        val launchH = surfaceHeight.coerceAtLeast(240)
        jvmExecutor.execute {
            val exitCode = try {
                JreLauncher.launchGameJvm(
                    context = applicationContext,
                    request = req,
                    renderer = renderer,
                    surfaceWidth = launchW,
                    surfaceHeight = launchH,
                    onLog = { stream, line ->
                        sendGameLog(stream, line)
                        appendHudLog(line)
                    },
                ) ?: 1
            } catch (t: Throwable) {
                val msg = "Android :game JVM error (${t.javaClass.simpleName}): ${t.message}"
                Log.e(TAG, msg, t)
                sendGameLog("stderr", msg)
                appendHudLog(msg)
                1
            }
            reportExitAndFinish(exitCode = exitCode)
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
        if (event.keyCode == KeyEvent.KEYCODE_BACK) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                controlBridge.sendKey(org.orelauncher.android.controls.GlfwCodes.KEY_ESCAPE, pressed = true)
            } else if (event.action == KeyEvent.ACTION_UP) {
                controlBridge.sendKey(org.orelauncher.android.controls.GlfwCodes.KEY_ESCAPE, pressed = false)
            }
            return true
        }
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
            // Give GameProcessLink a brief window to drain queued log & exit frames before SIGKILL.
            runCatching { Thread.sleep(150) }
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
        runCatching { SdlBridge.reset() }
        JreLauncher.updateSurface(null, 0, 0, 0, 0)
        runCatching { activeSurface?.release() }
        activeSurface = null
        activeSurfaceTexture = null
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
            // Ensure DecorView exists before accessing WindowInsetsController on Android 11+.
            window.decorView.windowInsetsController?.let { controller ->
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
