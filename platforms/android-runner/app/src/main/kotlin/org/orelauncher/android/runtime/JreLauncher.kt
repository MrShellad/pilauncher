/*
 * OreLauncher Android OpenJDK JNI Launcher Wrapper
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 *
 * Attribution:
 * Android OpenJDK `ZLBridge.setLdLibraryPath` / `ZLBridge.dlopen` / `VMLauncher.launchJVM`
 * sequencing, LWJGL 3.3.3 / 3.4.1 classpath & native staging, DNS `resolv.conf` provisioning,
 * and MobileGlues configuration conventions are informed by PojavLauncher (GNU GPL v3.0)
 * and ZalithLauncher 2 (https://github.com/ZalithLauncher/ZalithLauncher2, GNU GPL v3.0).
 * Implemented cleanly for OreLauncher's dual-process `:game` and `:worker` architecture.
 */
package org.orelauncher.android.runtime

import android.content.Context
import android.os.Build
import android.system.Os
import android.util.Log
import android.view.Surface
import com.movtery.zalithlauncher.bridge.LoggerBridge
import com.movtery.zalithlauncher.bridge.NativeLibraryLoader
import com.movtery.zalithlauncher.bridge.ZLBridge
import com.oracle.dalvik.VMLauncher
import org.lwjgl.glfw.CallbackBridge
import org.orelauncher.android.bridge.BridgeProtocol
import java.io.File
import java.io.FileOutputStream
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.atomic.AtomicBoolean

/**
 * Orchestrates live Minecraft Java Edition execution inside `:game` (via `libpojavexec.so`,
 * `ZLBridge`, `CallbackBridge`, `VMLauncher`, LWJGL 3.3.3/3.4.1, MobileGlues/GL4ES, OpenAL)
 * and headless Forge/NeoForge installer processors inside `:worker`.
 *
 * Security invariant: NEVER logs raw JVM or Minecraft arguments (protects `--accessToken`).
 */
object JreLauncher {
    private const val TAG = "OreJreLauncher"
    private const val MAX_HEADLESS_OUTPUT_CHARS = 64 * 1024

    private val pojavLoaded = AtomicBoolean(false)
    private val oreFallbackLoaded = AtomicBoolean(false)

    @Volatile
    var lastBridgeError: String? = null
        private set

    @Volatile
    var optionalBridgeWarnings: String? = null
        private set

    interface StdioLogCallback {
        fun onLogLine(stream: String, line: String)
    }

    data class RuntimeLayout(
        val runtimeDir: File,
        val libJli: File,
        val libJvm: File?,
        val javaLibDir: File,
        val libraryDirs: List<File>,
        val isJdk8: Boolean,
    )

    data class LwjglBundle(
        val version: String,
        val classpath: String,
        val nativesDir: File,
        val jarCount: Int,
    )

    data class ReadinessCheck(
        val pojavBridgeReady: Boolean,
        val bridgeError: String?,
        val jreReady: Boolean,
        val jrePathDetail: String,
        val rendererReady: Boolean,
        val rendererDetail: String,
        val lwjglReady: Boolean,
        val lwjglDetail: String,
        val openAlReady: Boolean,
        val sdl3Ready: Boolean,
        val patcherReady: Boolean,
    ) {
        val canLaunchGame: Boolean
            get() = pojavBridgeReady && jreReady && rendererReady && lwjglReady
    }

    data class HeadlessResult(
        val exitCode: Int?,
        val stdout: String,
        val stderr: String,
        val error: String?,
    )

    fun ensurePojavBridgeLoaded(): Boolean {
        if (pojavLoaded.get()) return true

        val coreLoaded = runCatching {
            NativeLibraryLoader.loadPojavLib()
            true
        }.onFailure { err ->
            val detail = "libpojavexec.so: ${err.javaClass.simpleName}: ${err.message}"
            lastBridgeError = detail
            Log.e(TAG, "Failed to load core runtime bridge ($detail)", err)
        }.getOrDefault(false)

        if (!coreLoaded) return false

        val warnings = mutableListOf<String>()
        runCatching {
            NativeLibraryLoader.loadExitHookLib()
        }.onFailure { err ->
            val w = "exithook: ${err.javaClass.simpleName}: ${err.message}"
            warnings.add(w)
            Log.w(TAG, "Optional libexithook.so unavailable ($w)", err)
        }
        runCatching {
            NativeLibraryLoader.loadPojavAWTLib()
        }.onFailure { err ->
            val w = "pojavexec_awt: ${err.javaClass.simpleName}: ${err.message}"
            warnings.add(w)
            Log.w(TAG, "Optional libpojavexec_awt.so unavailable ($w)", err)
        }

        lastBridgeError = null
        optionalBridgeWarnings = warnings.takeIf { it.isNotEmpty() }?.joinToString("; ")
        pojavLoaded.set(true)
        Log.i(
            TAG,
            "Android runtime bridge ready (pojav=OK, exithook=${NativeLibraryLoader.isExitHookLoaded()}, " +
                "awt=${NativeLibraryLoader.isPojavAwtLoaded()})",
        )
        return true
    }

    fun ensureNativeLoaded(): Boolean {
        if (ensurePojavBridgeLoaded()) return true
        if (oreFallbackLoaded.get()) return true
        return runCatching {
            System.loadLibrary("ore_jre_exec")
            oreFallbackLoaded.set(true)
            true
        }.onFailure { err ->
            Log.w(TAG, "libore_jre_exec.so unavailable: ${err.message}")
        }.getOrDefault(false)
    }

    external fun nativeSetSurface(surface: Surface?, width: Int, height: Int)
    external fun nativeStartStdioRedirect(callback: StdioLogCallback): Boolean
    external fun nativeChdir(workingDir: String): Boolean
    external fun nativePreloadLibrary(libraryPath: String): Boolean
    external fun nativeLaunchJli(libJliPath: String, args: Array<String>): Int

    fun updateSurface(surface: Surface?, rawWidth: Int, rawHeight: Int, scaledWidth: Int, scaledHeight: Int) {
        if (ensurePojavBridgeLoaded()) {
            runCatching {
                if (surface != null) {
                    CallbackBridge.physicalWidth = rawWidth.coerceAtLeast(1)
                    CallbackBridge.physicalHeight = rawHeight.coerceAtLeast(1)
                    CallbackBridge.sendUpdateWindowSize(
                        scaledWidth.coerceAtLeast(1),
                        scaledHeight.coerceAtLeast(1),
                    )
                    ZLBridge.setupBridgeWindow(surface)
                } else {
                    ZLBridge.releaseBridgeWindow()
                }
            }.onFailure { Log.w(TAG, "ZLBridge surface update failed: ${it.message}") }
        }
    }

    fun checkReadiness(
        context: Context,
        request: BridgeProtocol.SpawnGameRequest,
        renderer: RendererRegistry.ResolvedRenderer,
    ): ReadinessCheck {
        val pojavOk = ensurePojavBridgeLoaded()
        val layout = resolveRuntimeLayout(request.runtimeDir)
            ?: resolveRuntimeLayout(File(request.spec.program).parentFile?.parent ?: "")
        val lwjglVer = resolveLwjglVersion(request)
        val lwjglBundle = runCatching { ensureLwjglUnpacked(context, lwjglVer) }.getOrNull()
        val nativeLibDir = File(context.applicationInfo.nativeLibraryDir)
        val rendererSo = renderer.libraryFile?.takeIf { it.isFile }
        val openAlSo = File(nativeLibDir, "libopenal.so")
        val sdl3So = File(nativeLibDir, "libSDL3.so")
        val patcherJar = runCatching { ensureMioLibPatcherUnpacked(context) }.getOrNull()

        return ReadinessCheck(
            pojavBridgeReady = pojavOk,
            bridgeError = lastBridgeError,
            jreReady = layout != null,
            jrePathDetail = layout?.runtimeDir?.name ?: "missing (${request.runtimeDir})",
            rendererReady = rendererSo != null,
            rendererDetail = rendererSo?.name ?: "missing (${renderer.defaultLibraryName})",
            lwjglReady = lwjglBundle != null && lwjglBundle.jarCount > 0,
            lwjglDetail = lwjglBundle?.let { "LWJGL ${it.version} (${it.jarCount} jars)" }
                ?: "missing LWJGL $lwjglVer bundle",
            openAlReady = openAlSo.isFile,
            sdl3Ready = sdl3So.isFile,
            patcherReady = patcherJar?.isFile == true,
        )
    }

    /**
     * Resolves `libjli.so`, `libjvm.so`, and library search directories across modern OpenJDK
     * 17/21/25 (`lib/libjli.so` or `lib/jli/libjli.so`) and legacy OpenJDK 8 (`jre/lib/aarch64/...`).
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
            File(root, "jre/lib/aarch64/libjli.so"),
            File(root, "lib/amd64/jli/libjli.so"),
            File(root, "jre/lib/amd64/jli/libjli.so"),
        )
        val libJli = jliCandidates.firstOrNull { it.isFile } ?: return null

        val jvmCandidates = listOf(
            File(root, "lib/server/libjvm.so"),
            File(root, "lib/aarch64/server/libjvm.so"),
            File(root, "jre/lib/aarch64/server/libjvm.so"),
            File(root, "lib/amd64/server/libjvm.so"),
            File(root, "jre/lib/amd64/server/libjvm.so"),
            File(root, "lib/client/libjvm.so"),
        )
        val libJvm = jvmCandidates.firstOrNull { it.isFile }
        val isJdk8 = File(root, "jre/lib/aarch64").isDirectory || File(root, "lib/aarch64").isDirectory

        val javaLibDir = listOf(
            File(root, "jre/lib/aarch64"),
            File(root, "lib/aarch64"),
            File(root, "lib"),
        ).firstOrNull { it.isDirectory } ?: libJli.parentFile ?: root

        val libDirs = linkedSetOf<File>().apply {
            libJli.parentFile?.let { add(it) }
            libJvm?.parentFile?.let { add(it) }
            add(javaLibDir)
            listOf(
                File(root, "lib"),
                File(root, "lib/jli"),
                File(root, "lib/server"),
                File(root, "lib/aarch64"),
                File(root, "lib/aarch64/jli"),
                File(root, "lib/aarch64/server"),
                File(root, "jre/lib/aarch64"),
                File(root, "jre/lib/aarch64/jli"),
                File(root, "jre/lib/aarch64/server"),
            ).filter { it.isDirectory }.forEach { add(it) }
        }.toList()

        return RuntimeLayout(
            runtimeDir = root,
            libJli = libJli,
            libJvm = libJvm,
            javaLibDir = javaLibDir,
            libraryDirs = libDirs,
            isJdk8 = isJdk8,
        )
    }

    fun resolveLwjglVersion(request: BridgeProtocol.SpawnGameRequest): String {
        val explicit = request.spec.env["ORE_ANDROID_LWJGL_VERSION"]?.trim()
        if (explicit == "3.4.1" || explicit == "3.3.3") return explicit
        val mcVer = request.spec.env["ORE_ANDROID_MC_VERSION"]?.trim().orEmpty()
        val major = mcVer.substringBefore('.').toIntOrNull() ?: 1
        return if (major >= 26) "3.4.1" else "3.3.3"
    }

    /**
     * Unpacks bundled Android-patched LWJGL (`3.3.3` or `3.4.1`) JARs and ARM64 natives
     * from APK assets into `<filesDir>/app_runtime/lwjgl/<ver>/` once per app install/update.
     */
    fun ensureLwjglUnpacked(context: Context, version: String): LwjglBundle? {
        val assetBase = "app_runtime/lwjgl/$version"
        val entries = runCatching { context.assets.list(assetBase) }.getOrNull()
        if (entries.isNullOrEmpty()) return null

        val targetDir = File(context.filesDir, assetBase)
        val stampFile = File(targetDir, ".unpacked-stamp")
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, 0)
        val expectedStamp = "${pkgInfo.longVersionCode}-${pkgInfo.lastUpdateTime}-$version"

        if (!stampFile.isFile || runCatching { stampFile.readText() }.getOrNull() != expectedStamp) {
            copyAssetDirRecursive(context, assetBase, targetDir)
            runCatching { stampFile.writeText(expectedStamp) }
        }

        val nativesDir = File(targetDir, "natives/arm64-v8a")
        if (nativesDir.isDirectory) {
            nativesDir.listFiles()?.forEach { f ->
                if (f.isFile && f.name.endsWith(".so")) {
                    runCatching { Os.chmod(f.absolutePath, 0x1ed) } // 0755
                }
            }
        }

        val jars = targetDir.listFiles()
            ?.filter { it.isFile && it.name.endsWith(".jar") && it.name != "lwjgl-lwjglx.jar" }
            ?.sortedBy { lwjglJarSortOrder(it.name, version) }
            .orEmpty()
        if (jars.isEmpty()) return null

        return LwjglBundle(
            version = version,
            classpath = jars.joinToString(":") { it.absolutePath },
            nativesDir = nativesDir,
            jarCount = jars.size,
        )
    }

    private fun lwjglJarSortOrder(name: String, version: String): Int = when (name) {
        "lwjgl.jar" -> 0
        "lwjgl-$version-merged-modules.jar" -> 1
        else -> 2
    }

    /**
     * Unpacks bundled `MioLibPatcher.jar` (GPL-3.0 JVM `-javaagent` that patches LWJGL native hash
     * checks and Java 25 OSHI FFM libc lookups on Android) once per app install/update.
     */
    fun ensureMioLibPatcherUnpacked(context: Context): File? {
        val assetPath = "app_runtime/patcher/MioLibPatcher.jar"
        val targetDir = File(context.filesDir, "app_runtime/patcher")
        val targetFile = File(targetDir, "MioLibPatcher.jar")
        val stampFile = File(targetDir, ".unpacked-stamp")
        val pkgInfo = context.packageManager.getPackageInfo(context.packageName, 0)
        val expectedStamp = "${pkgInfo.longVersionCode}-${pkgInfo.lastUpdateTime}-patcher"

        if (targetFile.isFile && runCatching { stampFile.readText() }.getOrNull() == expectedStamp) {
            return targetFile
        }
        return runCatching {
            targetDir.mkdirs()
            context.assets.open(assetPath).use { input ->
                FileOutputStream(targetFile).use { output ->
                    input.copyTo(output)
                }
            }
            runCatching { stampFile.writeText(expectedStamp) }
            targetFile
        }.getOrNull()
    }

    /**
     * Removes desktop Mojang `org.lwjgl`, `jinput-platform`, and `twitch-platform` entries from
     * `-cp` so only OreLauncher's Android-patched LWJGL 3.3.3/3.4.1 JARs are loaded (matching
     * ZalithLauncher 2's classpath filter).
     */
    private fun sanitizeAndroidClasspath(rawClasspath: String): String {
        val entries = rawClasspath.split(':')
        val kept = ArrayList<String>(entries.size)
        for (entry in entries) {
            val trimmed = entry.trim()
            if (trimmed.isEmpty()) continue
            val norm = trimmed.replace('\\', '/')
            val isOurAndroidLwjgl = norm.contains("/app_runtime/lwjgl/")
            if (!isOurAndroidLwjgl) {
                if (norm.contains("/libraries/org/lwjgl/") ||
                    norm.contains("/jinput-platform") ||
                    norm.contains("/twitch-platform")
                ) {
                    continue
                }
            }
            kept.add(trimmed)
        }
        return kept.joinToString(":")
    }

    private fun copyAssetDirRecursive(context: Context, assetPath: String, destDir: File) {
        val children = runCatching { context.assets.list(assetPath) }.getOrNull() ?: return
        if (children.isEmpty()) {
            destDir.parentFile?.mkdirs()
            context.assets.open(assetPath).use { input ->
                FileOutputStream(destDir).use { output ->
                    input.copyTo(output)
                }
            }
        } else {
            destDir.mkdirs()
            for (child in children) {
                copyAssetDirRecursive(context, "$assetPath/$child", File(destDir, child))
            }
        }
    }

    /**
     * Launches Minecraft Java Edition inside the isolated `:game` process via `libpojavexec.so`
     * (`ZLBridge` + `LoggerBridge` + `VMLauncher.launchJVM`).
     */
    fun launchGameJvm(
        context: Context,
        request: BridgeProtocol.SpawnGameRequest,
        renderer: RendererRegistry.ResolvedRenderer,
        surfaceWidth: Int,
        surfaceHeight: Int,
        onLog: (stream: String, line: String) -> Unit,
    ): Int? {
        if (!ensurePojavBridgeLoaded()) {
            onLog("launcher", "libpojavexec.so not loaded; cannot invoke VMLauncher.launchJVM")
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

        val lwjglVer = resolveLwjglVersion(request)
        val lwjglBundle = ensureLwjglUnpacked(context, lwjglVer)
        if (lwjglBundle == null) {
            onLog("launcher", "Missing Android LWJGL $lwjglVer runtime bundle in APK assets")
            return null
        }

        val nativeLibDir = context.applicationInfo.nativeLibraryDir
        val rendererLibName = renderer.libraryFile?.name ?: renderer.defaultLibraryName
        val rendererLibPath = renderer.libraryFile?.absolutePath ?: rendererLibName

        val workDir = if (request.spec.workingDir.isNotBlank()) {
            File(request.spec.workingDir).also { if (!it.exists()) it.mkdirs() }
        } else {
            context.filesDir
        }

        // Start native LoggerBridge FIRST so all C/JNI/stdout/stderr lines stream back to OreLauncher.
        // Native `LoggerBridge.start` opens the file with O_WRONLY|O_TRUNC (no O_CREAT), so the
        // file MUST exist beforehand or it throws java.io.IOException (ENOENT).
        val logsDir = File(workDir, "logs").also { if (!it.exists()) it.mkdirs() }
        val logFile = File(logsDir, "ore-android-latest.log")
        runCatching {
            if (!logFile.exists()) {
                logFile.createNewFile()
            }
        }.onFailure { err ->
            onLog("launcher", "Failed to pre-create log file ${logFile.absolutePath}: ${err.message}")
        }
        runCatching {
            LoggerBridge.setListener { line ->
                if (!line.isNullOrEmpty()) {
                    onLog("stdout", line)
                }
            }
            LoggerBridge.start(logFile.absolutePath)
        }.onFailure { err ->
            onLog("launcher", "LoggerBridge.start warning: ${err.javaClass.simpleName}: ${err.message}")
        }

        // Ensure MobileGlues directory & default config exist when using MobileGlues.
        val mgDir = File(context.filesDir, "mobileglues").also { if (!it.exists()) it.mkdirs() }
        ensureDefaultMobileGluesConfig(mgDir)

        // Normalize critical Android display/input entries in Minecraft's options.txt so
        // logical UI coordinates stay 1:1 with CallbackBridge.windowWidth/windowHeight.
        normalizeMinecraftOptions(
            workDir = workDir,
            windowWidth = surfaceWidth.coerceAtLeast(320),
            windowHeight = surfaceHeight.coerceAtLeast(240),
        )

        // Ensure resolv.conf exists for Java DNS resolution on Android.
        val resolvFile = ensureResolvConf(File(context.filesDir, "runtime"))

        // Bionic linker namespace path (passed to ZLBridge.setLdLibraryPath): includes JRE dirs
        // so dlopen("libjli.so") and OpenJDK native libs resolve cleanly.
        val linkerLdPaths = buildList {
            layout.libraryDirs.forEach { add(it.absolutePath) }
            add("/system/lib64")
            add("/vendor/lib64")
            add("/vendor/lib64/hw")
            add("/system_ext/lib64")
            renderer.libraryFile?.parentFile?.absolutePath?.let { add(it) }
            if (lwjglBundle.nativesDir.isDirectory) add(lwjglBundle.nativesDir.absolutePath)
            add(nativeLibDir)
        }.distinct().joinToString(":")

        // Process LD_LIBRARY_PATH env var (matching Zalith2): MUST NOT contain `<jre>/lib/server`
        // (or any dir with `libjvm.so`), otherwise OpenJDK's `libjli.so` `RequiresSetenv()` detects
        // a mismatch and calls `execve(argv[0])` which fails with `EACCES Permission denied` under
        // Android 10+ W^X SELinux policy!
        val envLdPaths = buildList {
            if (lwjglBundle.nativesDir.isDirectory) add(lwjglBundle.nativesDir.absolutePath)
            add("/system/lib64")
            add("/vendor/lib64")
            add("/vendor/lib64/hw")
            add("/system_ext/lib64")
            renderer.libraryFile?.parentFile?.absolutePath?.let { add(it) }
            add(nativeLibDir)
        }.distinct().joinToString(":")

        // Critical on Android 8+: update linker namespace search path via liblinkerhook / ZLBridge.
        ZLBridge.setLdLibraryPath(linkerLdPaths)

        val pojavRenderer = when (renderer.id) {
            RendererRegistry.RENDERER_MOBILEGLUES -> "opengles3_mobileglues"
            RendererRegistry.RENDERER_GL4ES -> "opengles2"
            else -> renderer.envVars["POJAV_RENDERER"] ?: "opengles3"
        }

        val dalvikVmPtr = runCatching { ZLBridge.getJavaVMPointer().toString() }.getOrDefault("0")
        val dalvikAppPtr = runCatching { ZLBridge.jObjectToString(context.applicationContext) }.getOrDefault("")
        val sysPath = System.getenv("PATH").orEmpty()
        val combinedPath = buildList {
            add(File(layout.runtimeDir, "bin").absolutePath)
            if (sysPath.isNotBlank()) add(sysPath)
        }.joinToString(":")

        applyEnv(
            baseEnv = request.spec.env,
            extraEnv = buildMap {
                put("POJAV_NATIVEDIR", nativeLibDir)
                put("PATH", combinedPath)
                put("HOME", workDir.absolutePath)
                put("TMPDIR", context.cacheDir.absolutePath)
                put("JAVA_HOME", if (layout.isJdk8 && File(layout.runtimeDir, "jre").isDirectory) {
                    File(layout.runtimeDir, "jre").absolutePath
                } else {
                    layout.runtimeDir.absolutePath
                })
                put("LD_LIBRARY_PATH", envLdPaths)
                put("POJAV_RENDERER", pojavRenderer)
                put("ORE_ANDROID_RENDERER", renderer.id)
                put("ORE_ANDROID_RESOLUTION_SCALE", request.resolutionScalePct.toString())
                put("LIBGL_NAME", rendererLibName)
                put("SDL_OPENGL_LIBRARY", rendererLibName)
                put("SDL_ORIENTATIONS", "LandscapeLeft LandscapeRight")
                put("MG_DIR_PATH", mgDir.absolutePath)
                put("ALSOFT_DRIVERS", "opensl")
                put("AWTSTUB_WIDTH", surfaceWidth.coerceAtLeast(320).toString())
                put("AWTSTUB_HEIGHT", surfaceHeight.coerceAtLeast(240).toString())
                put("DALVIK_JAVAVM", dalvikVmPtr)
                if (dalvikAppPtr.isNotBlank()) put("DALVIK_APPLICATION", dalvikAppPtr)
                if (renderer.id == RendererRegistry.RENDERER_MOBILEGLUES) {
                    put("LIBGL_ES", "3")
                    put("LIBGL_EGL", rendererLibName)
                    put("POJAVEXEC_EGL", rendererLibName)
                    put("SDL_EGL_LIBRARY", rendererLibPath)
                    put("MG_COUNT_LAUNCH", "1")
                } else {
                    put("SDL_EGL_LIBRARY", "libEGL.so")
                }
                putAll(renderer.envVars)
            },
            nativeLibDir = nativeLibDir,
            lwjglClasspath = lwjglBundle.classpath,
            lwjglNativesDir = lwjglBundle.nativesDir.absolutePath,
            rendererLibPath = rendererLibPath,
        )

        // Preload OpenJDK core shared libraries, OpenAL, and selected GL renderer via ZLBridge.dlopen.
        dlopenJavaRuntime(layout)
        val openAlSo = File(nativeLibDir, "libopenal.so")
        if (openAlSo.isFile) ZLBridge.dlopen(openAlSo.absolutePath)
        val jsoundSo = File(nativeLibDir, "libjsound.so")
        if (jsoundSo.isFile) ZLBridge.dlopen(jsoundSo.absolutePath)
        renderer.libraryFile?.takeIf { it.isFile }?.let { ZLBridge.dlopen(it.absolutePath) }

        val javaHomePath = if (layout.isJdk8 && File(layout.runtimeDir, "jre").isDirectory) {
            File(layout.runtimeDir, "jre").absolutePath
        } else {
            layout.runtimeDir.absolutePath
        }

        val freetypeSo = File(lwjglBundle.nativesDir, "libfreetype.so")
        val sdl3So = File(nativeLibDir, "libSDL3.so")
        val patcherJar = ensureMioLibPatcherUnpacked(context)
        val combinedNativeLibPath = buildList {
            if (lwjglBundle.nativesDir.isDirectory) add(lwjglBundle.nativesDir.absolutePath)
            add(nativeLibDir)
        }.distinct().joinToString(":")

        val androidBaseProps = buildList {
            add("-Djava.home=$javaHomePath")
            add("-Djava.io.tmpdir=${context.cacheDir.absolutePath}")
            add("-Duser.home=${workDir.absolutePath}")
            add("-Duser.language=${Locale.getDefault().language.ifBlank { "en" }}")
            add("-Duser.country=${Locale.getDefault().country}")
            add("-Duser.timezone=${TimeZone.getDefault().id}")
            add("-Dos.version=Android-${Build.VERSION.RELEASE}")
            add("-Dglfwstub.windowWidth=${surfaceWidth.coerceAtLeast(320)}")
            add("-Dglfwstub.windowHeight=${surfaceHeight.coerceAtLeast(240)}")
            add("-Dext.net.resolvPath=${resolvFile.absolutePath}")
            add("-Dlog4j2.formatMsgNoLookups=true")
            add("-Dfile.encoding=UTF-8")
            add("-Dsun.stdout.encoding=UTF-8")
            add("-Dsun.stderr.encoding=UTF-8")
            add("-Djava.library.path=$combinedNativeLibPath")
            add("-Dorg.lwjgl.librarypath=$combinedNativeLibPath")
            add("-Dorg.lwjgl.system.SharedLibraryExtractPath=${context.cacheDir.absolutePath}")
            add("-Djna.boot.library.path=$nativeLibDir")
            add("-Djna.tmpdir=${context.cacheDir.absolutePath}")
            add("-Dio.netty.native.workdir=${context.cacheDir.absolutePath}")
            add("-Dorg.lwjgl.system.allocator=system")
            add("-Dorg.lwjgl.spvc.libname=spirv-cross-c-shared")
            if (sdl3So.isFile) {
                add("-Dorg.lwjgl.sdl.libname=${sdl3So.absolutePath}")
            }
            if (openAlSo.isFile) {
                add("-Dorg.lwjgl.openal.libname=${openAlSo.absolutePath}")
            }
            if (freetypeSo.isFile) {
                add("-Dorg.lwjgl.freetype.libname=${freetypeSo.absolutePath}")
            }
        }

        val forcedOverridePrefixes = setOf(
            "-Djava.library.path=",
            "-Dorg.lwjgl.librarypath=",
            "-Dorg.lwjgl.system.SharedLibraryExtractPath=",
            "-Djna.boot.library.path=",
            "-Djna.tmpdir=",
            "-Dio.netty.native.workdir=",
            "-Dorg.lwjgl.sdl.libname=",
            "-Dorg.lwjgl.openal.libname=",
            "-Dorg.lwjgl.freetype.libname=",
            "-Dorg.lwjgl.system.allocator=",
            "-Dorg.lwjgl.spvc.libname=",
            "-XX:ActiveProcessorCount=",
        )
        val strippedAndroidFlags = setOf(
            "-d32",
            "-d64",
            "-Xint",
            "-XX:+UseLargePages",
            "-XX:+UseLargePagesInMetaspace",
            "-XX:+UseTransparentHugePages",
        )

        val expandedArgs = buildList {
            add(File(layout.runtimeDir, "bin/java").absolutePath)
            if (patcherJar != null && patcherJar.isFile) {
                add("-javaagent:${patcherJar.absolutePath}")
            }
            add("-XX:-UseBASE64Intrinsics")
            val filteredRequestArgs = request.spec.args.filterNot { arg ->
                arg in strippedAndroidFlags ||
                    forcedOverridePrefixes.any { prefix -> arg.startsWith(prefix) }
            }
            val existingPrefixes = filteredRequestArgs
                .filter { it.startsWith("-D") && it.contains('=') }
                .mapTo(mutableSetOf()) { it.substringBefore('=') }
            for (prop in androidBaseProps) {
                if (prop.substringBefore('=') !in existingPrefixes) {
                    add(prop)
                }
            }
            add("-XX:ActiveProcessorCount=${Runtime.getRuntime().availableProcessors().coerceAtLeast(1)}")
            var nextIsClasspath = false
            for (raw in filteredRequestArgs) {
                val substituted = substitutePlaceholders(
                    raw = raw,
                    nativeLibDir = nativeLibDir,
                    lwjglClasspath = lwjglBundle.classpath,
                    lwjglNativesDir = lwjglBundle.nativesDir.absolutePath,
                    rendererLibPath = rendererLibPath,
                )
                if (nextIsClasspath) {
                    add(sanitizeAndroidClasspath(substituted))
                    nextIsClasspath = false
                } else {
                    add(substituted)
                    if (substituted == "-cp" || substituted == "-classpath") {
                        nextIsClasspath = true
                    }
                }
            }
        }.toTypedArray()

        onLog(
            "launcher",
            "Starting Minecraft via VMLauncher (backend=${renderer.id}, " +
                "lwjgl=${lwjglBundle.version}, patcher=${patcherJar?.isFile == true}, " +
                "sdl3=${sdl3So.isFile}, surface=${surfaceWidth}x${surfaceHeight}, argc=${expandedArgs.size})",
        )

        runCatching { ZLBridge.setupExitMethod(context.applicationContext) }
            .onFailure { onLog("launcher", "setupExitMethod warning: ${it.message}") }
        if (NativeLibraryLoader.isExitHookLoaded()) {
            runCatching { ZLBridge.initializeGameExitHook() }
                .onFailure { onLog("launcher", "initializeGameExitHook warning: ${it.message}") }
        }
        ZLBridge.chdir(workDir.absolutePath)
        CallbackBridge.nativeSetInputReady(true)

        return VMLauncher.launchJVM(expandedArgs)
    }

    /**
     * Executes a short-lived Forge/NeoForge installer processor inside the `:worker` process.
     */
    fun launchHeadlessJvm(
        context: Context,
        request: BridgeProtocol.HeadlessJavaRequest,
    ): HeadlessResult {
        val usePojav = ensurePojavBridgeLoaded()
        if (!usePojav && !ensureNativeLoaded()) {
            return HeadlessResult(
                exitCode = null,
                stdout = "",
                stderr = "",
                error = "Neither libpojavexec.so nor libore_jre_exec.so is loaded in :worker process",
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
        val linkerLdPaths = buildList {
            layout.libraryDirs.forEach { add(it.absolutePath) }
            add("/system/lib64")
            add("/vendor/lib64")
            add("/vendor/lib64/hw")
            add("/system_ext/lib64")
            add(nativeLibDir)
        }.distinct().joinToString(":")

        // Exclude JRE lib dirs from env LD_LIBRARY_PATH so OpenJDK libjli never re-execs `bin/java`.
        val envLdPaths = buildList {
            add("/system/lib64")
            add("/vendor/lib64")
            add("/vendor/lib64/hw")
            add("/system_ext/lib64")
            add(nativeLibDir)
        }.distinct().joinToString(":")

        val workDir = if (request.workingDir.isNotBlank()) {
            File(request.workingDir).also { if (!it.exists()) it.mkdirs() }
        } else {
            context.filesDir
        }

        applyEnv(
            baseEnv = request.env,
            extraEnv = mapOf(
                "POJAV_NATIVEDIR" to nativeLibDir,
                "JAVA_HOME" to layout.runtimeDir.absolutePath,
                "LD_LIBRARY_PATH" to envLdPaths,
                "TMPDIR" to context.cacheDir.absolutePath,
            ),
            nativeLibDir = nativeLibDir,
            lwjglClasspath = "",
            lwjglNativesDir = nativeLibDir,
            rendererLibPath = "",
        )

        val stdoutBuf = StringBuilder()
        val stderrBuf = StringBuilder()
        val lock = Any()

        val argv = buildList {
            add(File(layout.runtimeDir, "bin/java").absolutePath)
            add("-Djava.awt.headless=true")
            add("-Dos.name=Linux")
            add("-Djava.io.tmpdir=${context.cacheDir.absolutePath}")
            if (request.classpath.isNotBlank()) {
                add("-cp")
                add(request.classpath)
            }
            add(request.mainClass)
            addAll(request.args)
        }.toTypedArray()

        Log.i(TAG, "Invoking headless JVM for mainClass=${request.mainClass} (pojav=$usePojav, argc=${argv.size})")

        val code = if (usePojav) {
            val workerLog = File(context.cacheDir, "ore-worker-latest.log")
            runCatching {
                if (!workerLog.exists()) workerLog.createNewFile()
            }
            runCatching {
                LoggerBridge.setListener { line ->
                    if (!line.isNullOrEmpty()) {
                        synchronized(lock) {
                            if (stdoutBuf.length < MAX_HEADLESS_OUTPUT_CHARS) {
                                if (stdoutBuf.isNotEmpty()) stdoutBuf.append('\n')
                                stdoutBuf.append(line)
                            }
                        }
                    }
                }
                LoggerBridge.start(workerLog.absolutePath)
            }
            ZLBridge.setLdLibraryPath(linkerLdPaths)
            dlopenJavaRuntime(layout)
            ZLBridge.chdir(workDir.absolutePath)
            VMLauncher.launchJVM(argv)
        } else {
            nativeChdir(workDir.absolutePath)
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
            nativeLaunchJli(layout.libJli.absolutePath, argv)
        }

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
            error = if (code < 0) "JVM launch failed with internal code $code" else null,
        )
    }

    private fun dlopenJavaRuntime(layout: RuntimeLayout) {
        val preloaded = linkedSetOf<String>()
        fun tryOpen(file: File) {
            if (!file.isFile) return
            val path = file.absolutePath
            if (preloaded.add(path)) {
                ZLBridge.dlopen(path)
            }
        }

        tryOpen(layout.libJli)
        layout.libJvm?.let { tryOpen(it) }
        val coreNames = listOf(
            "libfreetype.so",
            "libverify.so",
            "libjava.so",
            "libnet.so",
            "libnio.so",
            "libawt.so",
            "libawt_headless.so",
            "libfontmanager.so",
        )
        for (name in coreNames) {
            tryOpen(File(layout.javaLibDir, name))
        }
        // Preload remaining OpenJDK shared libraries inside the JRE tree (matching Zalith2 / Pojav).
        layout.runtimeDir.walkTopDown()
            .filter { it.isFile && it.name.endsWith(".so") }
            .forEach { tryOpen(it) }
    }

    private fun ensureDefaultMobileGluesConfig(mgDir: File) {
        val cfg = File(mgDir, "config.json")
        if (cfg.isFile) return
        val defaults = """
            {
              "enableANGLE": 1,
              "enableNoError": 0,
              "enableExtGL43": 1,
              "enableExtComputeShader": 1,
              "maxGlslCacheSize": 128,
              "multidrawMode": 0,
              "angleDepthClearFixMode": 0,
              "customGLVersion": 0,
              "fsr1Setting": 0
            }
        """.trimIndent()
        runCatching { cfg.writeText(defaults) }
    }

    /**
     * Preserves existing Minecraft `options.txt` settings while ensuring Android-safe display and
     * pointer coordinates (`fullscreen:false`, `touchscreen:false`, `overrideWidth`, `overrideHeight`).
     */
    private fun normalizeMinecraftOptions(workDir: File, windowWidth: Int, windowHeight: Int) {
        val optionsFile = File(workDir, "options.txt")
        runCatching {
            val entries = LinkedHashMap<String, String>()
            if (optionsFile.isFile) {
                for (line in optionsFile.readLines()) {
                    val idx = line.indexOf(':')
                    if (idx > 0) {
                        entries[line.substring(0, idx)] = line.substring(idx + 1)
                    }
                }
            }
            entries["fullscreen"] = "false"
            entries["touchscreen"] = "false"
            entries["overrideWidth"] = windowWidth.toString()
            entries["overrideHeight"] = windowHeight.toString()
            val serialized = buildString {
                for ((k, v) in entries) {
                    append(k).append(':').append(v).append('\n')
                }
            }
            optionsFile.writeText(serialized)
        }.onFailure { err ->
            Log.w(TAG, "Failed to normalize options.txt: ${err.message}")
        }
    }

    private fun ensureResolvConf(runtimeDir: File): File {
        if (!runtimeDir.exists()) runtimeDir.mkdirs()
        val resolv = File(runtimeDir, "resolv.conf")
        if (!resolv.isFile) {
            runCatching {
                resolv.writeText("nameserver 223.5.5.5\nnameserver 1.1.1.1\nnameserver 8.8.8.8\n")
            }
        }
        return resolv
    }

    private fun applyEnv(
        baseEnv: Map<String, String>,
        extraEnv: Map<String, String>,
        nativeLibDir: String,
        lwjglClasspath: String,
        lwjglNativesDir: String,
        rendererLibPath: String,
    ) {
        val merged = linkedMapOf<String, String>()
        merged.putAll(baseEnv)
        merged.putAll(extraEnv)
        for ((k, rawVal) in merged) {
            val v = substitutePlaceholders(
                raw = rawVal,
                nativeLibDir = nativeLibDir,
                lwjglClasspath = lwjglClasspath,
                lwjglNativesDir = lwjglNativesDir,
                rendererLibPath = rendererLibPath,
            )
            runCatching { Os.setenv(k, v, true) }
        }
    }

    private fun substitutePlaceholders(
        raw: String,
        nativeLibDir: String,
        lwjglClasspath: String,
        lwjglNativesDir: String,
        rendererLibPath: String,
    ): String {
        var result = raw
        if (result.contains("\${ore_android_native_lib_dir}")) {
            result = result.replace("\${ore_android_native_lib_dir}", nativeLibDir)
        }
        if (result.contains("\${ore_android_lwjgl_jar}")) {
            result = result.replace("\${ore_android_lwjgl_jar}", lwjglClasspath)
        }
        if (result.contains("\${ore_android_lwjgl_natives_dir}")) {
            result = result.replace("\${ore_android_lwjgl_natives_dir}", lwjglNativesDir)
        }
        if (result.contains("\${ore_android_renderer_lib}")) {
            result = result.replace("\${ore_android_renderer_lib}", rendererLibPath)
        }
        return result
    }
}
