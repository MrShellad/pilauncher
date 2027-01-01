/*
 * OreLauncher Android In-Game GLFW + SDL3 Control Bridge
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import org.lwjgl.glfw.CallbackBridge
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
    fun isManualMouseMode(): Boolean = false
    fun windowWidth(): Int = 1280
    fun windowHeight(): Int = 720
    fun cursorX(): Float = 640f
    fun cursorY(): Float = 360f
    fun sendKey(glfwKey: Int, scancode: Int = 0, pressed: Boolean, mods: Int = 0)
    fun sendChar(codepoint: Char)
    fun sendMouseButton(button: Int, pressed: Boolean, mods: Int = 0)
    fun sendMouseClickAt(button: Int, x: Float, y: Float) {
        sendCursorPos(x, y)
        sendMouseButton(button, true)
        sendMouseButton(button, false)
    }
    fun sendCursorPos(x: Float, y: Float)
    fun sendCursorDelta(dx: Float, dy: Float)
    fun sendScroll(xOffset: Double, yOffset: Double)
    fun sendGamepadState(buttonsMask: Int, axes: FloatArray)
}

/**
 * Dispatches in-game events directly to `org.lwjgl.glfw.CallbackBridge` (`libpojavexec.so` + SDL3)
 * when the live Android runtime bridge is active, falling back gracefully when uninitialized.
 */
class NativeLwjglControlBridge(
    private val onDiagnosticEvent: ((String) -> Unit)? = null,
) : ControlSink {
    private val cursorGrabbed = AtomicBoolean(false)
    private val manualMouseOverride = AtomicBoolean(false)

    @Volatile
    var nativeBridgeActive: Boolean = false

    @Volatile
    private var lastCursorX: Float = 640f

    @Volatile
    private var lastCursorY: Float = 360f

    fun onNativeGrabChanged(grabbing: Boolean) {
        cursorGrabbed.set(grabbing)
        if (!grabbing) {
            manualMouseOverride.set(false)
        }
    }

    override fun isManualMouseMode(): Boolean = manualMouseOverride.get()

    override fun isCursorGrabbed(): Boolean {
        if (manualMouseOverride.get()) return false
        if (nativeBridgeActive) {
            return runCatching { CallbackBridge.isGrabbing() }.getOrDefault(cursorGrabbed.get())
        }
        return cursorGrabbed.get()
    }

    override fun setCursorGrabbed(grabbed: Boolean) {
        manualMouseOverride.set(!grabbed)
        cursorGrabbed.set(grabbed)
    }

    override fun windowWidth(): Int =
        if (nativeBridgeActive) CallbackBridge.windowWidth.coerceAtLeast(1) else 1280

    override fun windowHeight(): Int =
        if (nativeBridgeActive) CallbackBridge.windowHeight.coerceAtLeast(1) else 720

    override fun cursorX(): Float = lastCursorX

    override fun cursorY(): Float = lastCursorY

    override fun sendKey(glfwKey: Int, scancode: Int, pressed: Boolean, mods: Int) {
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendKeyPress(glfwKey, scancode, mods, pressed) }
        } else if (pressed) {
            onDiagnosticEvent?.invoke("GLFW key=$glfwKey")
        }
    }

    override fun sendChar(codepoint: Char) {
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendChar(codepoint, 0) }
        }
    }

    override fun sendMouseButton(button: Int, pressed: Boolean, mods: Int) {
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendMouseButton(button, pressed) }
        } else if (pressed) {
            onDiagnosticEvent?.invoke("GLFW mouse=$button")
        }
    }

    override fun sendMouseClickAt(button: Int, x: Float, y: Float) {
        val clampedX = x.coerceIn(0f, windowWidth().toFloat())
        val clampedY = y.coerceIn(0f, windowHeight().toFloat())
        lastCursorX = clampedX
        lastCursorY = clampedY
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.putMouseClickWithCoords(button, clampedX, clampedY) }
        } else {
            onDiagnosticEvent?.invoke("GLFW click=$button@($clampedX,$clampedY)")
        }
    }

    override fun sendCursorPos(x: Float, y: Float) {
        val clampedX = x.coerceIn(0f, windowWidth().toFloat())
        val clampedY = y.coerceIn(0f, windowHeight().toFloat())
        lastCursorX = clampedX
        lastCursorY = clampedY
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendCursorPos(clampedX, clampedY) }
        }
    }

    override fun sendCursorDelta(dx: Float, dy: Float) {
        lastCursorX += dx
        lastCursorY += dy
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendCursorDelta(dx, dy) }
        }
    }

    override fun sendScroll(xOffset: Double, yOffset: Double) {
        if (nativeBridgeActive) {
            runCatching { CallbackBridge.sendScroll(xOffset, yOffset) }
        }
    }

    override fun sendGamepadState(buttonsMask: Int, axes: FloatArray) {
        if (!nativeBridgeActive) return
        runCatching {
            val btnBuf = CallbackBridge.sGamepadButtonBuffer
            val maxBtns = btnBuf.capacity().coerceAtMost(15)
            for (i in 0 until maxBtns) {
                val pressed = ((buttonsMask ushr i) and 1) != 0
                btnBuf.put(i, if (pressed) 1.toByte() else 0.toByte())
            }
            val axisBuf = CallbackBridge.sGamepadAxisBuffer
            val maxAxes = axisBuf.capacity().coerceAtMost(axes.size)
            for (i in 0 until maxAxes) {
                axisBuf.put(i, axes[i])
            }
        }
    }
}
