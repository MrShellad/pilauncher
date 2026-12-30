/*
 * OreLauncher Android OreUI Virtual Touch Controls Overlay (Phase 4.1)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min

/**
 * OreUI-styled virtual touch overlay rendered over `GameActivity`'s `SurfaceView`.
 *
 * Features:
 * - Bottom-left virtual analog stick translating drag angles to GLFW WASD + full-forward auto-sprint.
 * - Right-hand action buttons (Jump, Sneak toggle, Attack hold, Use) + top utility bar
 *   (`ESC`, `INV`, `CHAT`+IME, `F5`, `F3`, `MOUSE` mode toggle).
 * - Background touch surface handling relative camera look when cursor is grabbed, or direct
 *   menu tap/drag cursor positioning when mouse mode is active.
 * - Safe-area inset handling (`displayCutout` + gesture bars) and automatic hide/show when
 *   a physical controller becomes active.
 */
@SuppressLint("ViewConstructor")
class ControlOverlayView(
    context: Context,
    private val sink: ControlSink,
    private val layout: ControlLayout,
    private val onRequestChatIme: () -> Unit,
    private val onTouchActivity: () -> Unit = {},
) : FrameLayout(context) {
    private val safeInsets = Rect()
    private val buttonViews = mutableListOf<Pair<VirtualControlButton, TextView>>()
    private val toggledButtons = mutableSetOf<String>()
    private var joystickView: VirtualJoystickView? = null
    private var hiddenForGamepad = false

    private var lookPointerId = MotionEvent.INVALID_POINTER_ID
    private var lastLookX = 0f
    private var lastLookY = 0f
    private var downLookX = 0f
    private var downLookY = 0f
    private var downTimestampMs = 0L

    init {
        isClickable = false
        isFocusable = false
        alpha = layout.opacity
        buildControls()
    }

    fun setAutoHiddenForGamepad(hidden: Boolean) {
        if (hiddenForGamepad == hidden) return
        hiddenForGamepad = hidden
        val vis = if (hidden) View.GONE else View.VISIBLE
        joystickView?.visibility = vis
        buttonViews.forEach { (_, view) -> view.visibility = vis }
    }

    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            insets.displayCutout?.let { cutout ->
                safeInsets.set(
                    cutout.safeInsetLeft,
                    cutout.safeInsetTop,
                    cutout.safeInsetRight,
                    cutout.safeInsetBottom,
                )
            }
        }
        requestLayout()
        return super.onApplyWindowInsets(insets)
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        super.onLayout(changed, left, top, right, bottom)
        val usableLeft = safeInsets.left + dp(8)
        val usableTop = safeInsets.top + dp(8)
        val usableWidth = (right - left - safeInsets.left - safeInsets.right - dp(16)).coerceAtLeast(1)
        val usableHeight = (bottom - top - safeInsets.top - safeInsets.bottom - dp(16)).coerceAtLeast(1)

        for ((spec, view) in buttonViews) {
            val w = dp(spec.widthDp)
            val h = dp(spec.heightDp)
            val bx = usableLeft + (usableWidth * spec.xFraction).toInt().coerceIn(0, (usableWidth - w).coerceAtLeast(0))
            val by = usableTop + (usableHeight * spec.yFraction).toInt().coerceIn(0, (usableHeight - h).coerceAtLeast(0))
            view.layout(bx, by, bx + w, by + h)
        }

        joystickView?.let { joy ->
            val size = dp(136)
            val jx = usableLeft + dp(14)
            val jy = (bottom - top - safeInsets.bottom - dp(20) - size).coerceAtLeast(usableTop)
            joy.layout(jx, jy, jx + size, jy + size)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (hiddenForGamepad && event.actionMasked == MotionEvent.ACTION_DOWN) {
            onTouchActivity()
            setAutoHiddenForGamepad(false)
        }

        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val idx = event.actionIndex
                if (lookPointerId == MotionEvent.INVALID_POINTER_ID) {
                    lookPointerId = event.getPointerId(idx)
                    lastLookX = event.getX(idx)
                    lastLookY = event.getY(idx)
                    downLookX = lastLookX
                    downLookY = lastLookY
                    downTimestampMs = event.eventTime
                    if (!sink.isCursorGrabbed()) {
                        sink.sendCursorPos(lastLookX, lastLookY)
                    }
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(lookPointerId)
                if (idx >= 0) {
                    val x = event.getX(idx)
                    val y = event.getY(idx)
                    val dx = x - lastLookX
                    val dy = y - lastLookY
                    lastLookX = x
                    lastLookY = y
                    if (sink.isCursorGrabbed()) {
                        sink.sendCursorDelta(dx * 1.15f, dy * 1.15f)
                    } else {
                        sink.sendCursorPos(x, y)
                    }
                }
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP, MotionEvent.ACTION_CANCEL -> {
                val idx = event.actionIndex
                if (event.getPointerId(idx) == lookPointerId) {
                    val moved = hypot(event.getX(idx) - downLookX, event.getY(idx) - downLookY)
                    val duration = event.eventTime - downTimestampMs
                    // Quick tap on empty area triggers left click in menu mode or use/attack in grabbed mode.
                    if (moved < dp(12) && duration < 240L) {
                        val btn = if (sink.isCursorGrabbed()) {
                            GlfwCodes.MOUSE_BUTTON_RIGHT
                        } else {
                            GlfwCodes.MOUSE_BUTTON_LEFT
                        }
                        sink.sendMouseButton(btn, true)
                        sink.sendMouseButton(btn, false)
                    }
                    lookPointerId = MotionEvent.INVALID_POINTER_ID
                }
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun buildControls() {
        if (layout.showJoystick) {
            val joy = VirtualJoystickView(
                context = context,
                autoSprint = layout.autoSprintOnFullForward,
                onDirectionChanged = { w, a, s, d, sprint ->
                    updateMovementKeys(w, a, s, d, sprint)
                },
            )
            joystickView = joy
            addView(joy, LayoutParams(dp(136), dp(136)))
        }

        for (spec in layout.buttons) {
            val btn = TextView(context).apply {
                text = spec.label
                gravity = Gravity.CENTER
                setTextColor(Color.WHITE)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                background = makeOreButtonDrawable(active = false)
                setOnTouchListener { v, ev ->
                    onTouchActivity()
                    handleButtonTouch(spec, v as TextView, ev)
                    true
                }
            }
            buttonViews.add(spec to btn)
            addView(btn, LayoutParams(dp(spec.widthDp), dp(spec.heightDp)))
        }
    }

    private fun handleButtonTouch(spec: VirtualControlButton, view: TextView, ev: MotionEvent) {
        when (ev.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                if (spec.togglesMouseMode) {
                    val nowGrabbed = !sink.isCursorGrabbed()
                    sink.setCursorGrabbed(nowGrabbed)
                    val mouseActive = !nowGrabbed
                    if (mouseActive) toggledButtons.add(spec.id) else toggledButtons.remove(spec.id)
                    view.background = makeOreButtonDrawable(active = mouseActive)
                    return
                }
                if (spec.opensChatIme) {
                    spec.glfwKey?.let {
                        sink.sendKey(it, pressed = true)
                        sink.sendKey(it, pressed = false)
                    }
                    onRequestChatIme()
                    return
                }
                if (spec.toggleable) {
                    val active = if (toggledButtons.contains(spec.id)) {
                        toggledButtons.remove(spec.id)
                        false
                    } else {
                        toggledButtons.add(spec.id)
                        true
                    }
                    view.background = makeOreButtonDrawable(active = active)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = active) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = active) }
                } else {
                    view.background = makeOreButtonDrawable(active = true)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = true) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = true) }
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (!spec.toggleable && !spec.togglesMouseMode && !spec.opensChatIme) {
                    view.background = makeOreButtonDrawable(active = false)
                    spec.glfwKey?.let { sink.sendKey(it, pressed = false) }
                    spec.mouseButton?.let { sink.sendMouseButton(it, pressed = false) }
                }
            }
        }
    }

    private var keyW = false
    private var keyA = false
    private var keyS = false
    private var keyD = false
    private var keySprint = false

    private fun updateMovementKeys(w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) {
        if (w != keyW) {
            keyW = w
            sink.sendKey(GlfwCodes.KEY_W, pressed = w)
        }
        if (a != keyA) {
            keyA = a
            sink.sendKey(GlfwCodes.KEY_A, pressed = a)
        }
        if (s != keyS) {
            keyS = s
            sink.sendKey(GlfwCodes.KEY_S, pressed = s)
        }
        if (d != keyD) {
            keyD = d
            sink.sendKey(GlfwCodes.KEY_D, pressed = d)
        }
        if (sprint != keySprint) {
            keySprint = sprint
            sink.sendKey(GlfwCodes.KEY_LEFT_CONTROL, pressed = sprint)
        }
    }

    private fun makeOreButtonDrawable(active: Boolean): GradientDrawable = GradientDrawable().apply {
        shape = GradientDrawable.RECTANGLE
        setColor(if (active) Color.argb(225, 60, 133, 39) else Color.argb(185, 30, 30, 31))
        setStroke(dp(2), if (active) Color.WHITE else Color.rgb(122, 124, 128))
    }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()

    private class VirtualJoystickView(
        context: Context,
        private val autoSprint: Boolean,
        private val onDirectionChanged: (w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) -> Unit,
    ) : View(context) {
        private val basePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(145, 30, 30, 31)
            style = Paint.Style.FILL
        }
        private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(210, 132, 134, 138)
            style = Paint.Style.STROKE
            strokeWidth = 4f
        }
        private val knobPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            color = Color.argb(220, 210, 212, 216)
            style = Paint.Style.FILL
        }

        private var normX = 0f
        private var normY = 0f
        private var activePointerId = MotionEvent.INVALID_POINTER_ID

        override fun onDraw(canvas: Canvas) {
            val cx = width / 2f
            val cy = height / 2f
            val radius = min(cx, cy) - 8f
            canvas.drawCircle(cx, cy, radius, basePaint)
            canvas.drawCircle(cx, cy, radius, borderPaint)
            val knobR = radius * 0.36f
            canvas.drawCircle(cx + normX * (radius - knobR), cy + normY * (radius - knobR), knobR, knobPaint)
        }

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(event: MotionEvent): Boolean {
            when (event.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    activePointerId = event.getPointerId(0)
                    updateFromTouch(event.x, event.y)
                    return true
                }
                MotionEvent.ACTION_MOVE -> {
                    val idx = event.findPointerIndex(activePointerId)
                    if (idx >= 0) updateFromTouch(event.getX(idx), event.getY(idx))
                    return true
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    activePointerId = MotionEvent.INVALID_POINTER_ID
                    normX = 0f
                    normY = 0f
                    onDirectionChanged(false, false, false, false, false)
                    invalidate()
                    return true
                }
            }
            return super.onTouchEvent(event)
        }

        private fun updateFromTouch(x: Float, y: Float) {
            val cx = width / 2f
            val cy = height / 2f
            val maxR = (min(cx, cy) - 12f).coerceAtLeast(1f)
            var dx = (x - cx) / maxR
            var dy = (y - cy) / maxR
            val dist = hypot(dx, dy)
            if (dist > 1f) {
                dx /= dist
                dy /= dist
            }
            normX = dx
            normY = dy
            val w = dy < -0.32f
            val s = dy > 0.32f
            val a = dx < -0.32f
            val d = dx > 0.32f
            val sprint = autoSprint && dy < -0.82f && abs(dx) < 0.45f
            onDirectionChanged(w, a, s, d, sprint)
            invalidate()
        }
    }
}
