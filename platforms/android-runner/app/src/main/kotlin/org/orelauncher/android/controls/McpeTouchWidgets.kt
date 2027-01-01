/*
 * OreLauncher Android MCBE-Style Pixel-Art Touch Sub-Widgets (Joystick, Classic D-Pad, 1–9 Hotbar)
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
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * MCBE-style pixel-beveled square virtual joystick with crisp pixel thumb square,
 * full-forward auto-sprint emerald highlight, and safe multi-touch pointer isolation.
 */
@SuppressLint("ViewConstructor")
class McpeJoystickView(
    context: Context,
    var autoSprint: Boolean,
    private val onDirectionChanged: (w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) -> Unit,
    private val onAnalogChanged: ((nx: Float, ny: Float) -> Unit)? = null,
) : View(context) {
    private val padDst = Rect()
    private val knobDst = Rect()

    private var normX = 0f
    private var normY = 0f
    private var sprinting = false
    private var activePointerId = MotionEvent.INVALID_POINTER_ID

    override fun onDraw(canvas: Canvas) {
        val w = width
        val h = height
        if (w <= 1 || h <= 1) return

        padDst.set(0, 0, w, h)
        val padBitmap = McpePixelSprites.getFrameSprite(
            state = McpePixelSprites.ButtonVisualState.NORMAL,
            gridSize = 36,
            translucentOuterPad = true,
            sprintHighlight = sprinting,
        )
        McpePixelSprites.drawBitmapNearest(canvas, padBitmap, padDst)

        val knobSize = (min(w, h) * 0.34f).roundToInt().coerceAtLeast(16)
        val half = knobSize / 2
        val margin = (min(w, h) * 0.08f).roundToInt().coerceAtLeast(4)
        val travelX = (w / 2 - margin - half).coerceAtLeast(1)
        val travelY = (h / 2 - margin - half).coerceAtLeast(1)
        val kx = (w / 2 + normX * travelX).roundToInt()
        val ky = (h / 2 + normY * travelY).roundToInt()
        knobDst.set(kx - half, ky - half, kx - half + knobSize, ky - half + knobSize)

        val knobState = when {
            sprinting -> McpePixelSprites.ButtonVisualState.ACTIVE
            activePointerId != MotionEvent.INVALID_POINTER_ID -> McpePixelSprites.ButtonVisualState.PRESSED
            else -> McpePixelSprites.ButtonVisualState.NORMAL
        }
        val knobBitmap = McpePixelSprites.getFrameSprite(state = knobState, gridSize = 18)
        McpePixelSprites.drawBitmapNearest(canvas, knobBitmap, knobDst)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                if (activePointerId == MotionEvent.INVALID_POINTER_ID) {
                    val idx = event.actionIndex
                    activePointerId = event.getPointerId(idx)
                    updateFromTouch(event.getX(idx), event.getY(idx))
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(activePointerId)
                if (idx >= 0) updateFromTouch(event.getX(idx), event.getY(idx))
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val idx = event.actionIndex
                if (event.getPointerId(idx) == activePointerId) {
                    resetStick()
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                resetStick()
                return true
            }
        }
        return true
    }

    private fun resetStick() {
        activePointerId = MotionEvent.INVALID_POINTER_ID
        normX = 0f
        normY = 0f
        sprinting = false
        onAnalogChanged?.invoke(0f, 0f)
        onDirectionChanged(false, false, false, false, false)
        invalidate()
    }

    private fun updateFromTouch(x: Float, y: Float) {
        val cx = width * 0.5f
        val cy = height * 0.5f
        val maxR = (min(cx, cy) * 0.84f).coerceAtLeast(1f)
        var dx = (x - cx) / maxR
        var dy = (y - cy) / maxR
        val dist = hypot(dx, dy)
        if (dist > 1f) {
            dx /= dist
            dy /= dist
        }
        normX = dx
        normY = dy
        val w = dy < -0.26f
        val s = dy > 0.26f
        val a = dx < -0.26f
        val d = dx > 0.26f
        val sprint = autoSprint && dy < -0.78f && abs(dx) < 0.48f
        sprinting = sprint
        onAnalogChanged?.invoke(normX, normY)
        onDirectionChanged(w, a, s, d, sprint)
        invalidate()
    }
}

/**
 * Classic MCBE 3x3 pixel-beveled Cross D-Pad with diagonal slide support,
 * center Sneak toggle, and safe multi-touch pointer isolation.
 */
@SuppressLint("ViewConstructor")
class McpeDpadView(
    context: Context,
    private val onDirectionChanged: (w: Boolean, a: Boolean, s: Boolean, d: Boolean) -> Unit,
    private val onSneakToggle: () -> Unit,
) : View(context) {
    var sneakActive: Boolean = false
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }

    private val cellDst = Rect()
    private var curW = false
    private var curA = false
    private var curS = false
    private var curD = false
    private var pointerId = MotionEvent.INVALID_POINTER_ID
    private var startedOnCenter = false

    override fun onDraw(canvas: Canvas) {
        val cell = (min(width, height) / 3f).roundToInt().coerceAtLeast(12)
        val pad = 2

        drawCell(canvas, 1, 0, cell, pad, ControlIconKind.DPAD_UP, curW)
        drawCell(canvas, 0, 1, cell, pad, ControlIconKind.DPAD_LEFT, curA)
        drawCell(canvas, 2, 1, cell, pad, ControlIconKind.DPAD_RIGHT, curD)
        drawCell(canvas, 1, 2, cell, pad, ControlIconKind.DPAD_DOWN, curS)

        cellDst.set(cell + pad, cell + pad, cell * 2 - pad, cell * 2 - pad)
        val centerState = if (sneakActive) {
            McpePixelSprites.ButtonVisualState.ACTIVE
        } else {
            McpePixelSprites.ButtonVisualState.NORMAL
        }
        val centerBmp = McpePixelSprites.getButtonSprite(ControlIconKind.SNEAK, centerState, gridSize = 24)
        McpePixelSprites.drawBitmapNearest(canvas, centerBmp, cellDst)
    }

    private fun drawCell(
        canvas: Canvas,
        col: Int,
        row: Int,
        cell: Int,
        pad: Int,
        icon: ControlIconKind,
        pressed: Boolean,
    ) {
        cellDst.set(col * cell + pad, row * cell + pad, (col + 1) * cell - pad, (row + 1) * cell - pad)
        val state = if (pressed) {
            McpePixelSprites.ButtonVisualState.PRESSED
        } else {
            McpePixelSprites.ButtonVisualState.NORMAL
        }
        val bmp = McpePixelSprites.getButtonSprite(icon, state, gridSize = 24)
        McpePixelSprites.drawBitmapNearest(canvas, bmp, cellDst)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                if (pointerId == MotionEvent.INVALID_POINTER_ID) {
                    val idx = event.actionIndex
                    pointerId = event.getPointerId(idx)
                    val x = event.getX(idx)
                    val y = event.getY(idx)
                    val col = ((x / width.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
                    val row = ((y / height.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
                    startedOnCenter = (col == 1 && row == 1)
                    if (!startedOnCenter) updateDirectionFromPos(x, y)
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(pointerId)
                if (idx >= 0 && !startedOnCenter) updateDirectionFromPos(event.getX(idx), event.getY(idx))
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val idx = event.actionIndex
                if (event.getPointerId(idx) == pointerId) {
                    if (startedOnCenter) onSneakToggle()
                    resetDpad()
                }
                return true
            }
            MotionEvent.ACTION_CANCEL -> {
                resetDpad()
                return true
            }
        }
        return true
    }

    private fun resetDpad() {
        startedOnCenter = false
        pointerId = MotionEvent.INVALID_POINTER_ID
        setDir(false, false, false, false)
    }

    private fun updateDirectionFromPos(x: Float, y: Float) {
        val col = ((x / width.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
        val row = ((y / height.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
        when {
            row == 0 && col == 1 -> setDir(w = true, a = false, s = false, d = false)
            row == 0 && col == 0 -> setDir(w = true, a = true, s = false, d = false)
            row == 0 && col == 2 -> setDir(w = true, a = false, s = false, d = true)
            row == 1 && col == 0 -> setDir(w = false, a = true, s = false, d = false)
            row == 1 && col == 2 -> setDir(w = false, a = false, s = false, d = true)
            row == 2 && col == 1 -> setDir(w = false, a = false, s = true, d = false)
            row == 2 && col == 0 -> setDir(w = false, a = true, s = true, d = false)
            row == 2 && col == 2 -> setDir(w = false, a = false, s = true, d = true)
            else -> setDir(false, false, false, false)
        }
    }

    private fun setDir(w: Boolean, a: Boolean, s: Boolean, d: Boolean) {
        if (w == curW && a == curA && s == curS && d == curD) return
        curW = w
        curA = a
        curS = s
        curD = d
        onDirectionChanged(w, a, s, d)
        invalidate()
    }
}

/**
 * Transparent 9-slot bottom hotbar touch overlay mapping direct finger taps to keys `1`–`9`.
 */
@SuppressLint("ViewConstructor")
class HotbarTouchStripView(
    context: Context,
    private val onSlotSelected: (slotIndex: Int) -> Unit,
) : View(context) {
    private var activeSlot = -1
    private val clearFlash = Runnable {
        activeSlot = -1
        invalidate()
    }
    private val highlightPaint = Paint().apply {
        color = Color.argb(115, 255, 255, 255)
        style = Paint.Style.FILL
    }
    private val rect = RectF()

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 1f || h <= 1f) return
        if (activeSlot in 0..8) {
            val slotW = w / 9f
            rect.set(activeSlot * slotW + 2f, 2f, (activeSlot + 1) * slotW - 2f, h - 2f)
            canvas.drawRect(rect, highlightPaint)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN || event.actionMasked == MotionEvent.ACTION_POINTER_DOWN) {
            val idx = event.actionIndex
            val slot = ((event.getX(idx) / width.coerceAtLeast(1)) * 9f).toInt().coerceIn(0, 8)
            activeSlot = slot
            onSlotSelected(slot)
            removeCallbacks(clearFlash)
            postDelayed(clearFlash, 140L)
            invalidate()
            return true
        }
        return true
    }
}
