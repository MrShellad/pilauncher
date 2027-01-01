/*
 * OreLauncher Android MCPE-Style Vector Control Icons & Action Button View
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
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin

enum class ControlIconKind {
    ATTACK,
    USE,
    JUMP,
    SNEAK,
    SPRINT,
    INVENTORY,
    PAUSE,
    CHAT,
    CAMERA,
    DEBUG_F3,
    MOUSE,
    KEYBOARD,
    SETTINGS,
    GAMEPAD_MODE,
    RIGHT_CLICK,
    DPAD_UP,
    DPAD_DOWN,
    DPAD_LEFT,
    DPAD_RIGHT,
}

/**
 * Clean-room OreUI/MCPE rounded-square geometric vector icon button rendered natively on `Canvas`
 * (zero third-party/Mojang copyrighted sprites). Matches crisp translucent MCPE HUD proportions.
 */
@SuppressLint("ViewConstructor")
class McpeIconButtonView(
    context: Context,
    val icon: ControlIconKind,
    val circular: Boolean = false,
    private val labelText: String? = null,
    private val onTouchAction: (view: McpeIconButtonView, ev: MotionEvent) -> Unit,
) : View(context) {

    var isActivatedState: Boolean = false
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }

    var isPressedState: Boolean = false
        set(value) {
            if (field != value) {
                field = value
                invalidate()
            }
        }

    private val fillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val outerBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
    }
    private val innerHighlightPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
    }
    private val iconStrokePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(24, 26, 30)
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.SQUARE
        strokeJoin = Paint.Join.MITER
    }
    private val iconFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(24, 26, 30)
        style = Paint.Style.FILL
    }
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(24, 26, 30)
        textAlign = Paint.Align.CENTER
        isFakeBoldText = true
    }
    private val rect = RectF()
    private val innerRect = RectF()
    private val path = Path()

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        onTouchAction(this, event)
        return true
    }

    override fun onDraw(canvas: Canvas) {
        val w = width.toFloat()
        val h = height.toFloat()
        if (w <= 1f || h <= 1f) return
        val inset = 2.5f
        val active = isActivatedState || isPressedState

        // Translucent stone-grey MCPE tactile bevel (switches to OreUI emerald when toggled on)
        fillPaint.color = when {
            isActivatedState -> Color.argb(215, 76, 168, 52)
            isPressedState -> Color.argb(220, 214, 218, 226)
            else -> Color.argb(162, 166, 170, 178)
        }
        outerBorderPaint.color = if (active) Color.argb(245, 255, 255, 255) else Color.argb(210, 42, 44, 50)
        outerBorderPaint.strokeWidth = (min(w, h) * 0.055f).coerceAtLeast(2.5f)

        innerHighlightPaint.color = if (isActivatedState) Color.argb(160, 168, 245, 148) else Color.argb(120, 236, 240, 246)
        innerHighlightPaint.strokeWidth = 2f

        val fgColor = if (isActivatedState) Color.WHITE else Color.rgb(22, 24, 28)
        iconStrokePaint.color = fgColor
        iconFillPaint.color = fgColor
        textPaint.color = fgColor

        if (circular) {
            val r = min(w, h) * 0.5f - inset
            canvas.drawCircle(w * 0.5f, h * 0.5f, r, fillPaint)
            canvas.drawCircle(w * 0.5f, h * 0.5f, r, outerBorderPaint)
        } else {
            val corner = min(w, h) * 0.14f
            rect.set(inset, inset, w - inset, h - inset)
            canvas.drawRoundRect(rect, corner, corner, fillPaint)
            innerRect.set(inset + 3f, inset + 3f, w - inset - 3f, h - inset - 3f)
            canvas.drawRoundRect(innerRect, corner * 0.7f, corner * 0.7f, innerHighlightPaint)
            canvas.drawRoundRect(rect, corner, corner, outerBorderPaint)
        }

        val cx = w * 0.5f
        val cy = h * 0.5f
        val s = min(w, h) * 0.27f
        iconStrokePaint.strokeWidth = (min(w, h) * 0.085f).coerceAtLeast(3.5f)

        drawGlyph(canvas, cx, cy, s)
    }

    private fun drawGlyph(canvas: Canvas, cx: Float, cy: Float, s: Float) {
        path.reset()
        when (icon) {
            ControlIconKind.ATTACK -> {
                // Bold diagonal sword blade + guard + pommel
                canvas.drawLine(cx - s * 0.75f, cy + s * 0.75f, cx + s * 0.85f, cy - s * 0.85f, iconStrokePaint)
                canvas.drawLine(cx - s * 0.55f, cy + s * 0.05f, cx - s * 0.05f, cy + s * 0.55f, iconStrokePaint)
                canvas.drawRect(cx - s * 0.92f, cy + s * 0.58f, cx - s * 0.58f, cy + s * 0.92f, iconFillPaint)
            }
            ControlIconKind.USE -> {
                // Bold crosshair-plus interact/place glyph (MCPE style)
                val arm = s * 0.85f
                val gap = s * 0.26f
                canvas.drawLine(cx, cy - arm, cx, cy - gap, iconStrokePaint)
                canvas.drawLine(cx, cy + gap, cx, cy + arm, iconStrokePaint)
                canvas.drawLine(cx - arm, cy, cx - gap, cy, iconStrokePaint)
                canvas.drawLine(cx + gap, cy, cx + arm, cy, iconStrokePaint)
                canvas.drawRect(cx - s * 0.14f, cy - s * 0.14f, cx + s * 0.14f, cy + s * 0.14f, iconFillPaint)
            }
            ControlIconKind.JUMP -> {
                // Upward jump arrow over ground bar
                path.moveTo(cx, cy - s * 0.85f)
                path.lineTo(cx + s * 0.65f, cy - s * 0.10f)
                path.lineTo(cx + s * 0.24f, cy - s * 0.10f)
                path.lineTo(cx + s * 0.24f, cy + s * 0.42f)
                path.lineTo(cx - s * 0.24f, cy + s * 0.42f)
                path.lineTo(cx - s * 0.24f, cy - s * 0.10f)
                path.lineTo(cx - s * 0.65f, cy - s * 0.10f)
                path.close()
                canvas.drawPath(path, iconFillPaint)
                canvas.drawLine(cx - s * 0.72f, cy + s * 0.74f, cx + s * 0.72f, cy + s * 0.74f, iconStrokePaint)
            }
            ControlIconKind.SNEAK -> {
                // Downward crouch arrow over bar
                path.moveTo(cx, cy + s * 0.62f)
                path.lineTo(cx + s * 0.65f, cy - s * 0.12f)
                path.lineTo(cx + s * 0.24f, cy - s * 0.12f)
                path.lineTo(cx + s * 0.24f, cy - s * 0.68f)
                path.lineTo(cx - s * 0.24f, cy - s * 0.68f)
                path.lineTo(cx - s * 0.24f, cy - s * 0.12f)
                path.lineTo(cx - s * 0.65f, cy - s * 0.12f)
                path.close()
                canvas.drawPath(path, iconFillPaint)
                canvas.drawLine(cx - s * 0.72f, cy + s * 0.84f, cx + s * 0.72f, cy + s * 0.84f, iconStrokePaint)
            }
            ControlIconKind.SPRINT -> {
                // Double forward chevron `>>`
                for (offset in listOf(-s * 0.36f, s * 0.28f)) {
                    path.reset()
                    path.moveTo(cx + offset - s * 0.30f, cy - s * 0.58f)
                    path.lineTo(cx + offset + s * 0.34f, cy)
                    path.lineTo(cx + offset - s * 0.30f, cy + s * 0.58f)
                    canvas.drawPath(path, iconStrokePaint)
                }
            }
            ControlIconKind.INVENTORY -> {
                // Classic MCPE `...` three square dots
                val dot = s * 0.22f
                for (i in -1..1) {
                    val dx = cx + i * s * 0.68f
                    canvas.drawRect(dx - dot, cy - dot, dx + dot, cy + dot, iconFillPaint)
                }
            }
            ControlIconKind.PAUSE -> {
                val barW = s * 0.34f
                val barH = s * 0.76f
                canvas.drawRect(cx - s * 0.55f, cy - barH, cx - s * 0.55f + barW, cy + barH, iconFillPaint)
                canvas.drawRect(cx + s * 0.21f, cy - barH, cx + s * 0.21f + barW, cy + barH, iconFillPaint)
            }
            ControlIconKind.CHAT -> {
                rect.set(cx - s * 0.82f, cy - s * 0.66f, cx + s * 0.82f, cy + s * 0.38f)
                canvas.drawRect(rect, iconStrokePaint)
                path.moveTo(cx - s * 0.32f, cy + s * 0.42f)
                path.lineTo(cx - s * 0.56f, cy + s * 0.86f)
                path.lineTo(cx + s * 0.08f, cy + s * 0.42f)
                canvas.drawPath(path, iconFillPaint)
            }
            ControlIconKind.CAMERA -> {
                rect.set(cx - s * 0.82f, cy - s * 0.52f, cx + s * 0.82f, cy + s * 0.60f)
                canvas.drawRect(rect, iconStrokePaint)
                canvas.drawCircle(cx, cy + s * 0.04f, s * 0.26f, iconFillPaint)
            }
            ControlIconKind.DEBUG_F3, ControlIconKind.RIGHT_CLICK, ControlIconKind.GAMEPAD_MODE -> {
                textPaint.textSize = (s * 1.10f).coerceAtLeast(16f)
                val fm = textPaint.fontMetrics
                val txt = labelText ?: when (icon) {
                    ControlIconKind.DEBUG_F3 -> "F3"
                    ControlIconKind.GAMEPAD_MODE -> "触控"
                    else -> "右键"
                }
                canvas.drawText(txt, cx, cy - (fm.ascent + fm.descent) * 0.5f, textPaint)
            }
            ControlIconKind.MOUSE -> {
                path.moveTo(cx - s * 0.45f, cy - s * 0.78f)
                path.lineTo(cx - s * 0.45f, cy + s * 0.70f)
                path.lineTo(cx - s * 0.05f, cy + s * 0.35f)
                path.lineTo(cx + s * 0.28f, cy + s * 0.85f)
                path.lineTo(cx + s * 0.52f, cy + s * 0.72f)
                path.lineTo(cx + s * 0.20f, cy + s * 0.24f)
                path.lineTo(cx + s * 0.66f, cy + s * 0.22f)
                path.close()
                canvas.drawPath(path, iconFillPaint)
            }
            ControlIconKind.KEYBOARD -> {
                rect.set(cx - s * 0.88f, cy - s * 0.54f, cx + s * 0.88f, cy + s * 0.54f)
                canvas.drawRect(rect, iconStrokePaint)
                canvas.drawLine(cx - s * 0.45f, cy + s * 0.22f, cx + s * 0.45f, cy + s * 0.22f, iconStrokePaint)
                for (i in -1..1) {
                    canvas.drawRect(
                        cx + i * s * 0.42f - s * 0.11f,
                        cy - s * 0.24f,
                        cx + i * s * 0.42f + s * 0.11f,
                        cy - s * 0.02f,
                        iconFillPaint,
                    )
                }
            }
            ControlIconKind.SETTINGS -> {
                canvas.drawCircle(cx, cy, s * 0.36f, iconStrokePaint)
                for (i in 0 until 6) {
                    val a = Math.toRadians(i * 60.0)
                    val x1 = cx + (cos(a) * s * 0.54f).toFloat()
                    val y1 = cy + (sin(a) * s * 0.54f).toFloat()
                    val x2 = cx + (cos(a) * s * 0.88f).toFloat()
                    val y2 = cy + (sin(a) * s * 0.88f).toFloat()
                    canvas.drawLine(x1, y1, x2, y2, iconStrokePaint)
                }
            }
            ControlIconKind.DPAD_UP -> drawTriangle(canvas, cx, cy, s * 0.68f, 0f)
            ControlIconKind.DPAD_RIGHT -> drawTriangle(canvas, cx, cy, s * 0.68f, 90f)
            ControlIconKind.DPAD_DOWN -> drawTriangle(canvas, cx, cy, s * 0.68f, 180f)
            ControlIconKind.DPAD_LEFT -> drawTriangle(canvas, cx, cy, s * 0.68f, 270f)
        }
    }

    private fun drawTriangle(canvas: Canvas, cx: Float, cy: Float, r: Float, deg: Float) {
        canvas.save()
        canvas.rotate(deg, cx, cy)
        path.reset()
        path.moveTo(cx, cy - r * 0.85f)
        path.lineTo(cx + r * 0.82f, cy + r * 0.55f)
        path.lineTo(cx - r * 0.82f, cy + r * 0.55f)
        path.close()
        canvas.drawPath(path, iconFillPaint)
        canvas.restore()
    }
}
