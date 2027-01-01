/*
 * OreLauncher Android Hardware Mouse (PointerCapture) & Physical Keyboard Handler (Phase 4.2)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View

/**
 * Translates Android 8+ `View.requestPointerCapture()` relative mouse events and external
 * Bluetooth/OTG physical keyboard events into GLFW callbacks.
 */
class PointerCaptureHandler(
    private val targetView: View,
    private val sink: ControlSink,
    private val onHardwarePointerActive: () -> Unit = {},
) : View.OnCapturedPointerListener {

    private var lastMouseButtons = 0

    fun attach() {
        targetView.isFocusable = true
        targetView.isFocusableInTouchMode = true
        targetView.setOnCapturedPointerListener(this)
    }

    fun requestCaptureIfGrabbed() {
        if (!hasPhysicalMouseConnected()) return
        if (sink.isCursorGrabbed() && !targetView.hasPointerCapture()) {
            targetView.requestFocus()
            targetView.requestPointerCapture()
        }
    }

    private fun hasPhysicalMouseConnected(): Boolean {
        for (id in InputDevice.getDeviceIds()) {
            val dev = InputDevice.getDevice(id) ?: continue
            if (dev.isVirtual) continue
            val src = dev.sources
            if ((src and InputDevice.SOURCE_MOUSE) == InputDevice.SOURCE_MOUSE ||
                (src and InputDevice.SOURCE_TOUCHPAD) == InputDevice.SOURCE_TOUCHPAD
            ) {
                return true
            }
        }
        return false
    }

    fun releaseCapture() {
        if (targetView.hasPointerCapture()) {
            targetView.releasePointerCapture()
        }
    }

    override fun onCapturedPointer(view: View, event: MotionEvent): Boolean {
        onHardwarePointerActive()
        when (event.actionMasked) {
            MotionEvent.ACTION_MOVE, MotionEvent.ACTION_HOVER_MOVE -> {
                val dx = event.x
                val dy = event.y
                if (dx != 0f || dy != 0f) {
                    sink.sendCursorDelta(dx, dy)
                }
            }
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP,
            MotionEvent.ACTION_BUTTON_PRESS, MotionEvent.ACTION_BUTTON_RELEASE -> {
                syncMouseButtons(event.buttonState)
            }
            MotionEvent.ACTION_SCROLL -> {
                val vScroll = event.getAxisValue(MotionEvent.AXIS_VSCROLL).toDouble()
                val hScroll = event.getAxisValue(MotionEvent.AXIS_HSCROLL).toDouble()
                if (vScroll != 0.0 || hScroll != 0.0) {
                    sink.sendScroll(hScroll, vScroll)
                }
            }
        }
        return true
    }

    fun handleGenericMouseMotion(event: MotionEvent): Boolean {
        val isMouse = (event.source and InputDevice.SOURCE_MOUSE) == InputDevice.SOURCE_MOUSE ||
            (event.source and InputDevice.SOURCE_MOUSE_RELATIVE) == InputDevice.SOURCE_MOUSE_RELATIVE
        if (!isMouse) return false
        onHardwarePointerActive()

        when (event.actionMasked) {
            MotionEvent.ACTION_HOVER_MOVE, MotionEvent.ACTION_MOVE -> {
                if (sink.isCursorGrabbed()) {
                    requestCaptureIfGrabbed()
                } else {
                    sink.sendCursorPos(event.x, event.y)
                }
                return true
            }
            MotionEvent.ACTION_SCROLL -> {
                val vScroll = event.getAxisValue(MotionEvent.AXIS_VSCROLL).toDouble()
                val hScroll = event.getAxisValue(MotionEvent.AXIS_HSCROLL).toDouble()
                sink.sendScroll(hScroll, vScroll)
                return true
            }
            MotionEvent.ACTION_BUTTON_PRESS, MotionEvent.ACTION_BUTTON_RELEASE -> {
                syncMouseButtons(event.buttonState)
                return true
            }
        }
        return false
    }

    fun handlePhysicalKey(event: KeyEvent): Boolean {
        val isKeyboard = (event.source and InputDevice.SOURCE_KEYBOARD) == InputDevice.SOURCE_KEYBOARD
        if (!isKeyboard) return false
        val glfwKey = mapAndroidKeyToGlfw(event.keyCode) ?: return false
        val pressed = when (event.action) {
            KeyEvent.ACTION_DOWN -> true
            KeyEvent.ACTION_UP -> false
            else -> return false
        }
        sink.sendKey(glfwKey, event.scanCode, pressed)
        if (pressed) {
            val ch = event.unicodeChar
            if (ch > 0) {
                sink.sendChar(ch.toChar())
            }
        }
        return true
    }

    private fun syncMouseButtons(buttonState: Int) {
        val changed = buttonState xor lastMouseButtons
        if ((changed and MotionEvent.BUTTON_PRIMARY) != 0) {
            sink.sendMouseButton(
                GlfwCodes.MOUSE_BUTTON_LEFT,
                (buttonState and MotionEvent.BUTTON_PRIMARY) != 0,
            )
        }
        if ((changed and MotionEvent.BUTTON_SECONDARY) != 0) {
            sink.sendMouseButton(
                GlfwCodes.MOUSE_BUTTON_RIGHT,
                (buttonState and MotionEvent.BUTTON_SECONDARY) != 0,
            )
        }
        if ((changed and MotionEvent.BUTTON_TERTIARY) != 0) {
            sink.sendMouseButton(
                GlfwCodes.MOUSE_BUTTON_MIDDLE,
                (buttonState and MotionEvent.BUTTON_TERTIARY) != 0,
            )
        }
        lastMouseButtons = buttonState
    }

    companion object {
        fun mapAndroidKeyToGlfw(keyCode: Int): Int? = when (keyCode) {
            in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z ->
                GlfwCodes.KEY_A + (keyCode - KeyEvent.KEYCODE_A)
            in KeyEvent.KEYCODE_0..KeyEvent.KEYCODE_9 ->
                GlfwCodes.KEY_0 + (keyCode - KeyEvent.KEYCODE_0)
            in KeyEvent.KEYCODE_F1..KeyEvent.KEYCODE_F12 ->
                GlfwCodes.KEY_F1 + (keyCode - KeyEvent.KEYCODE_F1)
            KeyEvent.KEYCODE_SPACE -> GlfwCodes.KEY_SPACE
            KeyEvent.KEYCODE_ESCAPE -> GlfwCodes.KEY_ESCAPE
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> GlfwCodes.KEY_ENTER
            KeyEvent.KEYCODE_TAB -> GlfwCodes.KEY_TAB
            KeyEvent.KEYCODE_DEL -> GlfwCodes.KEY_BACKSPACE
            KeyEvent.KEYCODE_DPAD_UP -> GlfwCodes.KEY_UP
            KeyEvent.KEYCODE_DPAD_DOWN -> GlfwCodes.KEY_DOWN
            KeyEvent.KEYCODE_DPAD_LEFT -> GlfwCodes.KEY_LEFT
            KeyEvent.KEYCODE_DPAD_RIGHT -> GlfwCodes.KEY_RIGHT
            KeyEvent.KEYCODE_SHIFT_LEFT, KeyEvent.KEYCODE_SHIFT_RIGHT -> GlfwCodes.KEY_LEFT_SHIFT
            KeyEvent.KEYCODE_CTRL_LEFT, KeyEvent.KEYCODE_CTRL_RIGHT -> GlfwCodes.KEY_LEFT_CONTROL
            KeyEvent.KEYCODE_ALT_LEFT, KeyEvent.KEYCODE_ALT_RIGHT -> GlfwCodes.KEY_LEFT_ALT
            else -> null
        }
    }
}
