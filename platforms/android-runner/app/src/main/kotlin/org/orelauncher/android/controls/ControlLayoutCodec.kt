/*
 * OreLauncher Android Touch Control Layout Codec, MCPE Presets & Custom Placements (Phase 5.2)
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Attribution:
 * Community JSON layout field conventions (`controlDataList`, `keycodes`, `isToggle`, `opacity`)
 * are compatible with open-source PojavLauncher (GNU GPL v3.0) and ZalithLauncher 2 (GNU GPL v3.0)
 * control layout schemas so players can import existing community touch layouts cleanly.
 */
package org.orelauncher.android.controls

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

enum class TouchControlPreset(val id: String, val displayName: String, val subtitle: String) {
    JOYSTICK_CROSSHAIR(
        id = "joystick_crosshair",
        displayName = "摇杆 + 准心",
        subtitle = "MCPE 新版风格 · 右侧独立攻击/使用/跳跃/潜行键",
    ),
    JOYSTICK_TAP(
        id = "joystick_tap",
        displayName = "摇杆 + 点触",
        subtitle = "精简按钮 · 短按交互/放置，长按持续挖掘",
    ),
    CLASSIC_DPAD(
        id = "classic_dpad",
        displayName = "经典十字键",
        subtitle = "MCPE 经典方向十字键 + 中心潜行",
    );

    companion object {
        fun fromId(raw: String?): TouchControlPreset =
            entries.firstOrNull { it.id == raw } ?: JOYSTICK_CROSSHAIR
    }
}

/**
 * Per-widget normalized position and local scale multiplier persisted by the visual layout editor.
 * `(xFraction, yFraction)` represent the widget's top-left anchor within the screen's safe area.
 */
data class WidgetPlacement(
    val xFraction: Float,
    val yFraction: Float,
    val scale: Float = 1.0f,
)

/** Standard built-in widget identifiers editable in `ControlLayoutEditorOverlay`. */
object BuiltinWidgetIds {
    const val JOYSTICK = "joystick"
    const val DPAD = "dpad"
    const val ATTACK = "attack"
    const val USE = "use"
    const val JUMP = "jump"
    const val SNEAK = "sneak"
    const val SPRINT = "sprint"
    const val INVENTORY = "inventory"
    const val HOTBAR = "hotbar"
}

/** Quick-add custom Minecraft key templates for the visual layout editor. */
data class QuickKeyTemplate(
    val label: String,
    val title: String,
    val glfwKey: Int? = null,
    val mouseButton: Int? = null,
    val toggleable: Boolean = false,
)

object QuickKeyCatalog {
    val templates: List<QuickKeyTemplate> = listOf(
        QuickKeyTemplate("Q", "丢弃物品 (Q)", glfwKey = GlfwCodes.KEY_Q),
        QuickKeyTemplate("F", "切换副手 (F)", glfwKey = GlfwCodes.KEY_F),
        QuickKeyTemplate("TAB", "玩家列表 (Tab)", glfwKey = GlfwCodes.KEY_TAB),
        QuickKeyTemplate("中键", "选取方块 (鼠标中键)", mouseButton = GlfwCodes.MOUSE_BUTTON_MIDDLE),
        QuickKeyTemplate("疾跑", "疾跑锁定 (Ctrl)", glfwKey = GlfwCodes.KEY_LEFT_CONTROL, toggleable = true),
        QuickKeyTemplate("F1", "隐藏 HUD (F1)", glfwKey = GlfwCodes.KEY_F1),
        QuickKeyTemplate("F2", "游戏截图 (F2)", glfwKey = GlfwCodes.KEY_F2),
        QuickKeyTemplate("F3", "调试信息 (F3)", glfwKey = GlfwCodes.KEY_F3),
        QuickKeyTemplate("F5", "切换视角 (F5)", glfwKey = GlfwCodes.KEY_F5),
        QuickKeyTemplate("Shift", "Shift (切换)", glfwKey = GlfwCodes.KEY_LEFT_SHIFT, toggleable = true),
        QuickKeyTemplate("左键", "持续左键 (切换)", mouseButton = GlfwCodes.MOUSE_BUTTON_LEFT, toggleable = true),
        QuickKeyTemplate("右键", "持续右键 (切换)", mouseButton = GlfwCodes.MOUSE_BUTTON_RIGHT, toggleable = true),
        QuickKeyTemplate("E", "背包 (E)", glfwKey = GlfwCodes.KEY_E),
        QuickKeyTemplate("ESC", "暂停 / 返回 (ESC)", glfwKey = GlfwCodes.KEY_ESCAPE),
    )
}

data class VirtualControlButton(
    val id: String,
    val label: String,
    /** Normalized horizontal anchor in `[0.0, 1.0]`. */
    val xFraction: Float,
    /** Normalized vertical anchor in `[0.0, 1.0]`. */
    val yFraction: Float,
    val widthDp: Int,
    val heightDp: Int,
    val glfwKey: Int? = null,
    val mouseButton: Int? = null,
    val toggleable: Boolean = false,
    val opensChatIme: Boolean = false,
    val togglesMouseMode: Boolean = false,
)

data class ControlLayout(
    val version: Int = 2,
    val name: String = "OreUI MCPE Touch",
    val preset: TouchControlPreset = TouchControlPreset.JOYSTICK_CROSSHAIR,
    val opacity: Float = 0.76f,
    val controlScale: Float = 1.0f,
    val lookSensitivity: Float = 1.0f,
    val showJoystick: Boolean = true,
    val autoSprintOnFullForward: Boolean = true,
    val lookWhileInteracting: Boolean = true,
    val showHotbarTouchStrip: Boolean = true,
    val showInputDiagnostics: Boolean = false,
    val widgetPlacements: Map<String, WidgetPlacement> = emptyMap(),
    val buttons: List<VirtualControlButton> = emptyList(),
)

object ControlLayoutCodec {
    fun defaultLayout(preset: TouchControlPreset = TouchControlPreset.JOYSTICK_CROSSHAIR): ControlLayout =
        ControlLayout(
            version = 2,
            name = "OreUI ${preset.displayName}",
            preset = preset,
            opacity = 0.76f,
            controlScale = 1.0f,
            lookSensitivity = 1.0f,
            showJoystick = preset != TouchControlPreset.CLASSIC_DPAD,
            autoSprintOnFullForward = true,
            lookWhileInteracting = true,
            showHotbarTouchStrip = true,
            widgetPlacements = emptyMap(),
            buttons = emptyList(),
        )

    fun loadOrDefault(file: File): ControlLayout {
        if (!file.isFile) return defaultLayout()
        return runCatching {
            val raw = file.readText()
            val obj = JSONObject(raw)
            if (obj.has("controlDataList")) {
                importPojavOrZalithJson(raw)
            } else {
                fromOreJson(obj)
            }
        }.getOrElse { defaultLayout() }
    }

    fun save(file: File, layout: ControlLayout) {
        file.parentFile?.mkdirs()
        file.writeText(toOreJson(layout).toString(2))
    }

    fun toOreJson(layout: ControlLayout): JSONObject = JSONObject().apply {
        put("version", layout.version)
        put("name", layout.name)
        put("preset", layout.preset.id)
        put("opacity", layout.opacity.toDouble())
        put("control_scale", layout.controlScale.toDouble())
        put("look_sensitivity", layout.lookSensitivity.toDouble())
        put("show_joystick", layout.showJoystick)
        put("auto_sprint_on_full_forward", layout.autoSprintOnFullForward)
        put("look_while_interacting", layout.lookWhileInteracting)
        put("show_hotbar_touch_strip", layout.showHotbarTouchStrip)
        put("show_input_diagnostics", layout.showInputDiagnostics)
        put("widget_placements", JSONObject().apply {
            for ((id, placement) in layout.widgetPlacements) {
                put(id, JSONObject().apply {
                    put("x_fraction", placement.xFraction.toDouble())
                    put("y_fraction", placement.yFraction.toDouble())
                    put("scale", placement.scale.toDouble())
                })
            }
        })
        put("buttons", JSONArray().apply {
            for (btn in layout.buttons) {
                put(JSONObject().apply {
                    put("id", btn.id)
                    put("label", btn.label)
                    put("x_fraction", btn.xFraction.toDouble())
                    put("y_fraction", btn.yFraction.toDouble())
                    put("width_dp", btn.widthDp)
                    put("height_dp", btn.heightDp)
                    if (btn.glfwKey != null) put("glfw_key", btn.glfwKey)
                    if (btn.mouseButton != null) put("mouse_button", btn.mouseButton)
                    put("toggleable", btn.toggleable)
                    put("opens_chat_ime", btn.opensChatIme)
                    put("toggles_mouse_mode", btn.togglesMouseMode)
                })
            }
        })
    }

    fun fromOreJson(obj: JSONObject): ControlLayout {
        val version = obj.optInt("version", 1)
        val buttons = mutableListOf<VirtualControlButton>()
        val placements = linkedMapOf<String, WidgetPlacement>()

        if (version >= 2) {
            val arr = obj.optJSONArray("buttons") ?: JSONArray()
            for (i in 0 until arr.length()) {
                val item = arr.optJSONObject(i) ?: continue
                buttons.add(
                    VirtualControlButton(
                        id = item.optString("id", "btn_$i"),
                        label = item.optString("label", "BTN"),
                        xFraction = item.optDouble("x_fraction", 0.5).toFloat().coerceIn(0f, 0.96f),
                        yFraction = item.optDouble("y_fraction", 0.5).toFloat().coerceIn(0f, 0.96f),
                        widthDp = item.optInt("width_dp", 56).coerceIn(36, 160),
                        heightDp = item.optInt("height_dp", 44).coerceIn(32, 160),
                        glfwKey = if (item.has("glfw_key")) item.optInt("glfw_key") else null,
                        mouseButton = if (item.has("mouse_button")) item.optInt("mouse_button") else null,
                        toggleable = item.optBoolean("toggleable", false),
                        opensChatIme = item.optBoolean("opens_chat_ime", false),
                        togglesMouseMode = item.optBoolean("toggles_mouse_mode", false),
                    ),
                )
            }
            val placementObj = obj.optJSONObject("widget_placements")
            if (placementObj != null) {
                val keys = placementObj.keys()
                while (keys.hasNext()) {
                    val key = keys.next()
                    val item = placementObj.optJSONObject(key) ?: continue
                    placements[key] = WidgetPlacement(
                        xFraction = item.optDouble("x_fraction", 0.5).toFloat().coerceIn(0f, 0.96f),
                        yFraction = item.optDouble("y_fraction", 0.5).toFloat().coerceIn(0f, 0.96f),
                        scale = item.optDouble("scale", 1.0).toFloat().coerceIn(0.60f, 1.60f),
                    )
                }
            }
        }
        val preset = TouchControlPreset.fromId(obj.optString("preset", ""))
        return ControlLayout(
            version = 2,
            name = obj.optString("name", "OreUI ${preset.displayName}"),
            preset = preset,
            opacity = obj.optDouble("opacity", 0.76).toFloat().coerceIn(0.25f, 1.0f),
            controlScale = obj.optDouble("control_scale", 1.0).toFloat().coerceIn(0.70f, 1.40f),
            lookSensitivity = obj.optDouble("look_sensitivity", 1.0).toFloat().coerceIn(0.40f, 2.50f),
            showJoystick = obj.optBoolean("show_joystick", preset != TouchControlPreset.CLASSIC_DPAD),
            autoSprintOnFullForward = obj.optBoolean("auto_sprint_on_full_forward", true),
            lookWhileInteracting = obj.optBoolean("look_while_interacting", true),
            showHotbarTouchStrip = obj.optBoolean("show_hotbar_touch_strip", true),
            showInputDiagnostics = obj.optBoolean("show_input_diagnostics", false),
            widgetPlacements = placements,
            buttons = buttons,
        )
    }

    /**
     * Imports a community PojavLauncher / ZalithLauncher 2 JSON control layout (`controlDataList`)
     * into OreLauncher's native `ControlLayout` model.
     */
    fun importPojavOrZalithJson(rawJson: String): ControlLayout {
        val root = JSONObject(rawJson)
        val list = root.optJSONArray("controlDataList") ?: return defaultLayout()
        val imported = mutableListOf<VirtualControlButton>()
        for (i in 0 until list.length()) {
            val item = list.optJSONObject(i) ?: continue
            val name = item.optString("name", "KEY").take(10)
            val keycodes = item.optJSONArray("keycodes")
            val primaryCode = if (keycodes != null && keycodes.length() > 0) {
                keycodes.optInt(0, 0)
            } else {
                0
            }
            val (glfwKey, mouseBtn) = when (primaryCode) {
                -1 -> null to GlfwCodes.MOUSE_BUTTON_LEFT
                -2 -> null to GlfwCodes.MOUSE_BUTTON_RIGHT
                -3 -> null to GlfwCodes.MOUSE_BUTTON_MIDDLE
                in 1..512 -> primaryCode to null
                else -> null to null
            }
            if (glfwKey == null && mouseBtn == null) continue

            val xFrac = parseRatioExpression(item.optString("dynamicX", ""), fallback = (0.1f + (i % 6) * 0.14f))
            val yFrac = parseRatioExpression(item.optString("dynamicY", ""), fallback = (0.15f + (i / 6) * 0.18f))

            imported.add(
                VirtualControlButton(
                    id = "imported_$i",
                    label = name,
                    xFraction = xFrac.coerceIn(0.02f, 0.92f),
                    yFraction = yFrac.coerceIn(0.02f, 0.88f),
                    widthDp = item.optDouble("width", 56.0).toInt().coerceIn(36, 140),
                    heightDp = item.optDouble("height", 44.0).toInt().coerceIn(32, 140),
                    glfwKey = glfwKey,
                    mouseButton = mouseBtn,
                    toggleable = item.optBoolean("isToggle", false),
                ),
            )
        }
        return ControlLayout(
            version = 2,
            name = root.optString("info", "Imported Community Layout"),
            preset = TouchControlPreset.JOYSTICK_CROSSHAIR,
            opacity = 0.76f,
            showJoystick = true,
            autoSprintOnFullForward = true,
            buttons = imported,
        )
    }

    private fun parseRatioExpression(expr: String, fallback: Float): Float {
        if (expr.isBlank()) return fallback
        val match = Regex("""([0-9]+(?:\.[0-9]+)?)\s*\*\s*\$?screen_(?:width|height)""").find(expr)
        val direct = match?.groupValues?.getOrNull(1)?.toFloatOrNull()
        if (direct != null) {
            return if (direct > 1.0f) direct / 100.0f else direct
        }
        return expr.trim().toFloatOrNull()?.let { if (it > 1.0f) it / 100.0f else it } ?: fallback
    }
}
