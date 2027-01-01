/*
 * OreLauncher In-Game Visual Touch Layout Drag-and-Drop Editor (Step 2)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.annotation.SuppressLint
import android.app.AlertDialog
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.graphics.RectF
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.SeekBar
import android.widget.TextView
import java.util.ArrayDeque
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Live visual drag-and-drop touch control layout editor hosted directly over the running game.
 *
 * Capabilities:
 * - Drag any built-in MCPE widget (joystick, D-Pad, attack, use, jump, sneak, inventory, hotbar)
 *   or custom button freely across the safe viewport with optional 4% snap-to-grid alignment.
 * - Tap a widget to inspect & scale (`0.6x–1.6x`); for custom buttons, toggle hold/toggle mode,
 *   rebind from the Minecraft quick-key catalog, or delete.
 * - Add new custom buttons (`Q`, `F`, `Tab`, `Middle Click`, `F1`, `F2`, `Sprint`, etc.) in 1 tap.
 * - 20-step Undo history stack, Reset Positions, Cancel, and Save.
 */
@SuppressLint("ViewConstructor")
class ControlLayoutEditorOverlay(
    context: Context,
    initialLayout: ControlLayout,
    private val safeInsets: Rect,
    private val onSave: (ControlLayout) -> Unit,
    private val onCancel: () -> Unit,
) : FrameLayout(context) {

    private data class EditableBox(
        val id: String,
        val label: String,
        val isCustom: Boolean,
        val isCircular: Boolean,
        val rect: RectF,
    )

    private var workingLayout: ControlLayout = initialLayout
    private val undoStack = ArrayDeque<ControlLayout>(24)
    private var selectedId: String? = null
    private var snapToGrid: Boolean = true

    private val activeBoxes = mutableListOf<EditableBox>()
    private var draggingId: String? = null
    private var dragOffsetX = 0f
    private var dragOffsetY = 0f
    private var dragMoved = false
    private var snapshotBeforeDrag: ControlLayout? = null

    private lateinit var toolbar: LinearLayout
    private lateinit var snapBtn: Button
    private lateinit var undoBtn: Button
    private lateinit var inspectorBar: LinearLayout
    private lateinit var inspectorTitle: TextView
    private lateinit var sizeSeek: SeekBar
    private lateinit var sizeLabel: TextView
    private lateinit var toggleModeBtn: Button
    private lateinit var rebindBtn: Button
    private lateinit var deleteBtn: Button
    private var updatingInspector = false

    private val gridPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.argb(46, 200, 215, 235)
        strokeWidth = 1.5f
    }
    private val boxFillPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.FILL
    }
    private val boxBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = 3f
    }
    private val boxTextPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Color.WHITE
        textAlign = Paint.Align.CENTER
        isFakeBoldText = true
    }

    init {
        setWillNotDraw(false)
        setBackgroundColor(Color.argb(115, 10, 12, 16))
        isClickable = true
        buildBars()
        refreshInspector()
    }

    private fun pushUndo(prev: ControlLayout) {
        if (undoStack.size >= 20) undoStack.removeFirst()
        undoStack.addLast(prev)
        undoBtn.isEnabled = undoStack.isNotEmpty()
        undoBtn.alpha = if (undoStack.isNotEmpty()) 1.0f else 0.45f
    }

    private fun undoLast() {
        if (undoStack.isEmpty()) return
        workingLayout = undoStack.removeLast()
        undoBtn.isEnabled = undoStack.isNotEmpty()
        undoBtn.alpha = if (undoStack.isNotEmpty()) 1.0f else 0.45f
        rebuildEditableBoxes()
        refreshInspector()
        invalidate()
    }

    private fun buildBars() {
        toolbar = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(10), dp(6), dp(10), dp(6))
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(6).toFloat()
                setColor(Color.argb(230, 26, 27, 31))
                setStroke(dp(1), Color.rgb(92, 96, 104))
            }
        }
        toolbar.addView(
            makeToolBtn("+ 添加按键", accent = false) { showAddKeyDialog() },
            marginParams(end = 6),
        )
        snapBtn = makeToolBtn("吸附:开", accent = true) {
            snapToGrid = !snapToGrid
            snapBtn.text = if (snapToGrid) "吸附:开" else "吸附:关"
            styleButton(snapBtn, accent = snapToGrid, danger = false)
            invalidate()
        }
        toolbar.addView(snapBtn, marginParams(end = 6))

        undoBtn = makeToolBtn("撤销", accent = false) { undoLast() }.apply {
            isEnabled = false
            alpha = 0.45f
        }
        toolbar.addView(undoBtn, marginParams(end = 6))

        toolbar.addView(
            makeToolBtn("重置位置", accent = false) {
                pushUndo(workingLayout)
                workingLayout = workingLayout.copy(widgetPlacements = emptyMap())
                rebuildEditableBoxes()
                refreshInspector()
                invalidate()
            },
            marginParams(end = 6),
        )
        toolbar.addView(
            makeToolBtn("取消", accent = false) { onCancel() },
            marginParams(end = 6),
        )
        toolbar.addView(
            makeToolBtn("保存", accent = true) { onSave(workingLayout) },
            marginParams(end = 0),
        )
        addView(toolbar, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.CENTER_HORIZONTAL))

        // Bottom inspector bar (shown when a widget is selected)
        inspectorBar = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12), dp(6), dp(12), dp(6))
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(6).toFloat()
                setColor(Color.argb(235, 26, 27, 31))
                setStroke(dp(1), Color.rgb(122, 224, 94))
            }
            visibility = View.GONE
        }
        inspectorTitle = TextView(context).apply {
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            paint.isFakeBoldText = true
        }
        inspectorBar.addView(inspectorTitle, marginParams(end = 10))

        sizeLabel = TextView(context).apply {
            setTextColor(Color.rgb(156, 232, 134))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
        }
        sizeSeek = SeekBar(context).apply {
            max = 100 // maps 0.60 .. 1.60
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                private var preSeekLayout: ControlLayout? = null
                override fun onStartTrackingTouch(sb: SeekBar?) {
                    preSeekLayout = workingLayout
                }

                override fun onProgressChanged(sb: SeekBar?, progress: Int, fromUser: Boolean) {
                    if (!fromUser || updatingInspector) return
                    val id = selectedId ?: return
                    val scale = (0.60f + progress / 100f).coerceIn(0.60f, 1.60f)
                    sizeLabel.text = "${(scale * 100f).roundToInt()}%"
                    applyScaleForWidget(id, scale)
                }

                override fun onStopTrackingTouch(sb: SeekBar?) {
                    preSeekLayout?.let { prev ->
                        if (prev != workingLayout) pushUndo(prev)
                    }
                    preSeekLayout = null
                }
            })
        }
        inspectorBar.addView(sizeSeek, LinearLayout.LayoutParams(dp(130), LinearLayout.LayoutParams.WRAP_CONTENT))
        inspectorBar.addView(sizeLabel, marginParams(end = 10))

        toggleModeBtn = makeToolBtn("长按", accent = false) {
            val id = selectedId ?: return@makeToolBtn
            val idx = workingLayout.buttons.indexOfFirst { it.id == id }
            if (idx < 0) return@makeToolBtn
            pushUndo(workingLayout)
            val updated = workingLayout.buttons.toMutableList()
            val cur = updated[idx]
            updated[idx] = cur.copy(toggleable = !cur.toggleable)
            workingLayout = workingLayout.copy(buttons = updated)
            refreshInspector()
        }
        inspectorBar.addView(toggleModeBtn, marginParams(end = 6))

        rebindBtn = makeToolBtn("改键", accent = false) {
            val id = selectedId ?: return@makeToolBtn
            showRebindDialog(id)
        }
        inspectorBar.addView(rebindBtn, marginParams(end = 6))

        deleteBtn = makeToolBtn("删除", accent = false, danger = true) {
            val id = selectedId ?: return@makeToolBtn
            pushUndo(workingLayout)
            workingLayout = workingLayout.copy(
                buttons = workingLayout.buttons.filterNot { it.id == id },
            )
            selectedId = null
            rebuildEditableBoxes()
            refreshInspector()
            invalidate()
        }
        inspectorBar.addView(deleteBtn, marginParams(end = 0))

        addView(
            inspectorBar,
            LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL),
        )
    }

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        super.onLayout(changed, left, top, right, bottom)
        val w = (right - left).coerceAtLeast(1)
        val h = (bottom - top).coerceAtLeast(1)
        val topMargin = safeInsets.top + dp(6)
        val tbW = toolbar.measuredWidth.coerceAtMost(w - dp(16))
        val tbH = toolbar.measuredHeight
        toolbar.layout((w - tbW) / 2, topMargin, (w + tbW) / 2, topMargin + tbH)

        val ibW = inspectorBar.measuredWidth.coerceAtMost(w - dp(16))
        val ibH = inspectorBar.measuredHeight
        val botY = h - safeInsets.bottom - dp(8)
        inspectorBar.layout((w - ibW) / 2, botY - ibH, (w + ibW) / 2, botY)

        rebuildEditableBoxes()
    }

    private fun safeRect(): Rect {
        val uLeft = safeInsets.left + dp(10)
        val uTop = safeInsets.top + dp(8)
        val uRight = (width - safeInsets.right - dp(10)).coerceAtLeast(uLeft + 1)
        val uBottom = (height - safeInsets.bottom - dp(10)).coerceAtLeast(uTop + 1)
        return Rect(uLeft, uTop, uRight, uBottom)
    }

    private fun rebuildEditableBoxes() {
        activeBoxes.clear()
        if (width <= 0 || height <= 0) return
        val safe = safeRect()
        val uLeft = safe.left
        val uTop = safe.top
        val uRight = safe.right
        val uBottom = safe.bottom
        val usableW = (uRight - uLeft).coerceAtLeast(1)
        val usableH = (uBottom - uTop).coerceAtLeast(1)
        val s = workingLayout.controlScale.coerceIn(0.70f, 1.40f)
        val topBarClearance = dp(44)

        fun addBuiltin(
            id: String,
            label: String,
            baseW: Int,
            baseH: Int,
            defLeft: Int,
            defTop: Int,
            circular: Boolean,
        ) {
            val placement = workingLayout.widgetPlacements[id]
            val localScale = placement?.scale?.coerceIn(0.60f, 1.60f) ?: 1.0f
            val bw = (baseW * localScale).roundToInt().coerceAtLeast(dp(34))
            val bh = (baseH * localScale).roundToInt().coerceAtLeast(dp(32))
            val l = if (placement != null) {
                uLeft + (usableW * placement.xFraction).roundToInt()
            } else {
                defLeft
            }.coerceIn(uLeft, (uRight - bw).coerceAtLeast(uLeft))
            val t = if (placement != null) {
                uTop + (usableH * placement.yFraction).roundToInt()
            } else {
                defTop
            }.coerceIn(uTop, (uBottom - bh).coerceAtLeast(uTop))
            activeBoxes.add(
                EditableBox(
                    id = id,
                    label = label,
                    isCustom = false,
                    isCircular = circular,
                    rect = RectF(l.toFloat(), t.toFloat(), (l + bw).toFloat(), (t + bh).toFloat()),
                ),
            )
        }

        val isDpad = workingLayout.preset == TouchControlPreset.CLASSIC_DPAD
        val isTap = workingLayout.preset == TouchControlPreset.JOYSTICK_TAP

        if (isDpad) {
            val dpadSize = dp((150 * s).toInt())
            addBuiltin(
                BuiltinWidgetIds.DPAD,
                "十字键",
                dpadSize,
                dpadSize,
                uLeft + dp(18),
                (uBottom - dp(12) - dpadSize).coerceAtLeast(uTop + topBarClearance),
                circular = false,
            )
        } else {
            val joySize = dp((138 * s).toInt())
            addBuiltin(
                BuiltinWidgetIds.JOYSTICK,
                "摇杆",
                joySize,
                joySize,
                uLeft + dp(18),
                (uBottom - dp(16) - joySize).coerceAtLeast(uTop + topBarClearance),
                circular = false,
            )
        }

        val primarySize = dp((58 * s).toInt())
        val secondarySize = dp((46 * s).toInt())
        val invSize = dp((40 * s).toInt())
        val gap = dp((12 * s).toInt())

        val jumpRight = uRight - dp(18)
        val jumpBottom = uBottom - dp(18)
        addBuiltin(BuiltinWidgetIds.JUMP, "跳跃", primarySize, primarySize, jumpRight - primarySize, jumpBottom - primarySize, circular = false)

        val useRight = jumpRight
        val useBottom = jumpBottom - primarySize - gap - dp(10)
        val atkRight = useRight - primarySize - gap - dp(16)
        val atkBottom = useBottom + dp(26)

        if (!isTap) {
            addBuiltin(BuiltinWidgetIds.USE, "使用", primarySize, primarySize, useRight - primarySize, useBottom - primarySize, circular = false)
            addBuiltin(BuiltinWidgetIds.ATTACK, "攻击", primarySize, primarySize, atkRight - primarySize, atkBottom - primarySize, circular = false)
        }

        if (!isDpad) {
            val sneakRight = jumpRight - primarySize - gap - dp(14)
            val sneakBottom = jumpBottom + dp(2)
            addBuiltin(BuiltinWidgetIds.SNEAK, "潜行", secondarySize, secondarySize, sneakRight - secondarySize, sneakBottom - secondarySize, circular = false)
        }

        val sprintRight = atkRight - primarySize - gap
        val sprintBottom = atkBottom + dp(24)
        addBuiltin(BuiltinWidgetIds.SPRINT, "疾跑", secondarySize, secondarySize, sprintRight - secondarySize, sprintBottom - secondarySize, circular = false)

        val invRight = sprintRight - dp(2)
        val invBottom = uBottom - dp(4)
        addBuiltin(BuiltinWidgetIds.INVENTORY, "背包", invSize, invSize, invRight - invSize, invBottom - invSize, circular = false)

        if (workingLayout.showHotbarTouchStrip) {
            val hotbarW = min((usableW * 0.44f).toInt(), dp(360))
            val hotbarH = dp(42)
            val hotbarLeft = ((uLeft + uRight) - hotbarW) / 2
            val hotbarTop = uBottom - dp(2) - hotbarH
            addBuiltin(BuiltinWidgetIds.HOTBAR, "1–9 快捷栏", hotbarW, hotbarH, hotbarLeft, hotbarTop, circular = false)
        }

        for (btn in workingLayout.buttons) {
            val bw = dp((btn.widthDp * s).toInt()).coerceAtLeast(dp(34))
            val bh = dp((btn.heightDp * s).toInt()).coerceAtLeast(dp(32))
            val l = (uLeft + (usableW * btn.xFraction).roundToInt()).coerceIn(uLeft, (uRight - bw).coerceAtLeast(uLeft))
            val t = (uTop + (usableH * btn.yFraction).roundToInt()).coerceIn(uTop, (uBottom - bh).coerceAtLeast(uTop))
            activeBoxes.add(
                EditableBox(
                    id = btn.id,
                    label = btn.label,
                    isCustom = true,
                    isCircular = false,
                    rect = RectF(l.toFloat(), t.toFloat(), (l + bw).toFloat(), (t + bh).toFloat()),
                ),
            )
        }
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val safe = safeRect()

        // Draw subtle blueprint alignment grid
        if (snapToGrid) {
            val cols = 12
            val rows = 6
            val stepX = safe.width() / cols.toFloat()
            val stepY = safe.height() / rows.toFloat()
            for (c in 1 until cols) {
                val x = safe.left + c * stepX
                canvas.drawLine(x, safe.top.toFloat(), x, safe.bottom.toFloat(), gridPaint)
            }
            for (r in 1 until rows) {
                val y = safe.top + r * stepY
                canvas.drawLine(safe.left.toFloat(), y, safe.right.toFloat(), y, gridPaint)
            }
        }

        for (box in activeBoxes) {
            val selected = box.id == selectedId
            boxFillPaint.color = when {
                selected -> Color.argb(190, 56, 134, 38)
                box.isCustom -> Color.argb(170, 42, 74, 118)
                else -> Color.argb(165, 32, 35, 42)
            }
            boxBorderPaint.color = if (selected) Color.rgb(142, 245, 112) else Color.argb(215, 220, 226, 234)
            boxBorderPaint.strokeWidth = if (selected) 5f else 2.5f

            if (box.isCircular) {
                val r = min(box.rect.width(), box.rect.height()) * 0.5f
                canvas.drawCircle(box.rect.centerX(), box.rect.centerY(), r, boxFillPaint)
                canvas.drawCircle(box.rect.centerX(), box.rect.centerY(), r, boxBorderPaint)
            } else {
                canvas.drawRoundRect(box.rect, dp(8).toFloat(), dp(8).toFloat(), boxFillPaint)
                canvas.drawRoundRect(box.rect, dp(8).toFloat(), dp(8).toFloat(), boxBorderPaint)
            }

            boxTextPaint.textSize = dp(12).toFloat()
            val fm = boxTextPaint.fontMetrics
            canvas.drawText(
                box.label,
                box.rect.centerX(),
                box.rect.centerY() - (fm.ascent + fm.descent) * 0.5f,
                boxTextPaint,
            )
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(event: MotionEvent): Boolean {
        val x = event.x
        val y = event.y
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val hit = activeBoxes.lastOrNull { it.rect.contains(x, y) }
                if (hit != null) {
                    selectedId = hit.id
                    draggingId = hit.id
                    dragOffsetX = x - hit.rect.left
                    dragOffsetY = y - hit.rect.top
                    dragMoved = false
                    snapshotBeforeDrag = workingLayout
                    refreshInspector()
                    invalidate()
                } else {
                    selectedId = null
                    draggingId = null
                    refreshInspector()
                    invalidate()
                }
                return true
            }
            MotionEvent.ACTION_MOVE -> {
                val id = draggingId ?: return true
                val box = activeBoxes.firstOrNull { it.id == id } ?: return true
                val safe = safeRect()
                val usableW = safe.width().coerceAtLeast(1).toFloat()
                val usableH = safe.height().coerceAtLeast(1).toFloat()

                val rawLeft = (x - dragOffsetX).coerceIn(safe.left.toFloat(), (safe.right - box.rect.width()).coerceAtLeast(safe.left.toFloat()))
                val rawTop = (y - dragOffsetY).coerceIn(safe.top.toFloat(), (safe.bottom - box.rect.height()).coerceAtLeast(safe.top.toFloat()))

                var xFrac = ((rawLeft - safe.left) / usableW).coerceIn(0f, 0.96f)
                var yFrac = ((rawTop - safe.top) / usableH).coerceIn(0f, 0.96f)
                if (snapToGrid) {
                    xFrac = ((xFrac / 0.02f).roundToInt() * 0.02f).coerceIn(0f, 0.96f)
                    yFrac = ((yFrac / 0.02f).roundToInt() * 0.02f).coerceIn(0f, 0.96f)
                }

                dragMoved = true
                applyPositionForWidget(id, xFrac, yFrac)
                rebuildEditableBoxes()
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                if (dragMoved) {
                    snapshotBeforeDrag?.let { prev ->
                        if (prev != workingLayout) pushUndo(prev)
                    }
                }
                draggingId = null
                snapshotBeforeDrag = null
                return true
            }
        }
        return true
    }

    private fun applyPositionForWidget(id: String, xFrac: Float, yFrac: Float) {
        val customIdx = workingLayout.buttons.indexOfFirst { it.id == id }
        if (customIdx >= 0) {
            val updated = workingLayout.buttons.toMutableList()
            updated[customIdx] = updated[customIdx].copy(xFraction = xFrac, yFraction = yFrac)
            workingLayout = workingLayout.copy(buttons = updated)
        } else {
            val map = workingLayout.widgetPlacements.toMutableMap()
            val prevScale = map[id]?.scale ?: 1.0f
            map[id] = WidgetPlacement(xFraction = xFrac, yFraction = yFrac, scale = prevScale)
            workingLayout = workingLayout.copy(widgetPlacements = map)
        }
    }

    private fun applyScaleForWidget(id: String, scale: Float) {
        val customIdx = workingLayout.buttons.indexOfFirst { it.id == id }
        if (customIdx >= 0) {
            val updated = workingLayout.buttons.toMutableList()
            val baseW = (54 * scale).roundToInt().coerceIn(36, 140)
            val baseH = (44 * scale).roundToInt().coerceIn(32, 120)
            updated[customIdx] = updated[customIdx].copy(widthDp = baseW, heightDp = baseH)
            workingLayout = workingLayout.copy(buttons = updated)
        } else {
            val box = activeBoxes.firstOrNull { it.id == id }
            val safe = safeRect()
            val existing = workingLayout.widgetPlacements[id]
            val curX = existing?.xFraction ?: if (box != null) {
                ((box.rect.left - safe.left) / safe.width().coerceAtLeast(1).toFloat()).coerceIn(0f, 0.96f)
            } else {
                0.5f
            }
            val curY = existing?.yFraction ?: if (box != null) {
                ((box.rect.top - safe.top) / safe.height().coerceAtLeast(1).toFloat()).coerceIn(0f, 0.96f)
            } else {
                0.5f
            }
            val map = workingLayout.widgetPlacements.toMutableMap()
            map[id] = WidgetPlacement(xFraction = curX, yFraction = curY, scale = scale)
            workingLayout = workingLayout.copy(widgetPlacements = map)
        }
        rebuildEditableBoxes()
        invalidate()
    }

    private fun refreshInspector() {
        val id = selectedId
        val box = activeBoxes.firstOrNull { it.id == id }
        if (id == null || box == null) {
            inspectorBar.visibility = View.GONE
            return
        }
        updatingInspector = true
        inspectorBar.visibility = View.VISIBLE
        inspectorTitle.text = "已选: ${box.label}"

        val customBtn = workingLayout.buttons.firstOrNull { it.id == id }
        val scale = if (customBtn != null) {
            (customBtn.widthDp / 54f).coerceIn(0.60f, 1.60f)
        } else {
            workingLayout.widgetPlacements[id]?.scale?.coerceIn(0.60f, 1.60f) ?: 1.0f
        }
        sizeSeek.progress = ((scale - 0.60f) * 100f).roundToInt().coerceIn(0, 100)
        sizeLabel.text = "${(scale * 100f).roundToInt()}%"

        if (customBtn != null) {
            toggleModeBtn.visibility = View.VISIBLE
            rebindBtn.visibility = View.VISIBLE
            deleteBtn.visibility = View.VISIBLE
            toggleModeBtn.text = if (customBtn.toggleable) "模式:切换" else "模式:长按"
            styleButton(toggleModeBtn, accent = customBtn.toggleable, danger = false)
        } else {
            toggleModeBtn.visibility = View.GONE
            rebindBtn.visibility = View.GONE
            deleteBtn.visibility = View.GONE
        }
        updatingInspector = false
        requestLayout()
    }

    private fun showAddKeyDialog() {
        val items = QuickKeyCatalog.templates.map { it.title }.toTypedArray()
        AlertDialog.Builder(context)
            .setTitle("添加常用 Minecraft 按键")
            .setItems(items) { _, which ->
                val tpl = QuickKeyCatalog.templates[which]
                pushUndo(workingLayout)
                val newId = "custom_${System.currentTimeMillis()}_${workingLayout.buttons.size}"
                val newBtn = VirtualControlButton(
                    id = newId,
                    label = tpl.label,
                    xFraction = 0.44f,
                    yFraction = 0.42f,
                    widthDp = 54,
                    heightDp = 44,
                    glfwKey = tpl.glfwKey,
                    mouseButton = tpl.mouseButton,
                    toggleable = tpl.toggleable,
                )
                workingLayout = workingLayout.copy(buttons = workingLayout.buttons + newBtn)
                selectedId = newId
                rebuildEditableBoxes()
                refreshInspector()
                invalidate()
            }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun showRebindDialog(buttonId: String) {
        val items = QuickKeyCatalog.templates.map { it.title }.toTypedArray()
        AlertDialog.Builder(context)
            .setTitle("重新绑定按键功能")
            .setItems(items) { _, which ->
                val tpl = QuickKeyCatalog.templates[which]
                val idx = workingLayout.buttons.indexOfFirst { it.id == buttonId }
                if (idx < 0) return@setItems
                pushUndo(workingLayout)
                val updated = workingLayout.buttons.toMutableList()
                updated[idx] = updated[idx].copy(
                    label = tpl.label,
                    glfwKey = tpl.glfwKey,
                    mouseButton = tpl.mouseButton,
                    toggleable = tpl.toggleable,
                )
                workingLayout = workingLayout.copy(buttons = updated)
                rebuildEditableBoxes()
                refreshInspector()
                invalidate()
            }
            .setNegativeButton("取消", null)
            .show()
    }

    private fun makeToolBtn(label: String, accent: Boolean, danger: Boolean = false, onClick: () -> Unit): Button =
        Button(context).apply {
            text = label
            isAllCaps = false
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
            setPadding(dp(10), 0, dp(10), 0)
            minWidth = 0
            minimumWidth = 0
            minHeight = dp(32)
            minimumHeight = dp(32)
            styleButton(this, accent = accent, danger = danger)
            setOnClickListener { onClick() }
        }

    private fun styleButton(btn: Button, accent: Boolean, danger: Boolean) {
        btn.background = GradientDrawable().apply {
            shape = GradientDrawable.RECTANGLE
            cornerRadius = dp(4).toFloat()
            when {
                danger -> {
                    setColor(Color.rgb(168, 44, 44))
                    setStroke(dp(1), Color.rgb(236, 128, 128))
                }
                accent -> {
                    setColor(Color.rgb(60, 133, 39))
                    setStroke(dp(1), Color.rgb(122, 224, 94))
                }
                else -> {
                    setColor(Color.rgb(54, 58, 66))
                    setStroke(dp(1), Color.rgb(104, 110, 120))
                }
            }
        }
    }

    private fun marginParams(end: Int): LinearLayout.LayoutParams =
        LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(32)).apply {
            marginEnd = dp(end)
        }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
}
