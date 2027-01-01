/*
 * OreLauncher Android MCBE-Style Pixel-Art Touch HUD Sprite Generator
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Clean-room procedural pixel-grid sprite renderer producing crisp nearest-neighbor
 * (unfiltered) beveled stone-grey HUD frames and 16x16 pixel icons styled for modern
 * mobile Minecraft ergonomics without bundling any third-party or Mojang copyrighted bitmaps.
 */
package org.orelauncher.android.controls

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.util.LruCache

/**
 * Generates and caches crisp pixel-art `Bitmap` sprites (drawn with `isFilterBitmap = false`
 * nearest-neighbor scaling) so touch buttons, joystick pads, and D-pad tiles match authentic
 * pixel-beveled MCBE touch HUD aesthetics at any screen DPI with zero per-frame allocations.
 */
internal object McpePixelSprites {

    enum class ButtonVisualState {
        NORMAL,
        PRESSED,
        ACTIVE,
    }

    private val spriteCache = LruCache<String, Bitmap>(96)

    val pixelPaint: Paint = Paint().apply {
        isAntiAlias = false
        isFilterBitmap = false
        isDither = false
    }

    /**
     * Draws a crisp pixel-beveled MCBE square/rectangular button frame (with 1-pixel stepped
     * notched corners, dark outer rim, top-left highlight bevel, and bottom-right shadow bevel)
     * plus an optional centered 16x16 pixel-art glyph.
     */
    fun getButtonSprite(
        icon: ControlIconKind,
        state: ButtonVisualState,
        gridSize: Int = 24,
    ): Bitmap {
        val key = "btn_${icon.name}_${state.name}_$gridSize"
        spriteCache.get(key)?.let { return it }

        val bmp = Bitmap.createBitmap(gridSize, gridSize, Bitmap.Config.ARGB_8888)
        drawPixelBevelFrame(bmp, state = state, thickBevel = gridSize >= 24)

        val glyph = glyphMatrixFor(icon)
        if (glyph != null) {
            val fg = when (state) {
                ButtonVisualState.ACTIVE -> Color.argb(250, 250, 255, 248)
                ButtonVisualState.PRESSED -> Color.argb(235, 20, 22, 26)
                ButtonVisualState.NORMAL -> Color.argb(235, 24, 26, 30)
            }
            val shadow = when (state) {
                ButtonVisualState.ACTIVE -> Color.argb(120, 24, 62, 18)
                else -> Color.argb(80, 255, 255, 255)
            }
            val rows = glyph.size
            val cols = glyph[0].length
            val ox = (gridSize - cols) / 2
            val oy = (gridSize - rows) / 2 + if (state == ButtonVisualState.PRESSED) 1 else 0
            // Subtle 1px embossed pixel shadow
            for (r in 0 until rows) {
                val line = glyph[r]
                for (c in 0 until cols) {
                    if (line[c] == '#') {
                        val sx = ox + c
                        val sy = oy + r + 1
                        if (sx in 2 until gridSize - 2 && sy in 2 until gridSize - 2) {
                            bmp.setPixel(sx, sy, shadow)
                        }
                    }
                }
            }
            for (r in 0 until rows) {
                val line = glyph[r]
                for (c in 0 until cols) {
                    if (line[c] == '#') {
                        val px = ox + c
                        val py = oy + r
                        if (px in 1 until gridSize - 1 && py in 1 until gridSize - 1) {
                            bmp.setPixel(px, py, fg)
                        }
                    }
                }
            }
        }

        spriteCache.put(key, bmp)
        return bmp
    }

    /**
     * Generates a crisp pixel-beveled empty square frame (used for the MCBE joystick base,
     * joystick thumb square, and D-pad tiles).
     */
    fun getFrameSprite(
        state: ButtonVisualState,
        gridSize: Int,
        translucentOuterPad: Boolean = false,
        sprintHighlight: Boolean = false,
    ): Bitmap {
        val key = "frm_${state.name}_${gridSize}_${translucentOuterPad}_$sprintHighlight"
        spriteCache.get(key)?.let { return it }

        val bmp = Bitmap.createBitmap(gridSize, gridSize, Bitmap.Config.ARGB_8888)
        if (translucentOuterPad) {
            drawJoystickPadFrame(bmp, sprintHighlight)
        } else {
            drawPixelBevelFrame(bmp, state = state, thickBevel = gridSize >= 20)
        }
        spriteCache.put(key, bmp)
        return bmp
    }

    fun drawBitmapNearest(canvas: Canvas, bitmap: Bitmap, dst: Rect, alphaInt: Int = 255) {
        pixelPaint.alpha = alphaInt.coerceIn(0, 255)
        canvas.drawBitmap(bitmap, null, dst, pixelPaint)
        pixelPaint.alpha = 255
    }

    private fun drawPixelBevelFrame(bmp: Bitmap, state: ButtonVisualState, thickBevel: Boolean) {
        val w = bmp.width
        val h = bmp.height
        val rim = when (state) {
            ButtonVisualState.ACTIVE -> Color.argb(235, 32, 74, 24)
            else -> Color.argb(225, 32, 34, 40)
        }
        val fill = when (state) {
            ButtonVisualState.ACTIVE -> Color.argb(215, 76, 168, 52)
            ButtonVisualState.PRESSED -> Color.argb(215, 134, 138, 146)
            ButtonVisualState.NORMAL -> Color.argb(175, 174, 178, 186)
        }
        val hiBevel = when (state) {
            ButtonVisualState.ACTIVE -> Color.argb(205, 142, 224, 118)
            ButtonVisualState.PRESSED -> Color.argb(175, 92, 96, 104)
            ButtonVisualState.NORMAL -> Color.argb(195, 224, 228, 236)
        }
        val loBevel = when (state) {
            ButtonVisualState.ACTIVE -> Color.argb(210, 48, 112, 34)
            ButtonVisualState.PRESSED -> Color.argb(175, 186, 190, 198)
            ButtonVisualState.NORMAL -> Color.argb(195, 104, 108, 116)
        }

        for (y in 0 until h) {
            for (x in 0 until w) {
                // Stepped 1px notched pixel corner (authentic MCBE silhouette)
                val isCorner = (x == 0 || x == w - 1) && (y == 0 || y == h - 1)
                if (isCorner) continue

                val isOuterRim = x == 0 || x == w - 1 || y == 0 || y == h - 1 ||
                    ((x == 1 || x == w - 2) && (y == 1 || y == h - 2))
                if (isOuterRim) {
                    bmp.setPixel(x, y, rim)
                    continue
                }

                val bevelDepth = if (thickBevel) 2 else 1
                val isTopOrLeft = y <= bevelDepth || x <= bevelDepth
                val isBottomOrRight = y >= h - 1 - bevelDepth || x >= w - 1 - bevelDepth
                val color = when {
                    isBottomOrRight && (y >= h - 1 - bevelDepth && x > bevelDepth || x >= w - 1 - bevelDepth && y > bevelDepth) -> loBevel
                    isTopOrLeft -> hiBevel
                    else -> fill
                }
                bmp.setPixel(x, y, color)
            }
        }
    }

    private fun drawJoystickPadFrame(bmp: Bitmap, sprintHighlight: Boolean) {
        val w = bmp.width
        val h = bmp.height
        val rim = if (sprintHighlight) Color.argb(240, 118, 236, 92) else Color.argb(195, 224, 228, 236)
        val innerBorder = if (sprintHighlight) Color.argb(180, 76, 176, 54) else Color.argb(150, 42, 44, 52)
        val fill = Color.argb(96, 162, 166, 176)
        val innerWell = Color.argb(72, 118, 122, 132)

        for (y in 0 until h) {
            for (x in 0 until w) {
                val isOuterCorner = (x == 0 || x == w - 1) && (y == 0 || y == h - 1)
                if (isOuterCorner) continue

                val isOuterRim = x == 0 || x == w - 1 || y == 0 || y == h - 1 ||
                    ((x == 1 || x == w - 2) && (y == 1 || y == h - 2))
                if (isOuterRim) {
                    bmp.setPixel(x, y, rim)
                    continue
                }

                val isInnerRim = x == 1 || x == w - 2 || y == 1 || y == h - 2
                if (isInnerRim) {
                    bmp.setPixel(x, y, innerBorder)
                    continue
                }

                val inWell = x in 5 until (w - 5) && y in 5 until (h - 5)
                val onWellEdge = inWell && (x == 5 || x == w - 6 || y == 5 || y == h - 6)
                bmp.setPixel(
                    x,
                    y,
                    when {
                        onWellEdge -> Color.argb(120, 210, 214, 222)
                        inWell -> innerWell
                        else -> fill
                    },
                )
            }
        }
    }

    /**
     * Original clean-room 14x14 / 16x16 pixel-art glyphs matching MCBE touch control iconography.
     */
    private fun glyphMatrixFor(icon: ControlIconKind): Array<String>? = when (icon) {
        ControlIconKind.ATTACK -> arrayOf(
            "............###.",
            "...........####.",
            "..........####..",
            ".........####...",
            "........####....",
            ".......####.....",
            "..##..####......",
            "...######.......",
            "....####........",
            "...######.......",
            "..####..##......",
            ".####...........",
            "####............",
            "###.............",
        )
        ControlIconKind.USE -> arrayOf(
            "......##......",
            "......##......",
            "......##......",
            "......##......",
            "..............",
            "..............",
            "####..##..####",
            "####..##..####",
            "..............",
            "..............",
            "......##......",
            "......##......",
            "......##......",
            "......##......",
        )
        ControlIconKind.JUMP -> arrayOf(
            "......##......",
            ".....####.....",
            "....######....",
            "...########...",
            "..####..####..",
            ".....####.....",
            ".....####.....",
            ".....####.....",
            ".##..####..##.",
            ".##........##.",
            ".##........##.",
            ".############.",
            ".############.",
            "..............",
        )
        ControlIconKind.SNEAK -> arrayOf(
            "..............",
            ".##........##.",
            ".##..####..##.",
            ".##..####..##.",
            ".....####.....",
            "..##########..",
            "...########...",
            "....######....",
            ".....####.....",
            "......##......",
            "..............",
            "..##########..",
            "..##########..",
            "..............",
        )
        ControlIconKind.SPRINT -> arrayOf(
            "..............",
            "..............",
            "..##....##....",
            "...##....##...",
            "....##....##..",
            ".....##....##.",
            "......##....##",
            "......##....##",
            ".....##....##.",
            "....##....##..",
            "...##....##...",
            "..##....##....",
            "..............",
            "..............",
        )
        ControlIconKind.INVENTORY -> arrayOf(
            "..............",
            "..............",
            "..............",
            "..............",
            "..............",
            ".###..###..###",
            ".###..###..###",
            ".###..###..###",
            "..............",
            "..............",
            "..............",
            "..............",
            "..............",
            "..............",
        )
        ControlIconKind.PAUSE -> arrayOf(
            "..............",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..###....###..",
            "..............",
        )
        ControlIconKind.CHAT -> arrayOf(
            "..............",
            ".############.",
            ".############.",
            ".##........##.",
            ".##.##.##..##.",
            ".##........##.",
            ".##........##.",
            ".############.",
            ".############.",
            "...###........",
            "..###.........",
            "..##..........",
            "..............",
            "..............",
        )
        ControlIconKind.CAMERA -> arrayOf(
            "....######....",
            "...########...",
            "...##....##...",
            "...##.##.##...",
            "...########...",
            "....######....",
            "..##########..",
            ".##.######.##.",
            ".##.######.##.",
            ".##.######.##.",
            "....##..##....",
            "....##..##....",
            "....##..##....",
            "..............",
        )
        ControlIconKind.SETTINGS -> arrayOf(
            ".....####.....",
            "..##.####.##..",
            ".###########..",
            "..####..####..",
            ".###......###.",
            "####......####",
            "####..##..####",
            "####..##..####",
            "####......####",
            ".###......###.",
            "..####..####..",
            ".###########..",
            "..##.####.##..",
            ".....####.....",
        )
        ControlIconKind.KEYBOARD -> arrayOf(
            "..............",
            "..............",
            ".############.",
            ".##........##.",
            ".##.##.##..##.",
            ".##........##.",
            ".##.#.##.#.##.",
            ".##........##.",
            ".##.######.##.",
            ".##........##.",
            ".############.",
            "..............",
            "..............",
            "..............",
        )
        ControlIconKind.MOUSE -> arrayOf(
            "..##..........",
            "..###.........",
            "..####........",
            "..#####.......",
            "..######......",
            "..#######.....",
            "..########....",
            "..#########...",
            "..#####.......",
            "..##.###......",
            "......###.....",
            ".......###....",
            "........##....",
            "..............",
        )
        ControlIconKind.DPAD_UP -> arrayOf(
            "......##......",
            ".....####.....",
            "....######....",
            "...########...",
            "..##########..",
            ".############.",
            "..............",
            "..............",
        )
        ControlIconKind.DPAD_DOWN -> arrayOf(
            "..............",
            "..............",
            ".############.",
            "..##########..",
            "...########...",
            "....######....",
            ".....####.....",
            "......##......",
        )
        ControlIconKind.DPAD_LEFT -> arrayOf(
            "......##......",
            ".....###......",
            "....####......",
            "...#####......",
            "..######......",
            "...#####......",
            "....####......",
            ".....###......",
            "......##......",
        )
        ControlIconKind.DPAD_RIGHT -> arrayOf(
            "......##......",
            "......###.....",
            "......####....",
            "......#####...",
            "......######..",
            "......#####...",
            "......####....",
            "......###.....",
            "......##......",
        )
        else -> null
    }
}
