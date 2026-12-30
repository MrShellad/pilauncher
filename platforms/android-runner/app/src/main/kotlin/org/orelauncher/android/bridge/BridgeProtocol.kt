package org.orelauncher.android.bridge

import org.json.JSONArray
import org.json.JSONObject

/**
 * Strictly symmetric NDJSON frame definitions matching
 * `crates/ore-edition-java/src/platform/android_bridge/mod.rs`.
 *
 * Security rule: NEVER log `LaunchSpecPayload.args` to logcat; only log `redactedArgs` count or
 * non-sensitive metadata.
 */
object BridgeProtocol {
    const val PROTOCOL_VERSION = 1
    const val ENV_BRIDGE_SOCK = "ORE_ANDROID_BRIDGE_SOCK"
    const val ENV_BRIDGE_TOKEN = "ORE_ANDROID_BRIDGE_TOKEN"

    data class LaunchSpecPayload(
        val program: String,
        val args: List<String>,
        val redactedArgs: List<String>,
        val env: Map<String, String>,
        val workingDir: String,
    ) {
        fun toJson(): JSONObject = JSONObject().apply {
            put("program", program)
            put("args", JSONArray(args))
            put("redacted_args", JSONArray(redactedArgs))
            put("env", JSONObject(env))
            put("working_dir", workingDir)
        }

        companion object {
            fun fromJson(obj: JSONObject): LaunchSpecPayload {
                val argsList = buildList {
                    val arr = obj.optJSONArray("args") ?: JSONArray()
                    for (i in 0 until arr.length()) add(arr.optString(i, ""))
                }
                val redactedList = buildList {
                    val arr = obj.optJSONArray("redacted_args") ?: JSONArray()
                    for (i in 0 until arr.length()) add(arr.optString(i, ""))
                }
                val envMap = linkedMapOf<String, String>()
                val envObj = obj.optJSONObject("env")
                if (envObj != null) {
                    val keys = envObj.keys()
                    while (keys.hasNext()) {
                        val k = keys.next()
                        envMap[k] = envObj.optString(k, "")
                    }
                }
                return LaunchSpecPayload(
                    program = obj.optString("program", ""),
                    args = argsList,
                    redactedArgs = redactedList,
                    env = envMap,
                    workingDir = obj.optString("working_dir", ""),
                )
            }
        }
    }

    data class SpawnGameRequest(
        val requestId: String,
        val instanceId: String,
        val runtimeDir: String,
        val rendererId: String,
        val resolutionScalePct: Int,
        val controlMode: String,
        val gamepadMode: String,
        val spec: LaunchSpecPayload,
    ) {
        fun toChildPayloadJson(): JSONObject = JSONObject().apply {
            put("request_id", requestId)
            put("instance_id", instanceId)
            put("runtime_dir", runtimeDir)
            put("renderer_id", rendererId)
            put("resolution_scale_pct", resolutionScalePct)
            put("control_mode", controlMode)
            put("gamepad_mode", gamepadMode)
            put("spec", spec.toJson())
        }

        companion object {
            fun fromJson(obj: JSONObject): SpawnGameRequest = SpawnGameRequest(
                requestId = obj.getString("request_id"),
                instanceId = obj.getString("instance_id"),
                runtimeDir = obj.optString("runtime_dir", ""),
                rendererId = obj.optString("renderer_id", "mobileglues"),
                resolutionScalePct = obj.optInt("resolution_scale_pct", 100).coerceIn(50, 100),
                controlMode = obj.optString("control_mode", "auto"),
                gamepadMode = obj.optString("gamepad_mode", "auto"),
                spec = LaunchSpecPayload.fromJson(obj.getJSONObject("spec")),
            )
        }
    }

    data class HeadlessJavaRequest(
        val requestId: String,
        val runtimeDir: String,
        val classpath: String,
        val mainClass: String,
        val args: List<String>,
        val env: Map<String, String>,
        val workingDir: String,
        val timeoutSecs: Long?,
    ) {
        fun toChildPayloadJson(): JSONObject = JSONObject().apply {
            put("request_id", requestId)
            put("runtime_dir", runtimeDir)
            put("classpath", classpath)
            put("main_class", mainClass)
            put("args", JSONArray(args))
            put("env", JSONObject(env))
            put("working_dir", workingDir)
            if (timeoutSecs != null) put("timeout_secs", timeoutSecs)
        }

        companion object {
            fun fromJson(obj: JSONObject): HeadlessJavaRequest {
                val argsList = buildList {
                    val arr = obj.optJSONArray("args") ?: JSONArray()
                    for (i in 0 until arr.length()) add(arr.optString(i, ""))
                }
                val envMap = linkedMapOf<String, String>()
                val envObj = obj.optJSONObject("env")
                if (envObj != null) {
                    val keys = envObj.keys()
                    while (keys.hasNext()) {
                        val k = keys.next()
                        envMap[k] = envObj.optString(k, "")
                    }
                }
                return HeadlessJavaRequest(
                    requestId = obj.getString("request_id"),
                    runtimeDir = obj.optString("runtime_dir", ""),
                    classpath = obj.optString("classpath", ""),
                    mainClass = obj.optString("main_class", ""),
                    args = argsList,
                    env = envMap,
                    workingDir = obj.optString("working_dir", ""),
                    timeoutSecs = if (obj.has("timeout_secs") && !obj.isNull("timeout_secs")) {
                        obj.optLong("timeout_secs")
                    } else {
                        null
                    },
                )
            }
        }
    }

    data class RendererDescriptor(
        val id: String,
        val displayName: String,
        val isBuiltin: Boolean,
        val minGlesMajor: Int,
        val notes: String?,
    ) {
        fun toJson(): JSONObject = JSONObject().apply {
            put("id", id)
            put("display_name", displayName)
            put("is_builtin", isBuiltin)
            put("min_gles_major", minGlesMajor)
            if (notes != null) put("notes", notes) else put("notes", JSONObject.NULL)
        }
    }

    fun helloAck(ok: Boolean, error: String? = null): String = JSONObject().apply {
        put("type", "hello_ack")
        put("ok", ok)
        put("protocol_version", PROTOCOL_VERSION)
        if (error != null) put("error", error)
    }.toString()

    fun gameStarted(requestId: String, instanceId: String, pid: Int?): String = JSONObject().apply {
        put("type", "game_started")
        put("request_id", requestId)
        put("instance_id", instanceId)
        if (pid != null) put("pid", pid)
    }.toString()

    fun gameLog(instanceId: String, stream: String, line: String): String = JSONObject().apply {
        put("type", "game_log")
        put("instance_id", instanceId)
        put("stream", stream)
        put("line", line)
    }.toString()

    fun gameExited(
        instanceId: String,
        exitCode: Int?,
        signal: Int? = null,
        oomKilled: Boolean = false,
    ): String = JSONObject().apply {
        put("type", "game_exited")
        put("instance_id", instanceId)
        if (exitCode != null) put("exit_code", exitCode)
        if (signal != null) put("signal", signal)
        put("oom_killed", oomKilled)
    }.toString()

    fun terminateAck(
        requestId: String,
        instanceId: String,
        ok: Boolean,
        error: String? = null,
    ): String = JSONObject().apply {
        put("type", "terminate_ack")
        put("request_id", requestId)
        put("instance_id", instanceId)
        put("ok", ok)
        if (error != null) put("error", error)
    }.toString()

    fun headlessExited(
        requestId: String,
        exitCode: Int?,
        stdout: String,
        stderr: String,
        error: String? = null,
    ): String = JSONObject().apply {
        put("type", "headless_exited")
        put("request_id", requestId)
        if (exitCode != null) put("exit_code", exitCode)
        put("stdout", stdout)
        put("stderr", stderr)
        if (error != null) put("error", error)
    }.toString()

    fun renderersList(requestId: String, renderers: List<RendererDescriptor>): String =
        JSONObject().apply {
            put("type", "renderers_list")
            put("request_id", requestId)
            put("renderers", JSONArray().apply {
                renderers.forEach { put(it.toJson()) }
            })
        }.toString()

    fun gamepadEvent(deviceName: String, kind: String, code: Int, value: Float): String =
        JSONObject().apply {
            put("type", "gamepad_event")
            put("device_name", deviceName)
            put("kind", kind)
            put("code", code)
            put("value", value.toDouble())
        }.toString()

    fun error(message: String, requestId: String? = null): String = JSONObject().apply {
        put("type", "error")
        if (requestId != null) put("request_id", requestId)
        put("message", message)
    }.toString()
}
