/*
 * OreLauncher Android MCBE-Style Pixel-Art Control Button View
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
import android.view.MotionEvent
import android.view.View
import kotlin.math.min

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
 * Crisp nearest-neighbor MCBE pixel-art touch button rendered from clean-room
 * `McpePixelSprites` bitmaps (`isFilterBitmap = false`, zero anti-aliased vector blur).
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

    private val dstRect = Rect()
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.rgb(24, 26, 30)
        textAlign = Paint.Align.CENTER
        isFakeBoldText = true
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        onTouchAction(this, event)
        return true
    }

    override fun onDraw(canvas: Canvas) {
        val w = width
        val h = height
        if (w <= 1 || h <= 1) return

        val state = when {
            isActivatedState -> McpePixelSprites.ButtonVisualState.ACTIVE
            isPressedState -> McpePixelSprites.ButtonVisualState.PRESSED
            else -> McpePixelSprites.ButtonVisualState.NORMAL
        }
        dstRect.set(0, 0, w, h)

        val isTextOnly = icon == ControlIconKind.DEBUG_F3 ||
            icon == ControlIconKind.RIGHT_CLICK ||
            icon == ControlIconKind.GAMEPAD_MODE

        if (isTextOnly) {
            val frame = McpePixelSprites.getFrameSprite(state = state, gridSize = 24)
            McpePixelSprites.drawBitmapNearest(canvas, frame, dstRect)
            textPaint.color = if (isActivatedState) Color.WHITE else Color.rgb(22, 24, 28)
            textPaint.textSize = (min(w, h) * 0.34f).coerceAtLeast(15f)
            val fm = textPaint.fontMetrics
            val txt = labelText ?: when (icon) {
                ControlIconKind.DEBUG_F3 -> "F3"
                ControlIconKind.GAMEPAD_MODE -> "触控"
                else -> "右键"
            }
            val pressShift = if (isPressedState) min(w, h) * 0.03f else 0f
            canvas.drawText(
                txt,
                w * 0.5f,
                h * 0.5f - (fm.ascent + fm.descent) * 0.5f + pressShift,
                textPaint,
            )
        } else {
            val sprite = McpePixelSprites.getButtonSprite(icon = icon, state = state, gridSize = 24)
            McpePixelSprites.drawBitmapNearest(canvas, sprite, dstRect)
        }
    }
}
