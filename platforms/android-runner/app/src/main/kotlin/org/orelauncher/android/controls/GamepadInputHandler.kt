/*
 * OreLauncher Android Dual-Track In-Game Physical Gamepad Handler (Phase 4.4)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.os.Handler
import android.os.Looper
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import kotlin.math.abs

/**
 * Dual-track physical gamepad input handler inside `:game` (`GameActivity`):
 *
 * - **Track 1 (`keyboard_mouse_emulation`, default for Vanilla)**: Zero-mod mapping translating left stick
 *   to WASD, right stick to smooth 60Hz camera look / menu cursor, RT/LT to attack/use, LB/RB
 *   to hotbar wheel scroll, A/B/X/Y to Jump/Sneak/Inventory/Drop, Start/Select to Esc/F5.
 * - **Track 2 (`native_gamepad`)**: Passes raw normalized GLFW gamepad axes & button mask directly
 *   for Controlify / MidnightControls mods.
 * - **`auto`**: Emits native gamepad state while keeping zero-mod KBM emulation active so
 *   unmodded Vanilla works immediately out of the box.
 */
class GamepadInputHandler(
    private val sink: ControlSink,
    rawMode: String,
    private val onPhysicalGamepadActive: () -> Unit = {},
) {
    private val mode: String = when (rawMode.trim().lowercase()) {
        "keyboard_mouse_emulation", "emulated_kbm", "kbm" -> MODE_KBM_EMULATION
        "native_gamepad", "native_mod", "native" -> MODE_NATIVE_GAMEPAD
        else -> MODE_AUTO
    }
    private val mainHandler = Handler(Looper.getMainLooper())
    private var running = false

    private var leftX = 0f
    private var leftY = 0f
    private var rightX = 0f
    private var rightY = 0f
    private var lTrigger = 0f
    private var rTrigger = 0f

    private var keyW = false
    private var keyA = false
    private var keyS = false
    private var keyD = false
    private var attackDown = false
    private var useDown = false
    private var buttonsMask = 0

    private val tickRunnable = object : Runnable {
        override fun run() {
            if (!running) return
            pumpRightStick()
            if (mode != MODE_KBM_EMULATION) {
                sink.sendGamepadState(
                    buttonsMask,
                    floatArrayOf(leftX, leftY, rightX, rightY, lTrigger, rTrigger),
                )
            }
            mainHandler.postDelayed(this, 16L)
        }
    }

    fun start() {
        if (running) return
        running = true
        mainHandler.post(tickRunnable)
    }

    fun stop() {
        running = false
        mainHandler.removeCallbacks(tickRunnable)
    }

    fun handleKeyEvent(event: KeyEvent): Boolean {
        if (!isGamepadSource(event.source)) return false
        if (event.repeatCount > 0) return true
        val pressed = when (event.action) {
            KeyEvent.ACTION_DOWN -> true
            KeyEvent.ACTION_UP -> false
            else -> return false
        }
        onPhysicalGamepadActive()
        updateButtonMask(event.keyCode, pressed)

        if (mode == MODE_NATIVE_GAMEPAD) {
            return true
        }

        when (event.keyCode) {
            KeyEvent.KEYCODE_BUTTON_A -> sink.sendKey(GlfwCodes.KEY_SPACE, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_B -> sink.sendKey(GlfwCodes.KEY_LEFT_SHIFT, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_X -> sink.sendKey(GlfwCodes.KEY_E, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_Y -> sink.sendKey(GlfwCodes.KEY_Q, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_THUMBL -> sink.sendKey(GlfwCodes.KEY_LEFT_CONTROL, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_START -> sink.sendKey(GlfwCodes.KEY_ESCAPE, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_SELECT -> sink.sendKey(GlfwCodes.KEY_F5, pressed = pressed)
            KeyEvent.KEYCODE_BUTTON_L1 -> if (pressed) sink.sendScroll(0.0, 1.0)
            KeyEvent.KEYCODE_BUTTON_R1 -> if (pressed) sink.sendScroll(0.0, -1.0)
            KeyEvent.KEYCODE_BUTTON_L2 -> sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_RIGHT, pressed)
            KeyEvent.KEYCODE_BUTTON_R2 -> sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, pressed)
            KeyEvent.KEYCODE_DPAD_UP -> sink.sendKey(GlfwCodes.KEY_F3, pressed = pressed)
            KeyEvent.KEYCODE_DPAD_DOWN -> sink.sendKey(GlfwCodes.KEY_F, pressed = pressed)
            else -> return false
        }
        return true
    }

    fun handleMotionEvent(event: MotionEvent): Boolean {
        if ((event.source and InputDevice.SOURCE_JOYSTICK) != InputDevice.SOURCE_JOYSTICK ||
            event.action != MotionEvent.ACTION_MOVE
        ) {
            return false
        }
        onPhysicalGamepadActive()
        leftX = applyDeadzone(event.getAxisValue(MotionEvent.AXIS_X), 0.22f)
        leftY = applyDeadzone(event.getAxisValue(MotionEvent.AXIS_Y), 0.22f)
        rightX = applyDeadzone(event.getAxisValue(MotionEvent.AXIS_Z), 0.16f)
        rightY = applyDeadzone(event.getAxisValue(MotionEvent.AXIS_RZ), 0.16f)
        lTrigger = maxOf(
            event.getAxisValue(MotionEvent.AXIS_LTRIGGER),
            event.getAxisValue(MotionEvent.AXIS_BRAKE),
        )
        rTrigger = maxOf(
            event.getAxisValue(MotionEvent.AXIS_RTRIGGER),
            event.getAxisValue(MotionEvent.AXIS_GAS),
        )

        if (mode != MODE_NATIVE_GAMEPAD) {
            syncMovementAndTriggers()
        }
        return true
    }

    private fun syncMovementAndTriggers() {
        val nextW = leftY < -0.35f
        val nextS = leftY > 0.35f
        val nextA = leftX < -0.35f
        val nextD = leftX > 0.35f
        if (nextW != keyW) {
            keyW = nextW
            sink.sendKey(GlfwCodes.KEY_W, pressed = nextW)
        }
        if (nextS != keyS) {
            keyS = nextS
            sink.sendKey(GlfwCodes.KEY_S, pressed = nextS)
        }
        if (nextA != keyA) {
            keyA = nextA
            sink.sendKey(GlfwCodes.KEY_A, pressed = nextA)
        }
        if (nextD != keyD) {
            keyD = nextD
            sink.sendKey(GlfwCodes.KEY_D, pressed = nextD)
        }

        val nextAttack = rTrigger >= 0.50f
        if (nextAttack != attackDown) {
            attackDown = nextAttack
            sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_LEFT, nextAttack)
        }
        val nextUse = lTrigger >= 0.50f
        if (nextUse != useDown) {
            useDown = nextUse
            sink.sendMouseButton(GlfwCodes.MOUSE_BUTTON_RIGHT, nextUse)
        }
    }

    private fun pumpRightStick() {
        if (mode == MODE_NATIVE_GAMEPAD) return
        if (rightX == 0f && rightY == 0f) return
        val speed = if (sink.isCursorGrabbed()) 16.5f else 11.0f
        sink.sendCursorDelta(rightX * speed, rightY * speed)
    }

    private fun updateButtonMask(keyCode: Int, pressed: Boolean) {
        val bit = when (keyCode) {
            KeyEvent.KEYCODE_BUTTON_A -> 1 shl 0
            KeyEvent.KEYCODE_BUTTON_B -> 1 shl 1
            KeyEvent.KEYCODE_BUTTON_X -> 1 shl 2
            KeyEvent.KEYCODE_BUTTON_Y -> 1 shl 3
            KeyEvent.KEYCODE_BUTTON_L1 -> 1 shl 4
            KeyEvent.KEYCODE_BUTTON_R1 -> 1 shl 5
            KeyEvent.KEYCODE_BUTTON_SELECT -> 1 shl 6
            KeyEvent.KEYCODE_BUTTON_START -> 1 shl 7
            KeyEvent.KEYCODE_BUTTON_THUMBL -> 1 shl 8
            KeyEvent.KEYCODE_BUTTON_THUMBR -> 1 shl 9
            else -> 0
        }
        if (bit == 0) return
        buttonsMask = if (pressed) buttonsMask or bit else buttonsMask and bit.inv()
    }

    private fun applyDeadzone(raw: Float, dz: Float): Float = if (abs(raw) < dz) 0f else raw

    private fun isGamepadSource(source: Int): Boolean =
        (source and InputDevice.SOURCE_GAMEPAD) == InputDevice.SOURCE_GAMEPAD ||
            (source and InputDevice.SOURCE_JOYSTICK) == InputDevice.SOURCE_JOYSTICK ||
            (source and InputDevice.SOURCE_DPAD) == InputDevice.SOURCE_DPAD

    companion object {
        const val MODE_AUTO = "auto"
        const val MODE_KBM_EMULATION = "keyboard_mouse_emulation"
        const val MODE_NATIVE_GAMEPAD = "native_gamepad"
    }
}
