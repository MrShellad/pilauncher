package org.orelauncher.android

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.net.Uri
import android.os.Bundle
import android.system.Os
import android.util.Log
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.WindowInsets
import android.view.WindowInsetsController
import com.longbridge.nsh.NshView
import org.orelauncher.android.bridge.AndroidBridgeServer
import org.orelauncher.android.bridge.BridgeProtocol
import java.io.File
import java.io.FileOutputStream

/**
 * Main-process Android host Activity for OreLauncher (`sensorLandscape`).
 *
 * Startup sequence:
 * 1. Initializes `<filesDir>/run/android-bridge.sock` (`0700` dir) + random 256-bit token.
 * 2. Injects `ORE_ANDROID_BRIDGE_SOCK` and `ORE_ANDROID_BRIDGE_TOKEN` via `Os.setenv` BEFORE
 *    instantiating `NshView` (which loads `libnsh.so` containing `ore-nsh-bridge` + `ore-app-core`).
 * 3. Loads OreLauncher's bundled OreUI TSX application into `NshView`.
 */
class LauncherActivity : Activity() {
    private var nshView: NshView? = null
    private var bridgeServer: AndroidBridgeServer? = null

    @Volatile
    private var launcherGamepadMuted: Boolean = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        val runDir = File(filesDir, "run")
        val bridge = AndroidBridgeServer(
            appContext = applicationContext,
            runDir = runDir,
            onInputMutedChanged = { muted -> launcherGamepadMuted = muted },
        )
        bridge.start()
        bridgeServer = bridge

        // Export bridge endpoint & per-launch auth token before libnsh.so initializes Rust state.
        runCatching {
            Os.setenv(BridgeProtocol.ENV_BRIDGE_SOCK, bridge.socketFile.absolutePath, true)
            Os.setenv(BridgeProtocol.ENV_BRIDGE_TOKEN, bridge.authToken, true)
        }.onFailure { err ->
            Log.e(TAG, "Failed to inject Android bridge environment variables: ${err.message}")
        }

        val view = NshView(android.content.MutableContextWrapper(this)).apply {
            setErrorListener { message ->
                Log.e(TAG, "NshView fatal error: $message")
            }
        }
        nshView = view
        setContentView(view)
        applyEdgeToEdgeLandscape()

        handleIncomingIntent(intent, firstDelivery = savedInstanceState == null)
        loadLauncherUiBundle(view)
    }

    private fun loadLauncherUiBundle(view: NshView) {
        // Prefer compiled NSH bytecode package (`assets/nsh/bundle.nshc`) if present,
        // otherwise extract & run plain JS bundle (`assets/ore-ui/bundle.js`).
        val hasBytecode = runCatching {
            assets.open("nsh/bundle.nshc").use { true }
        }.getOrDefault(false)

        if (hasBytecode) {
            view.loadAssetBundle("nsh")
            return
        }

        val uiRoot = ensureExtractedAssetBundle()
        val bundleJs = File(uiRoot, "bundle.js")
        if (bundleJs.isFile) {
            view.loadBundleFile(bundleJs)
        } else {
            Log.e(TAG, "Missing bundled OreUI JS at ${bundleJs.absolutePath}; run build-android.ps1")
        }
    }

    private fun ensureExtractedAssetBundle(): File {
        val targetDir = File(filesDir, "ore-ui")
        val stampFile = File(targetDir, ".bundle-version")
        val expectedStamp = buildString {
            append(packageManager.getPackageInfo(packageName, 0).longVersionCode)
            append('-')
            append(packageManager.getPackageInfo(packageName, 0).lastUpdateTime)
        }
        if (stampFile.isFile && runCatching { stampFile.readText() }.getOrNull() == expectedStamp) {
            if (File(targetDir, "bundle.js").isFile) {
                return targetDir
            }
        }
        copyAssetTree("ore-ui", targetDir)
        runCatching { stampFile.writeText(expectedStamp) }
        return targetDir
    }

    private fun copyAssetTree(assetPath: String, destDir: File) {
        val children = runCatching { assets.list(assetPath) }.getOrNull() ?: return
        if (children.isEmpty()) {
            destDir.parentFile?.mkdirs()
            assets.open(assetPath).use { input ->
                FileOutputStream(destDir).use { output ->
                    input.copyTo(output)
                }
            }
        } else {
            destDir.mkdirs()
            for (child in children) {
                copyAssetTree("$assetPath/$child", File(destDir, child))
            }
        }
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        applyEdgeToEdgeLandscape()
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        handleIncomingIntent(intent, firstDelivery = true)
    }

    private fun handleIncomingIntent(intent: Intent?, firstDelivery: Boolean) {
        val view = nshView ?: return
        if (intent == null) return
        view.handleNotificationIntent(intent)
        if (!firstDelivery) return
        val data: Uri? = intent.data
        if (data == null || !"file".equals(data.scheme, ignoreCase = true)) {
            view.handleUrlSchemeIntent(intent)
        }
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val bridge = bridgeServer
        if (bridge != null && !launcherGamepadMuted && isGamepadKeyEvent(event)) {
            if (event.repeatCount == 0 &&
                (event.action == KeyEvent.ACTION_DOWN || event.action == KeyEvent.ACTION_UP)
            ) {
                val kind = if (event.action == KeyEvent.ACTION_DOWN) "key_down" else "key_up"
                val value = if (event.action == KeyEvent.ACTION_DOWN) 1.0f else 0.0f
                val name = event.device?.name ?: "Android Gamepad"
                bridge.publishGamepadEvent(name, kind, event.keyCode, value)
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun dispatchGenericMotionEvent(ev: MotionEvent): Boolean {
        val bridge = bridgeServer
        if (bridge != null && !launcherGamepadMuted && isJoystickMotionEvent(ev)) {
            val name = ev.device?.name ?: "Android Gamepad"
            val axes = intArrayOf(
                MotionEvent.AXIS_X,
                MotionEvent.AXIS_Y,
                MotionEvent.AXIS_RZ,
                MotionEvent.AXIS_HAT_X,
                MotionEvent.AXIS_HAT_Y,
                MotionEvent.AXIS_LTRIGGER,
                MotionEvent.AXIS_RTRIGGER,
                MotionEvent.AXIS_BRAKE,
                MotionEvent.AXIS_GAS,
            )
            for (axis in axes) {
                val raw = ev.getAxisValue(axis)
                val flat = ev.device?.getMotionRange(axis, ev.source)?.flat ?: 0.05f
                val cleaned = if (kotlin.math.abs(raw) < flat) 0.0f else raw
                bridge.publishGamepadEvent(name, "axis", axis, cleaned)
            }
            return true
        }
        return super.dispatchGenericMotionEvent(ev)
    }

    private fun isGamepadKeyEvent(event: KeyEvent): Boolean {
        val src = event.source
        val isControllerSource =
            (src and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD ||
                (src and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK ||
                (src and InputDevice.SOURCE_DPAD) == InputDevice.SOURCE_DPAD
        if (!isControllerSource) return false
        return when (event.keyCode) {
            KeyEvent.KEYCODE_DPAD_UP,
            KeyEvent.KEYCODE_DPAD_DOWN,
            KeyEvent.KEYCODE_DPAD_LEFT,
            KeyEvent.KEYCODE_DPAD_RIGHT,
            KeyEvent.KEYCODE_BUTTON_A,
            KeyEvent.KEYCODE_BUTTON_B,
            KeyEvent.KEYCODE_BUTTON_X,
            KeyEvent.KEYCODE_BUTTON_Y,
            KeyEvent.KEYCODE_BUTTON_L1,
            KeyEvent.KEYCODE_BUTTON_R1,
            KeyEvent.KEYCODE_BUTTON_L2,
            KeyEvent.KEYCODE_BUTTON_R2,
            KeyEvent.KEYCODE_BUTTON_SELECT,
            -> true
            else -> false
        }
    }

    private fun isJoystickMotionEvent(ev: MotionEvent): Boolean {
        val src = ev.source
        return (src and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK &&
            ev.action == MotionEvent.ACTION_MOVE
    }

    @Deprecated("Deprecated in Android 13; handled via NshView BackHandler")
    @Suppress("DEPRECATION")
    override fun onBackPressed() {
        if (nshView?.handleBack() != true) {
            super.onBackPressed()
        }
    }

    override fun onDestroy() {
        nshView?.destroy()
        nshView = null
        bridgeServer?.stop()
        bridgeServer = null
        super.onDestroy()
    }

    @Suppress("DEPRECATION")
    private fun applyEdgeToEdgeLandscape() {
        if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.R) {
            window.setDecorFitsSystemWindows(false)
            // Ensure DecorView exists before accessing WindowInsetsController on Android 11+.
            window.decorView.windowInsetsController?.let { controller ->
                controller.hide(WindowInsets.Type.statusBars())
                controller.systemBarsBehavior =
                    WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            }
        }
    }

    companion object {
        private const val TAG = "OreLauncherActivity"
    }
}
