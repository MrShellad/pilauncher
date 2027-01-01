/*
 * OreLauncher In-Game Android Touch Control Hub Overlay
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.controls

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.widget.Button
import android.widget.CheckBox
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.SeekBar
import android.widget.TextView
import kotlin.math.roundToInt

/**
 * Lightweight OreUI-styled in-game settings drawer allowing live switching between MCPE
 * touch presets (`Joystick + Crosshair`, `Joystick + Tap`, `Classic D-Pad`) and tuning
 * sensitivity, scale, opacity, auto-sprint, look-while-interacting, and hotbar touch strip.
 */
@SuppressLint("ViewConstructor")
class ControlHubSheet(
    context: Context,
    initialLayout: ControlLayout,
    initialVirtualMouse: Boolean = false,
    initialPreviewHudInMenu: Boolean = false,
    private val onLayoutChanged: (ControlLayout) -> Unit,
    private val onVirtualMouseChanged: (Boolean) -> Unit = {},
    private val onPreviewHudInMenuChanged: (Boolean) -> Unit = {},
    private val onOpenLayoutEditor: () -> Unit,
    private val onDismiss: () -> Unit,
) : FrameLayout(context) {

    private var currentLayout: ControlLayout = initialLayout
    private val presetCards = mutableMapOf<TouchControlPreset, LinearLayout>()

    init {
        setBackgroundColor(Color.argb(150, 0, 0, 0))
        isClickable = true
        setOnTouchListener { _, ev ->
            if (ev.actionMasked == MotionEvent.ACTION_UP) {
                onDismiss()
            }
            true
        }

        val card = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(18), dp(14), dp(18), dp(14))
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(6).toFloat()
                setColor(Color.argb(242, 30, 31, 34))
                setStroke(dp(2), Color.rgb(92, 96, 104))
            }
            setOnTouchListener { _, _ -> true }
        }

        val header = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        header.addView(
            TextView(context).apply {
                text = "操控中心 · MCPE 触控方案"
                setTextColor(Color.WHITE)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 15f)
                paint.isFakeBoldText = true
            },
            LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f),
        )
        header.addView(
            makeActionButton("拖拽编辑布局", primary = false) {
                onOpenLayoutEditor()
            },
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(34)).apply {
                marginEnd = dp(8)
            },
        )
        header.addView(
            makeActionButton("重置默认", primary = false) {
                val reset = ControlLayoutCodec.defaultLayout()
                currentLayout = reset
                onLayoutChanged(reset)
                onDismiss()
            },
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(34)).apply {
                marginEnd = dp(8)
            },
        )
        header.addView(
            makeActionButton("完成", primary = true) { onDismiss() },
            LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, dp(34)),
        )
        card.addView(header)

        val scroll = ScrollView(context).apply {
            isFillViewport = true
        }
        val body = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(0, dp(10), 0, dp(4))
        }

        // Section 1: MCPE Presets
        body.addView(makeSectionTitle("操控模式预设"))
        val presetRow = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
        }
        for (preset in TouchControlPreset.entries) {
            val item = LinearLayout(context).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(10), dp(8), dp(10), dp(8))
                setOnClickListener {
                    updateLayout {
                        it.copy(
                            name = "OreUI ${preset.displayName}",
                            preset = preset,
                            showJoystick = preset != TouchControlPreset.CLASSIC_DPAD,
                        )
                    }
                    refreshPresetCardStyles()
                }
            }
            item.addView(TextView(context).apply {
                text = preset.displayName
                setTextColor(Color.WHITE)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                paint.isFakeBoldText = true
            })
            item.addView(TextView(context).apply {
                text = preset.subtitle
                setTextColor(Color.rgb(190, 194, 202))
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 10.5f)
                setPadding(0, dp(3), 0, 0)
            })
            presetCards[preset] = item
            presetRow.addView(
                item,
                LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.MATCH_PARENT, 1f).apply {
                    marginEnd = dp(6)
                },
            )
        }
        body.addView(presetRow)
        refreshPresetCardStyles()

        // Section 2: Sliders
        body.addView(makeSectionTitle("手感与外观"))
        body.addView(
            makeSliderRow(
                title = "视角灵敏度",
                minVal = 40,
                maxVal = 250,
                initialVal = (currentLayout.lookSensitivity * 100f).roundToInt(),
                formatValue = { "${"%.2f".format(it / 100f)}x" },
            ) { v ->
                updateLayout { it.copy(lookSensitivity = (v / 100f).coerceIn(0.4f, 2.5f)) }
            },
        )
        body.addView(
            makeSliderRow(
                title = "摇杆与按键大小",
                minVal = 70,
                maxVal = 140,
                initialVal = (currentLayout.controlScale * 100f).roundToInt(),
                formatValue = { "$it%" },
            ) { v ->
                updateLayout { it.copy(controlScale = (v / 100f).coerceIn(0.7f, 1.4f)) }
            },
        )
        body.addView(
            makeSliderRow(
                title = "控件透明度",
                minVal = 25,
                maxVal = 100,
                initialVal = (currentLayout.opacity * 100f).roundToInt(),
                formatValue = { "$it%" },
            ) { v ->
                updateLayout { it.copy(opacity = (v / 100f).coerceIn(0.25f, 1.0f)) }
            },
        )

        // Section 3: Toggles
        body.addView(makeSectionTitle("交互增强"))
        body.addView(
            makeToggleRow("摇杆前推满自动疾跑", currentLayout.autoSprintOnFullForward) { checked ->
                updateLayout { it.copy(autoSprintOnFullForward = checked) }
            },
        )
        body.addView(
            makeToggleRow("按住攻击 / 使用键时可滑动转视角", currentLayout.lookWhileInteracting) { checked ->
                updateLayout { it.copy(lookWhileInteracting = checked) }
            },
        )
        body.addView(
            makeToggleRow("底部 1–9 快捷栏触控切格区", currentLayout.showHotbarTouchStrip) { checked ->
                updateLayout { it.copy(showHotbarTouchStrip = checked) }
            },
        )
        body.addView(
            makeToggleRow("显示触控诊断浮条 (SDL / 抓鼠 / 坐标)", currentLayout.showInputDiagnostics) { checked ->
                updateLayout { it.copy(showInputDiagnostics = checked) }
            },
        )
        body.addView(
            makeToggleRow("在菜单启用虚拟鼠标指针 (兼容特殊模组)", initialVirtualMouse) { checked ->
                onVirtualMouseChanged(checked)
            },
        )
        body.addView(
            makeToggleRow("在主菜单预览 MCBE 虚拟按键", initialPreviewHudInMenu) { checked ->
                onPreviewHudInMenuChanged(checked)
            },
        )

        scroll.addView(body)
        card.addView(
            scroll,
            LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT,
            ),
        )

        val maxCardW = dp(520)
        val lp = LayoutParams(maxCardW, LayoutParams.WRAP_CONTENT, Gravity.CENTER).apply {
            leftMargin = dp(24)
            rightMargin = dp(24)
            topMargin = dp(16)
            bottomMargin = dp(16)
        }
        addView(card, lp)
    }

    private fun updateLayout(transform: (ControlLayout) -> ControlLayout) {
        currentLayout = transform(currentLayout)
        onLayoutChanged(currentLayout)
    }

    private fun refreshPresetCardStyles() {
        for ((preset, view) in presetCards) {
            val selected = currentLayout.preset == preset
            view.background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(4).toFloat()
                setColor(if (selected) Color.argb(220, 44, 102, 30) else Color.argb(180, 45, 47, 52))
                setStroke(dp(2), if (selected) Color.rgb(122, 224, 94) else Color.rgb(86, 90, 98))
            }
        }
    }

    private fun makeSectionTitle(label: String): TextView = TextView(context).apply {
        text = label
        setTextColor(Color.rgb(164, 172, 184))
        setTextSize(TypedValue.COMPLEX_UNIT_SP, 11.5f)
        setPadding(0, dp(10), 0, dp(6))
    }

    private fun makeSliderRow(
        title: String,
        minVal: Int,
        maxVal: Int,
        initialVal: Int,
        formatValue: (Int) -> String,
        onValue: (Int) -> Unit,
    ): View {
        val row = LinearLayout(context).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, dp(4), 0, dp(4))
        }
        val valueLabel = TextView(context).apply {
            text = formatValue(initialVal.coerceIn(minVal, maxVal))
            setTextColor(Color.rgb(138, 224, 112))
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            gravity = Gravity.END
        }
        row.addView(
            TextView(context).apply {
                text = title
                setTextColor(Color.WHITE)
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            },
            LinearLayout.LayoutParams(dp(120), LinearLayout.LayoutParams.WRAP_CONTENT),
        )
        val seek = SeekBar(context).apply {
            max = (maxVal - minVal).coerceAtLeast(1)
            progress = (initialVal - minVal).coerceIn(0, max)
            setOnSeekBarChangeListener(object : SeekBar.OnSeekBarChangeListener {
                override fun onProgressChanged(sb: SeekBar?, p: Int, fromUser: Boolean) {
                    val actual = minVal + p
                    valueLabel.text = formatValue(actual)
                    if (fromUser) onValue(actual)
                }

                override fun onStartTrackingTouch(sb: SeekBar?) {}
                override fun onStopTrackingTouch(sb: SeekBar?) {}
            })
        }
        row.addView(seek, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
        row.addView(valueLabel, LinearLayout.LayoutParams(dp(56), LinearLayout.LayoutParams.WRAP_CONTENT))
        return row
    }

    private fun makeToggleRow(title: String, initialChecked: Boolean, onToggle: (Boolean) -> Unit): View =
        CheckBox(context).apply {
            text = title
            isChecked = initialChecked
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12.5f)
            setOnCheckedChangeListener { _, checked -> onToggle(checked) }
        }

    private fun makeActionButton(label: String, primary: Boolean, onClick: () -> Unit): Button =
        Button(context).apply {
            text = label
            isAllCaps = false
            setTextColor(Color.WHITE)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setPadding(dp(12), 0, dp(12), 0)
            background = GradientDrawable().apply {
                shape = GradientDrawable.RECTANGLE
                cornerRadius = dp(4).toFloat()
                setColor(if (primary) Color.rgb(60, 133, 39) else Color.rgb(58, 61, 68))
                setStroke(dp(1), if (primary) Color.rgb(122, 224, 94) else Color.rgb(106, 110, 118))
            }
            setOnClickListener { onClick() }
        }

    private fun dp(value: Int): Int =
        TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics,
        ).toInt()
}
