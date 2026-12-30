/*
 * OreLauncher Android OpenGL-to-GLES Renderer Registry & External Plugin Discovery
 *
 * License: GNU GPL v3.0-only (Copyright (c) OreLauncher Contributors)
 */
package org.orelauncher.android.runtime

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import org.orelauncher.android.bridge.BridgeProtocol
import java.io.File

/**
 * Registry of built-in OpenGL-to-GLES renderers (MobileGlues + GL4ES) and Phase 5.3 external
 * renderer plugin APK discovery (supporting OreLauncher plugin metadata as well as open-source
 * FCL / Zalith-compatible renderer plugin APKs).
 */
object RendererRegistry {
    const val RENDERER_MOBILEGLUES = "mobileglues"
    const val RENDERER_GL4ES = "gl4es"

    private const val META_ORE_RENDERER_ID = "org.orelauncher.renderer.id"
    private const val META_ORE_RENDERER_NAME = "org.orelauncher.renderer.name"
    private const val META_ORE_RENDERER_LIB = "org.orelauncher.renderer.lib"
    private const val META_ORE_RENDERER_MIN_GLES = "org.orelauncher.renderer.min_gles"
    private const val META_ORE_RENDERER_NOTES = "org.orelauncher.renderer.notes"

    // Open-source community renderer plugin metadata conventions (FCL / Pojav / Zalith ecosystem).
    private const val META_COMMUNITY_RENDERER = "renderer"
    private const val META_COMMUNITY_DES = "des"

    data class ResolvedRenderer(
        val id: String,
        val displayName: String,
        val isBuiltin: Boolean,
        val minGlesMajor: Int,
        val notes: String?,
        val defaultLibraryName: String,
        val libraryFile: File?,
        val envVars: Map<String, String>,
    ) {
        fun toDescriptor(): BridgeProtocol.RendererDescriptor = BridgeProtocol.RendererDescriptor(
            id = id,
            displayName = displayName,
            isBuiltin = isBuiltin,
            minGlesMajor = minGlesMajor,
            notes = notes,
        )
    }

    /**
     * Recommends the default built-in renderer based on the target Minecraft Java version:
     * - Minecraft `<= 1.16.x`: GL4ES (best legacy OpenGL 2.1/compatibility profile stability)
     * - Minecraft `>= 1.17`: MobileGlues (modern OpenGL 3.2–4.0+ core profile over GLES 3.2)
     */
    fun recommendRendererForMcVersion(mcVersion: String): String {
        val parts = mcVersion.trim().split('.')
        val major = parts.getOrNull(0)?.toIntOrNull() ?: 1
        val minor = parts.getOrNull(1)?.takeWhile { it.isDigit() }?.toIntOrNull() ?: 21
        return if (major == 1 && minor <= 16) RENDERER_GL4ES else RENDERER_MOBILEGLUES
    }

    fun listResolvedRenderers(context: Context): List<ResolvedRenderer> {
        val nativeLibDir = File(context.applicationInfo.nativeLibraryDir)
        val result = mutableListOf(
            ResolvedRenderer(
                id = RENDERER_MOBILEGLUES,
                displayName = "MobileGlues (GLES 3.2)",
                isBuiltin = true,
                minGlesMajor = 3,
                notes = "Recommended for Minecraft 1.17–1.21+ and modern shaders",
                defaultLibraryName = "libmobileglues.so",
                libraryFile = findFirstExisting(
                    File(nativeLibDir, "libmobileglues.so"),
                    File(context.filesDir, "renderers/libmobileglues.so"),
                ),
                envVars = mapOf(
                    "MG_DIR_PATH" to File(context.filesDir, "mobileglues").absolutePath,
                    "LIBGL_ES" to "3",
                ),
            ),
            ResolvedRenderer(
                id = RENDERER_GL4ES,
                displayName = "GL4ES (Legacy OpenGL)",
                isBuiltin = true,
                minGlesMajor = 2,
                notes = "Compatibility fallback for Minecraft 1.7.10–1.16.5",
                defaultLibraryName = "libgl4es_114.so",
                libraryFile = findFirstExisting(
                    File(nativeLibDir, "libgl4es_114.so"),
                    File(nativeLibDir, "libgl4es.so"),
                    File(context.filesDir, "renderers/libgl4es_114.so"),
                ),
                envVars = mapOf(
                    "LIBGL_MIPMAP" to "3",
                    "LIBGL_NORMALIZE" to "1",
                    "LIBGL_NOINTOVLHACK" to "1",
                    "LIBGL_NOERROR" to "1",
                ),
            ),
        )

        result.addAll(discoverExternalPluginRenderers(context))
        return result
    }

    fun listRenderers(context: Context): List<BridgeProtocol.RendererDescriptor> =
        listResolvedRenderers(context).map { it.toDescriptor() }

    fun resolveRenderer(context: Context, requestedId: String): ResolvedRenderer {
        val all = listResolvedRenderers(context)
        return all.firstOrNull { it.id.equals(requestedId, ignoreCase = true) }
            ?: all.first()
    }

    /**
     * Scans installed Android packages for compatible external renderer plugins (e.g. Zink/Turnip
     * or custom MobileGlues builds packaged as standalone plugin APKs).
     */
    private fun discoverExternalPluginRenderers(context: Context): List<ResolvedRenderer> {
        val pm = context.packageManager
        val apps = runCatching {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                pm.getInstalledApplications(
                    PackageManager.ApplicationInfoFlags.of(PackageManager.GET_META_DATA.toLong()),
                )
            } else {
                @Suppress("DEPRECATION")
                pm.getInstalledApplications(PackageManager.GET_META_DATA)
            }
        }.getOrDefault(emptyList())

        val plugins = mutableListOf<ResolvedRenderer>()
        for (app in apps) {
            val meta = app.metaData ?: continue
            val nativeDir = app.nativeLibraryDir?.let { File(it) } ?: continue

            val oreId = meta.getString(META_ORE_RENDERER_ID)?.trim()
            if (!oreId.isNullOrEmpty()) {
                val libName = meta.getString(META_ORE_RENDERER_LIB)?.trim().orEmpty()
                if (libName.isNotEmpty()) {
                    val soFile = File(nativeDir, libName)
                    if (soFile.isFile) {
                        plugins.add(
                            ResolvedRenderer(
                                id = "plugin:$oreId",
                                displayName = meta.getString(META_ORE_RENDERER_NAME)
                                    ?.takeIf { it.isNotBlank() }
                                    ?: "$oreId (Plugin)",
                                isBuiltin = false,
                                minGlesMajor = meta.getInt(META_ORE_RENDERER_MIN_GLES, 3),
                                notes = meta.getString(META_ORE_RENDERER_NOTES)
                                    ?: "External renderer plugin (${app.packageName})",
                                defaultLibraryName = libName,
                                libraryFile = soFile,
                                envVars = mapOf("ORE_PLUGIN_NATIVE_DIR" to nativeDir.absolutePath),
                            ),
                        )
                    }
                }
                continue
            }

            // Community FCL / Zalith renderer plugin metadata format: `renderer = "Name:libgl.so:libegl.so"`
            val communitySpec = meta.getString(META_COMMUNITY_RENDERER)?.trim()
            if (!communitySpec.isNullOrEmpty() && communitySpec.contains(':')) {
                val segments = communitySpec.split(':')
                val displayName = segments.getOrNull(0)?.trim().orEmpty()
                val glLib = segments.getOrNull(1)?.trim().orEmpty()
                if (displayName.isNotEmpty() && glLib.isNotEmpty()) {
                    val soFile = File(nativeDir, glLib)
                    if (soFile.isFile) {
                        plugins.add(
                            ResolvedRenderer(
                                id = "plugin:${app.packageName}",
                                displayName = "$displayName (Plugin)",
                                isBuiltin = false,
                                minGlesMajor = 3,
                                notes = meta.getString(META_COMMUNITY_DES)
                                    ?: "External plugin APK (${app.packageName})",
                                defaultLibraryName = glLib,
                                libraryFile = soFile,
                                envVars = mapOf(
                                    "ORE_PLUGIN_NATIVE_DIR" to nativeDir.absolutePath,
                                    "POJAV_RENDERER" to displayName,
                                ),
                            ),
                        )
                    }
                }
            }
        }
        return plugins
    }

    private fun findFirstExisting(vararg files: File): File? = files.firstOrNull { it.isFile }
}
