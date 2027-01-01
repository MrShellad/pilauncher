<#
.SYNOPSIS
    Downloads and stages GPL-3.0-compatible Android arm64-v8a Minecraft runtime binaries
    (libpojavexec, SDL3/SDL2, MobileGlues, GL4ES, OpenAL, JNA 5.19.1, MioLibPatcher,
    and LWJGL 3.3.3 / 3.4.1) from the official ZalithLauncher 2 (GNU GPL v3.0) release
    into `platforms/android-runner/app/src/main/`.
.DESCRIPTION
    Zero upstream branding, UI, or DEX code is extracted — only the open-source native
    shared libraries (`lib/arm64-v8a/*.so`), JNA 5.19.1 bionic `libjnidispatch.so`,
    `MioLibPatcher.jar` JVM compatibility agent, and Android-patched LWJGL 3.3.3 / 3.4.1
    runtime components (`assets/app_runtime/lwjgl/**`) required to run Minecraft Java Edition
    (1.7.10 through 26.4.1 / Java 8, 17, 21, 25) inside OreLauncher's isolated `:game` process.
#>
param(
    [string]$UpstreamTag = "2.9.3",
    [switch]$Force
)

$ErrorActionPreference = "Stop"
$runnerRoot = $PSScriptRoot
$cacheDir = Join-Path $runnerRoot ".runtime-cache"
$apkName = "ZalithLauncher-$UpstreamTag-arm64-v8a.apk"
$apkPath = Join-Path $cacheDir $apkName
$apkUrl = "https://github.com/ZalithLauncher/ZalithLauncher2/releases/download/$UpstreamTag/$apkName"

New-Item -ItemType Directory -Force $cacheDir | Out-Null

if (-not (Test-Path $apkPath) -or $Force) {
    Write-Host "[android-runtime] Downloading GPL-3.0 upstream runtime archive ($apkName)..." -ForegroundColor Cyan
    & curl.exe -fL --retry 3 -o $apkPath $apkUrl
    if ($LASTEXITCODE -ne 0) {
        throw "Failed to download $apkUrl (curl exit $LASTEXITCODE)"
    }
}

$jniOut = Join-Path $runnerRoot "app\src\main\jniLibs\arm64-v8a"
$assetsOut = Join-Path $runnerRoot "app\src\main\assets"
New-Item -ItemType Directory -Force $jniOut | Out-Null
New-Item -ItemType Directory -Force $assetsOut | Out-Null

# Lean allowlist of open-source runtime shared libraries (excluding all upstream launcher-specific libs).
$requiredLibs = @(
    "libpojavexec.so",
    "libpojavexec_awt.so",
    "libawt_xawt.so",
    "libawt_headless.so",
    "libdriver_helper.so",
    "liblinkerhook.so",
    "libexithook.so",
    "libbytehook.so",
    "libc++_shared.so",
    "libSDL3.so",
    "libSDL2.so",
    "libjnidispatch.so",
    "libopenal.so",
    "libjsound.so",
    "libflite.so",
    "libflite_cmu_us_kal16.so",
    "libfliteWrapper.so",
    "libunpack200.so",
    "libmobileglues.so",
    "libspirv-cross-c-shared.so",
    "libshaderconv.so",
    "libSimpleFPEWrapper.so",
    "libgl4es_114.so",
    "libEGL_angle.so",
    "libGLESv2_angle.so"
)

Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::OpenRead($apkPath)
try {
    $copiedLibs = 0
    foreach ($lib in $requiredLibs) {
        $entryName = "lib/arm64-v8a/$lib"
        $entry = $zip.GetEntry($entryName)
        if ($null -eq $entry) {
            Write-Warning "[android-runtime] Optional/expected entry missing in upstream APK: $entryName"
            continue
        }
        $dest = Join-Path $jniOut $lib
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
        $copiedLibs++
    }

    # Prefer the newest JNA 5.19.1 bionic arm64 libjnidispatch.so required by Minecraft 26.x / OSHI.
    $jna519Entry = $zip.GetEntry("assets/runtimes/jna/5.19.1/natives/arm64-v8a/libjnidispatch.so")
    if ($null -ne $jna519Entry) {
        $jnaDest = Join-Path $jniOut "libjnidispatch.so"
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($jna519Entry, $jnaDest, $true)
        Write-Host "[android-runtime] Upgraded libjnidispatch.so -> JNA 5.19.1 bionic arm64." -ForegroundColor Cyan
    }

    # Stage MioLibPatcher.jar (GPL-3.0 JVM agent patching LWJGL hash checks & Java 25 OSHI FFM on Android).
    $patcherEntry = $zip.GetEntry("assets/components/launcher/MioLibPatcher.jar")
    if ($null -eq $patcherEntry) {
        throw "Required MioLibPatcher.jar missing in upstream APK!"
    }
    $patcherDir = Join-Path $assetsOut "app_runtime\patcher"
    New-Item -ItemType Directory -Force $patcherDir | Out-Null
    [System.IO.Compression.ZipFileExtensions]::ExtractToFile($patcherEntry, (Join-Path $patcherDir "MioLibPatcher.jar"), $true)

    $copiedAssets = 1
    foreach ($entry in $zip.Entries) {
        if ($entry.FullName.EndsWith("/")) { continue }
        $isLwjgl = $entry.FullName.StartsWith("assets/app_runtime/lwjgl/3.3.3/") -or
            $entry.FullName.StartsWith("assets/app_runtime/lwjgl/3.4.1/")
        if (-not $isLwjgl) { continue }
        $rel = $entry.FullName.Substring("assets/".Length).Replace("/", "\")
        $dest = Join-Path $assetsOut $rel
        $parent = Split-Path -Parent $dest
        if (-not (Test-Path $parent)) {
            New-Item -ItemType Directory -Force $parent | Out-Null
        }
        [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $dest, $true)
        $copiedAssets++
    }

    Write-Host "[android-runtime] Staged $copiedLibs arm64-v8a shared libraries, MioLibPatcher.jar, and $copiedAssets runtime asset files." -ForegroundColor Green
} finally {
    $zip.Dispose()
}
