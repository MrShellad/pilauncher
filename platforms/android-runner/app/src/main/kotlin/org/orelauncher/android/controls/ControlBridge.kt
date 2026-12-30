/*
 * OreLauncher Android In-Game GLFW Control Bridge
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import java.lang.reflect.Method
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Standard GLFW keycode & mouse button constants shared across touch overlay,
 * hardware keyboard/mouse pointer capture, and physical gamepad emulation.
 */
object GlfwCodes {
    const val MOUSE_BUTTON_LEFT = 0
    const val MOUSE_BUTTON_RIGHT = 1
    const val MOUSE_BUTTON_MIDDLE = 2

    const val KEY_SPACE = 32
    const val KEY_0 = 48
    const val KEY_1 = 49
    const val KEY_9 = 57
    const val KEY_A = 65
    const val KEY_D = 68
    const val KEY_E = 69
    const val KEY_F = 70
    const val KEY_Q = 81
    const val KEY_S = 83
    const val KEY_T = 84
    const val KEY_W = 87
    const val KEY_ESCAPE = 256
    const val KEY_ENTER = 257
    const val KEY_TAB = 258
    const val KEY_BACKSPACE = 259
    const val KEY_RIGHT = 262
    const val KEY_LEFT = 263
    const val KEY_DOWN = 264
    const val KEY_UP = 265
    const val KEY_F1 = 290
    const val KEY_F2 = 291
    const val KEY_F3 = 292
    const val KEY_F5 = 294
    const val KEY_F11 = 300
    const val KEY_LEFT_SHIFT = 340
    const val KEY_LEFT_CONTROL = 341
    const val KEY_LEFT_ALT = 342
}

/**
 * Unified input sink consumed by `ControlOverlayView`, `PointerCaptureHandler`,
 * and `GamepadInputHandler` inside the `:game` process.
 */
interface ControlSink {
    fun isCursorGrabbed(): Boolean
    fun setCursorGrabbed(grabbed: Boolean)
    fun sendKey(glfwKey: Int, scancode: Int = 0, pressed: Boolean, mods: Int = 0)
    fun sendChar(codepoint: Char)
    fun sendMouseButton(button: Int, pressed: Boolean, mods: Int = 0)
    fun sendCursorPos(x: Float, y: Float)
    fun sendCursorDelta(dx: Float, dy: Float)
    fun sendScroll(xOffset: Double, yOffset: Double)
    fun sendGamepadState(buttonsMask: Int, axes: FloatArray)
}

/**
 * Dispatches in-game events to LWJGL3-Android's `CallbackBridge` via cached reflection when
 * running inside a live OpenJDK Minecraft session, while gracefully maintaining cursor state
 * and optional diagnostic hooks in skeleton mode.
 */
class NativeLwjglControlBridge(
    private val onDiagnosticEvent: ((String) -> Unit)? = null,
) : ControlSink {
    private val cursorGrabbed = AtomicBoolean(true)

    @Volatile
    private var cursorX: Float = 0f

    @Volatile
    private var cursorY: Float = 0f

    @Volatile
    private var bridgeResolved = false

    private var sendKeyMethod: Method? = null
    private var sendCharMethod: Method? = null
    private var sendMouseBtnMethod: Method? = null
    private var sendCursorPosMethod: Method? = null
    private var sendScrollMethod: Method? = null
    private var isGrabbingMethod: Method? = null

    private fun resolveBridgeOnce() {
        if (bridgeResolved) return
        bridgeResolved = true
        runCatching {
            val cls = Class.forName("org.lwjgl.glfw.CallbackBridge")
            sendKeyMethod = cls.getDeclaredMethod(
                "sendKeyPress",
                Int::class.javaPrimitiveType,
                Int::class.javaPrimitiveType,
                Int::class.javaPrimitiveType,
                Boolean::class.javaPrimitiveType,
            )
            sendCharMethod = cls.getDeclaredMethod(
                "sendChar",
                Char::class.javaPrimitiveType,
                Int::class.javaPrimitiveType,
            )
            sendMouseBtnMethod = cls.getDeclaredMethod(
                "sendMouseButton",
                Int::class.javaPrimitiveType,
                Boolean::class.javaPrimitiveType,
            )
            sendCursorPosMethod = cls.getDeclaredMethod(
                "sendCursorPos",
                Float::class.javaPrimitiveType,
                Float::class.javaPrimitiveType,
            )
            sendScrollMethod = cls.getDeclaredMethod(
                "sendScroll",
                Double::class.javaPrimitiveType,
                Double::class.javaPrimitiveType,
            )
            isGrabbingMethod = cls.getDeclaredMethod("isGrabbing")
        }
    }

    override fun isCursorGrabbed(): Boolean {
        resolveBridgeOnce()
        val m = isGrabbingMethod
        if (m != null) {
            return runCatching { m.invoke(null) as? Boolean }.getOrNull() ?: cursorGrabbed.get()
        }
        return cursorGrabbed.get()
    }

    override fun setCursorGrabbed(grabbed: Boolean) {
        cursorGrabbed.set(grabbed)
    }

    override fun sendKey(glfwKey: Int, scancode: Int, pressed: Boolean, mods: Int) {
        resolveBridgeOnce()
        val m = sendKeyMethod
        if (m != null) {
            runCatching { m.invoke(null, glfwKey, scancode, mods, pressed) }
        } else if (pressed) {
            onDiagnosticEvent?.invoke("GLFW key=$glfwKey")
        }
    }

    override fun sendChar(codepoint: Char) {
        resolveBridgeOnce()
        val m = sendCharMethod
        if (m != null) {
            runCatching { m.invoke(null, codepoint, 0) }
        }
    }

    override fun sendMouseButton(button: Int, pressed: Boolean, mods: Int) {
        resolveBridgeOnce()
        val m = sendMouseBtnMethod
        if (m != null) {
            runCatching { m.invoke(null, button, pressed) }
        } else if (pressed) {
            onDiagnosticEvent?.invoke("GLFW mouse=$button")
        }
    }

    override fun sendCursorPos(x: Float, y: Float) {
        cursorX = x
        cursorY = y
        resolveBridgeOnce()
        val m = sendCursorPosMethod
        if (m != null) {
            runCatching { m.invoke(null, x, y) }
        }
    }

    override fun sendCursorDelta(dx: Float, dy: Float) {
        cursorX += dx
        cursorY += dy
        resolveBridgeOnce()
        val m = sendCursorPosMethod
        if (m != null) {
            runCatching { m.invoke(null, cursorX, cursorY) }
        }
    }

    override fun sendScroll(xOffset: Double, yOffset: Double) {
        resolveBridgeOnce()
        val m = sendScrollMethod
        if (m != null) {
            runCatching { m.invoke(null, xOffset, yOffset) }
        }
    }

    override fun sendGamepadState(buttonsMask: Int, axes: FloatArray) {
        // Reserved for native GLFW joystick JNI callback wiring (Controlify / MidnightControls).
        val _unusedMask = buttonsMask
        val _unusedAxes = axes.size
        if (_unusedMask < 0 && _unusedAxes < 0) {
            onDiagnosticEvent?.invoke("gamepad")
        }
    }
}
