/*
 * OreLauncher Android MCPE-Style Touch Sub-Widgets (Joystick, Classic D-Pad, 1–9 Hotbar Strip)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import kotlin.math.abs
import kotlin.math.hypot
import kotlin.math.min

/**
 * MCPE-style rounded-square virtual touch joystick with tactile square thumb knob
 * and full-forward auto-sprint green ring feedback.
 */
@SuppressLint("ViewConstructor")
class McpeJoystickView(
    context: Context,
    var autoSprint: Boolean,
    private val onDirectionChanged: (w: Boolean, a: Boolean, s: Boolean, d: Boolean, sprint: Boolean) -> Unit,
    private val onAnalogChanged: ((nx: Float, ny: Float) -> Unit)? = null,
) : View(context) {
    private val basePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(105, 166, 170, 178)
        style = Paint.Style.FILL
    }
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(185, 224, 228, 236)
        style = Paint.Style.STROKE
        strokeWidth = 3.5f
    }
    private val sprintBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(240, 118, 236, 92)
        style = Paint.Style.STROKE
        strokeWidth = 4.5f
    }
    private val knobFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(195, 214, 218, 226)
        style = Paint.Style.FILL
    }
    private val knobBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(220, 42, 44, 50)
        style = Paint.Style.STROKE
        strokeWidth = 3f
    }

    private val outerRect = RectF()
    private val knobRect = RectF()

    private var normX = 0f
    private var normY = 0f
    private var sprinting = false
    private var activePointerId = MotionEvent.INVALID_POINTER_ID

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 1f || h <= 1f) return
        val inset = 6f
        val corner = min(w, h) * 0.14f
        outerRect.set(inset, inset, w - inset, h - inset)
        canvas.drawRoundRect(outerRect, corner, corner, basePaint)
        canvas.drawRoundRect(outerRect, corner, corner, if (sprinting) sprintBorderPaint else borderPaint)

        val knobSize = min(w, h) * 0.34f
        val half = knobSize * 0.5f
        val travelX = (w * 0.5f - inset - half).coerceAtLeast(1f)
        val travelY = (h * 0.5f - inset - half).coerceAtLeast(1f)
        val kx = w * 0.5f + normX * travelX
        val ky = h * 0.5f + normY * travelY
        knobRect.set(kx - half, ky - half, kx + half, ky + half)
        canvas.drawRoundRect(knobRect, corner * 0.55f, corner * 0.55f, knobFillPaint)
        canvas.drawRoundRect(knobRect, corner * 0.55f, corner * 0.55f, knobBorderPaint)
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
                sprinting = false
                onAnalogChanged?.invoke(0f, 0f)
                onDirectionChanged(false, false, false, false, false)
                invalidate()
                return true
            }
        }
        return super.onTouchEvent(event)
    }

    private fun updateFromTouch(x: Float, y: Float) {
        val cx = width * 0.5f
        val cy = height * 0.5f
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
 * Classic MCPE 3×3 Cross D-Pad with diagonal slide support and center Sneak toggle.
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

    private val cellPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.FILL }
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(200, 42, 44, 50)
        style = Paint.Style.STROKE
        strokeWidth = 3f
    }
    private val arrowPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(24, 26, 30)
        style = Paint.Style.FILL
    }
    private val rect = RectF()
    private val tri = Path()

    private var curW = false
    private var curA = false
    private var curS = false
    private var curD = false
    private var pointerId = MotionEvent.INVALID_POINTER_ID
    private var startedOnCenter = false

    override fun onDraw(canvas: Canvas) {
        val cell = min(width, height) / 3f
        val pad = 3.5f
        drawCell(canvas, 1, 0, cell, pad, curW, 0f)
        drawCell(canvas, 0, 1, cell, pad, curA, 270f)
        drawCell(canvas, 2, 1, cell, pad, curD, 90f)
        drawCell(canvas, 1, 2, cell, pad, curS, 180f)

        rect.set(cell + pad, cell + pad, cell * 2f - pad, cell * 2f - pad)
        cellPaint.color = if (sneakActive) Color.argb(215, 76, 168, 52) else Color.argb(155, 166, 170, 178)
        canvas.drawRoundRect(rect, 7f, 7f, cellPaint)
        canvas.drawRoundRect(rect, 7f, 7f, borderPaint)
        arrowPaint.color = if (sneakActive) Color.WHITE else Color.rgb(24, 26, 30)
        val cx = cell * 1.5f
        val cy = cell * 1.5f
        canvas.drawCircle(cx, cy, cell * 0.16f, arrowPaint)
        arrowPaint.color = Color.rgb(24, 26, 30)
    }

    private fun drawCell(
        canvas: Canvas,
        col: Int,
        row: Int,
        cell: Float,
        pad: Float,
        active: Boolean,
        angleDeg: Float,
    ) {
        rect.set(col * cell + pad, row * cell + pad, (col + 1) * cell - pad, (row + 1) * cell - pad)
        cellPaint.color = if (active) Color.argb(225, 222, 226, 234) else Color.argb(160, 166, 170, 178)
        canvas.drawRoundRect(rect, 7f, 7f, cellPaint)
        canvas.drawRoundRect(rect, 7f, 7f, borderPaint)

        val cx = rect.centerX()
        val cy = rect.centerY()
        val r = cell * 0.22f
        canvas.save()
        canvas.rotate(angleDeg, cx, cy)
        tri.reset()
        tri.moveTo(cx, cy - r * 0.85f)
        tri.lineTo(cx + r * 0.82f, cy + r * 0.55f)
        tri.lineTo(cx - r * 0.82f, cy + r * 0.55f)
        tri.close()
        canvas.drawPath(tri, arrowPaint)
        canvas.restore()
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                pointerId = event.getPointerId(0)
                val col = ((event.x / width.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
                val row = ((event.y / height.coerceAtLeast(1)) * 3f).toInt().coerceIn(0, 2)
                startedOnCenter = (col == 1 && row == 1)
                if (!startedOnCenter) updateDirectionFromPos(event.x, event.y)
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val idx = event.findPointerIndex(pointerId)
                if (idx >= 0 && !startedOnCenter) updateDirectionFromPos(event.getX(idx), event.getY(idx))
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (startedOnCenter && event.actionMasked == MotionEvent.ACTION_UP) {
                    onSneakToggle()
                }
                startedOnCenter = false
                pointerId = MotionEvent.INVALID_POINTER_ID
                setDir(false, false, false, false)
                return true
            }
        }
        return super.onTouchEvent(event)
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
    private val highlightPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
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
            canvas.drawRoundRect(rect, 4f, 4f, highlightPaint)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            val slot = ((event.x / width.coerceAtLeast(1)) * 9f).toInt().coerceIn(0, 8)
            activeSlot = slot
            onSlotSelected(slot)
            invalidate()
            removeCallbacks(clearFlash)
            postDelayed(clearFlash, 150L)
            return true
        }
        return true
    }
}
