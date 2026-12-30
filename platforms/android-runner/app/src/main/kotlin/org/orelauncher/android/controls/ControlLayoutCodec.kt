/*
 * OreLauncher Android Touch Control Layout Codec & Pojav/Zalith Importer (Phase 5.2)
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
    val version: Int = 1,
    val name: String = "OreLauncher Default",
    val opacity: Float = 0.78f,
    val showJoystick: Boolean = true,
    val autoSprintOnFullForward: Boolean = true,
    val buttons: List<VirtualControlButton>,
)

object ControlLayoutCodec {
    fun defaultLayout(): ControlLayout = ControlLayout(
        name = "OreUI Bedrock Touch",
        opacity = 0.78f,
        showJoystick = true,
        autoSprintOnFullForward = true,
        buttons = listOf(
            // Top utility bar
            VirtualControlButton("esc", "ESC", 0.04f, 0.05f, 52, 36, glfwKey = GlfwCodes.KEY_ESCAPE),
            VirtualControlButton("inv", "INV", 0.13f, 0.05f, 52, 36, glfwKey = GlfwCodes.KEY_E),
            VirtualControlButton("chat", "CHAT", 0.22f, 0.05f, 58, 36, glfwKey = GlfwCodes.KEY_T, opensChatIme = true),
            VirtualControlButton("f5", "F5", 0.32f, 0.05f, 48, 36, glfwKey = GlfwCodes.KEY_F5),
            VirtualControlButton("f3", "F3", 0.40f, 0.05f, 48, 36, glfwKey = GlfwCodes.KEY_F3),
            VirtualControlButton("mouse", "MOUSE", 0.49f, 0.05f, 68, 36, toggleable = true, togglesMouseMode = true),

            // Right-hand combat & movement cluster
            VirtualControlButton("attack", "ATK", 0.78f, 0.48f, 68, 56, mouseButton = GlfwCodes.MOUSE_BUTTON_LEFT),
            VirtualControlButton("use", "USE", 0.89f, 0.48f, 68, 56, mouseButton = GlfwCodes.MOUSE_BUTTON_RIGHT),
            VirtualControlButton("sneak", "SNEAK", 0.78f, 0.72f, 68, 52, glfwKey = GlfwCodes.KEY_LEFT_SHIFT, toggleable = true),
            VirtualControlButton("jump", "JUMP", 0.89f, 0.72f, 68, 64, glfwKey = GlfwCodes.KEY_SPACE),
        ),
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
        put("opacity", layout.opacity.toDouble())
        put("show_joystick", layout.showJoystick)
        put("auto_sprint_on_full_forward", layout.autoSprintOnFullForward)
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
        val buttons = mutableListOf<VirtualControlButton>()
        val arr = obj.optJSONArray("buttons") ?: JSONArray()
        for (i in 0 until arr.length()) {
            val item = arr.optJSONObject(i) ?: continue
            buttons.add(
                VirtualControlButton(
                    id = item.optString("id", "btn_$i"),
                    label = item.optString("label", "BTN"),
                    xFraction = item.optDouble("x_fraction", 0.5).toFloat().coerceIn(0f, 0.95f),
                    yFraction = item.optDouble("y_fraction", 0.5).toFloat().coerceIn(0f, 0.95f),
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
        return ControlLayout(
            version = obj.optInt("version", 1),
            name = obj.optString("name", "Custom Layout"),
            opacity = obj.optDouble("opacity", 0.78).toFloat().coerceIn(0.2f, 1.0f),
            showJoystick = obj.optBoolean("show_joystick", true),
            autoSprintOnFullForward = obj.optBoolean("auto_sprint_on_full_forward", true),
            buttons = if (buttons.isEmpty()) defaultLayout().buttons else buttons,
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
            name = root.optString("info", "Imported Community Layout"),
            opacity = 0.78f,
            showJoystick = true,
            autoSprintOnFullForward = true,
            buttons = if (imported.isEmpty()) defaultLayout().buttons else imported,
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
