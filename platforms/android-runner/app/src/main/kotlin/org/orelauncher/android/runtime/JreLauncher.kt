/*
 * OreLauncher Android OpenJDK JNI Launcher Wrapper
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Attribution:
 * Android OpenJDK `libjli.so` / `JLI_Launch` execution sequencing, library preloading,
 * and stdout/stderr redirection patterns are informed by PojavLauncher (GNU GPL v3.0)
 * and ZalithLauncher 2 (GNU GPL v3.0). Implemented cleanly for OreLauncher's dual-process
 * `:game` and `:worker` runtime architecture.
 */
package org.orelauncher.android.runtime

import android.content.Context
import android.system.Os
import android.util.Log
import android.view.Surface
import org.orelauncher.android.bridge.BridgeProtocol
import java.io.File
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Kotlin facade over `libore_jre_exec.so` (`src/main/cpp/ore_jre_exec.cpp`).
 *
 * Security invariant: NEVER logs raw JVM or Minecraft arguments (protects `--accessToken`).
 */
object JreLauncher {
    private const val TAG = "OreJreLauncher"
    private const val MAX_HEADLESS_OUTPUT_CHARS = 64 * 1024

    private val nativeLoaded = AtomicBoolean(false)

    interface StdioLogCallback {
        fun onLogLine(stream: String, line: String)
    }

    data class RuntimeLayout(
        val runtimeDir: File,
        val libJli: File,
        val libJvm: File?,
        val libraryDirs: List<File>,
    )

    data class HeadlessResult(
        val exitCode: Int?,
        val stdout: String,
        val stderr: String,
        val error: String?,
    )

    fun ensureNativeLoaded(): Boolean {
        if (nativeLoaded.get()) return true
        return runCatching {
            System.loadLibrary("ore_jre_exec")
            nativeLoaded.set(true)
            true
        }.onFailure { err ->
            Log.w(TAG, "libore_jre_exec.so unavailable in this build: ${err.message}")
        }.getOrDefault(false)
    }

    external fun nativeSetSurface(surface: Surface?, width: Int, height: Int)
    external fun nativeStartStdioRedirect(callback: StdioLogCallback): Boolean
    external fun nativeChdir(workingDir: String): Boolean
    external fun nativePreloadLibrary(libraryPath: String): Boolean
    external fun nativeLaunchJli(libJliPath: String, args: Array<String>): Int

    fun updateSurface(surface: Surface?, width: Int, height: Int) {
        if (!ensureNativeLoaded()) return
        runCatching { nativeSetSurface(surface, width, height) }
            .onFailure { Log.w(TAG, "nativeSetSurface failed: ${it.message}") }
    }

    /**
     * Resolves `libjli.so` and `libjvm.so` across both modern OpenJDK 17/21 (`lib/libjli.so`)
     * and legacy OpenJDK 8 (`jre/lib/aarch64/jli/libjli.so` or `lib/aarch64/jli/libjli.so`) layouts.
     */
    fun resolveRuntimeLayout(runtimeDirPath: String): RuntimeLayout? {
        if (runtimeDirPath.isBlank()) return null
        val root = File(runtimeDirPath)
        if (!root.isDirectory) return null

        val jliCandidates = listOf(
            File(root, "lib/libjli.so"),
            File(root, "lib/jli/libjli.so"),
            File(root, "lib/aarch64/jli/libjli.so"),
            File(root, "jre/lib/aarch64/jli/libjli.so"),
        )
        val libJli = jliCandidates.firstOrNull { it.isFile } ?: return null

        val jvmCandidates = listOf(
            File(root, "lib/server/libjvm.so"),
            File(root, "lib/aarch64/server/libjvm.so"),
            File(root, "jre/lib/aarch64/server/libjvm.so"),
            File(root, "lib/client/libjvm.so"),
        )
        val libJvm = jvmCandidates.firstOrNull { it.isFile }

        val libDirs = linkedSetOf<File>().apply {
            libJli.parentFile?.let { add(it) }
            libJvm?.parentFile?.let { add(it) }
            listOf(
                File(root, "lib"),
                File(root, "lib/server"),
                File(root, "lib/aarch64"),
                File(root, "lib/aarch64/server"),
                File(root, "jre/lib/aarch64"),
                File(root, "jre/lib/aarch64/server"),
            ).filter { it.isDirectory }.forEach { add(it) }
        }.toList()

        return RuntimeLayout(
            runtimeDir = root,
            libJli = libJli,
            libJvm = libJvm,
            libraryDirs = libDirs,
        )
    }

    /**
     * Locates the staged LWJGL3-Android class bridge JAR (`lwjgl-glfw-classes.jar`), if present.
     */
    fun findAndroidLwjglJar(context: Context): File? {
        val candidates = listOf(
            File(context.filesDir, "runtime/lwjgl-glfw-classes.jar"),
            File(context.filesDir, "lwjgl/lwjgl-glfw-classes.jar"),
            File(context.noBackupFilesDir, "runtime/lwjgl-glfw-classes.jar"),
        )
        return candidates.firstOrNull { it.isFile }
    }

    /**
     * Launches Minecraft Java Edition inside the isolated `:game` process via `JLI_Launch`.
     *
     * Returns `null` if native JNI artifacts or managed Android OpenJDK runtime are not staged yet
     * so `GameActivity` can cleanly report an actionable diagnostic message (or stay in skeleton
     * verification mode).
     */
    fun launchGameJvm(
        context: Context,
        request: BridgeProtocol.SpawnGameRequest,
        renderer: RendererRegistry.ResolvedRenderer,
        onLog: (stream: String, line: String) -> Unit,
    ): Int? {
        if (!ensureNativeLoaded()) {
            onLog("launcher", "libore_jre_exec.so not loaded; cannot invoke JLI_Launch")
            return null
        }

        val layout = resolveRuntimeLayout(request.runtimeDir)
            ?: resolveRuntimeLayout(File(request.spec.program).parentFile?.parent ?: "")
        if (layout == null) {
            onLog(
                "launcher",
                "Managed Android OpenJDK runtime missing libjli.so at '${request.runtimeDir}'",
            )
            return null
        }

        val nativeLibDir = context.applicationInfo.nativeLibraryDir
        val lwjglJar = findAndroidLwjglJar(context)
        val rendererLibName = renderer.libraryFile?.name ?: renderer.defaultLibraryName
        val rendererLibPath = renderer.libraryFile?.absolutePath ?: rendererLibName

        val ldPaths = buildList {
            add(nativeLibDir)
            renderer.libraryFile?.parentFile?.absolutePath?.let { add(it) }
            layout.libraryDirs.forEach { add(it.absolutePath) }
            System.getenv("LD_LIBRARY_PATH")?.takeIf { it.isNotBlank() }?.let { add(it) }
        }.distinct().joinToString(":")

        applyEnv(
            baseEnv = request.spec.env,
            extraEnv = buildMap {
                put("JAVA_HOME", layout.runtimeDir.absolutePath)
                put("LD_LIBRARY_PATH", ldPaths)
                put("ORE_ANDROID_RENDERER", renderer.id)
                put("ORE_ANDROID_RESOLUTION_SCALE", request.resolutionScalePct.toString())
                put("LIBGL_NAME", rendererLibName)
                putAll(renderer.envVars)
            },
            nativeLibDir = nativeLibDir,
            lwjglJarPath = lwjglJar?.absolutePath ?: "",
            rendererLibPath = rendererLibPath,
        )

        if (request.spec.workingDir.isNotBlank()) {
            val workDir = File(request.spec.workingDir)
            if (!workDir.exists()) workDir.mkdirs()
            nativeChdir(workDir.absolutePath)
        }

        nativeStartStdioRedirect(object : StdioLogCallback {
            override fun onLogLine(stream: String, line: String) {
                onLog(stream, line)
            }
        })

        // Preload OpenAL, selected GL renderer, and libjvm.so into RTLD_GLOBAL before JLI_Launch.
        val openAlSo = File(nativeLibDir, "libopenal.so")
        if (openAlSo.isFile) {
            nativePreloadLibrary(openAlSo.absolutePath)
        }
        renderer.libraryFile?.takeIf { it.isFile }?.let {
            nativePreloadLibrary(it.absolutePath)
        }
        layout.libJvm?.let {
            nativePreloadLibrary(it.absolutePath)
        }

        val expandedArgs = buildList {
            add("java")
            for (raw in request.spec.args) {
                add(
                    substitutePlaceholders(
                        raw = raw,
                        nativeLibDir = nativeLibDir,
                        lwjglJarPath = lwjglJar?.absolutePath ?: "",
                        rendererLibPath = rendererLibPath,
                    ),
                )
            }
        }.toTypedArray()

        onLog(
            "launcher",
            "Starting Android OpenJDK JLI_Launch (renderer=${renderer.id}, scale=${request.resolutionScalePct}%, argc=${expandedArgs.size})",
        )
        return nativeLaunchJli(layout.libJli.absolutePath, expandedArgs)
    }

    /**
     * Executes a short-lived Forge/NeoForge installer processor inside the `:worker` process.
     */
    fun launchHeadlessJvm(
        context: Context,
        request: BridgeProtocol.HeadlessJavaRequest,
    ): HeadlessResult {
        if (!ensureNativeLoaded()) {
            return HeadlessResult(
                exitCode = null,
                stdout = "",
                stderr = "",
                error = "libore_jre_exec.so is not loaded in :worker process",
            )
        }

        val layout = resolveRuntimeLayout(request.runtimeDir)
        if (layout == null) {
            return HeadlessResult(
                exitCode = null,
                stdout = "",
                stderr = "",
                error = "Android OpenJDK runtime missing libjli.so at '${request.runtimeDir}'",
            )
        }

        val nativeLibDir = context.applicationInfo.nativeLibraryDir
        val ldPaths = buildList {
            add(nativeLibDir)
            layout.libraryDirs.forEach { add(it.absolutePath) }
            System.getenv("LD_LIBRARY_PATH")?.takeIf { it.isNotBlank() }?.let { add(it) }
        }.distinct().joinToString(":")

        applyEnv(
            baseEnv = request.env,
            extraEnv = mapOf(
                "JAVA_HOME" to layout.runtimeDir.absolutePath,
                "LD_LIBRARY_PATH" to ldPaths,
            ),
            nativeLibDir = nativeLibDir,
            lwjglJarPath = "",
            rendererLibPath = "",
        )

        if (request.workingDir.isNotBlank()) {
            val workDir = File(request.workingDir)
            if (!workDir.exists()) workDir.mkdirs()
            nativeChdir(workDir.absolutePath)
        }

        val stdoutBuf = StringBuilder()
        val stderrBuf = StringBuilder()
        val lock = Any()
        nativeStartStdioRedirect(object : StdioLogCallback {
            override fun onLogLine(stream: String, line: String) {
                synchronized(lock) {
                    val target = if (stream == "stderr") stderrBuf else stdoutBuf
                    if (target.length < MAX_HEADLESS_OUTPUT_CHARS) {
                        if (target.isNotEmpty()) target.append('\n')
                        target.append(line)
                    }
                }
            }
        })

        layout.libJvm?.let { nativePreloadLibrary(it.absolutePath) }

        val argv = buildList {
            add("java")
            add("-Djava.awt.headless=true")
            add("-Dos.name=Linux")
            if (request.classpath.isNotBlank()) {
                add("-cp")
                add(request.classpath)
            }
            add(request.mainClass)
            addAll(request.args)
        }.toTypedArray()

        Log.i(TAG, "Invoking headless JLI_Launch for mainClass=${request.mainClass} (argc=${argv.size})")
        val code = nativeLaunchJli(layout.libJli.absolutePath, argv)
        val outStr: String
        val errStr: String
        synchronized(lock) {
            outStr = stdoutBuf.toString()
            errStr = stderrBuf.toString()
        }
        return HeadlessResult(
            exitCode = code,
            stdout = outStr,
            stderr = errStr,
            error = if (code < 0) "JLI_Launch failed with internal code $code" else null,
        )
    }

    private fun applyEnv(
        baseEnv: Map<String, String>,
        extraEnv: Map<String, String>,
        nativeLibDir: String,
        lwjglJarPath: String,
        rendererLibPath: String,
    ) {
        val merged = linkedMapOf<String, String>()
        merged.putAll(baseEnv)
        merged.putAll(extraEnv)
        for ((k, rawVal) in merged) {
            val v = substitutePlaceholders(
                raw = rawVal,
                nativeLibDir = nativeLibDir,
                lwjglJarPath = lwjglJarPath,
                rendererLibPath = rendererLibPath,
            )
            runCatching { Os.setenv(k, v, true) }
        }
    }

    private fun substitutePlaceholders(
        raw: String,
        nativeLibDir: String,
        lwjglJarPath: String,
        rendererLibPath: String,
    ): String {
        var result = raw
        if (result.contains("\${ore_android_native_lib_dir}")) {
            result = result.replace("\${ore_android_native_lib_dir}", nativeLibDir)
        }
        if (result.contains("\${ore_android_lwjgl_jar}")) {
            result = result.replace("\${ore_android_lwjgl_jar}", lwjglJarPath)
        }
        if (result.contains("\${ore_android_renderer_lib}")) {
            result = result.replace("\${ore_android_renderer_lib}", rendererLibPath)
        }
        return result
    }
}
