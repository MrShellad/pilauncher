<#
.SYNOPSIS
    Builds OreLauncher's Android arm64-v8a native library (libnsh.so), UI bundle, and Debug APK.
.DESCRIPTION
    1. Bundles `ui/App.tsx` via the pure-Rust `bundle-ui` tool into `app/src/main/assets/ore-ui/bundle.js`
       and copies static OreUI visual assets (`herologo`, `wallpaper/winter-parallax`).
    2. Cross-compiles `platforms/android-runner/rust-host/` to `aarch64-linux-android` using
       the local Android NDK LLVM toolchain and stages `libnsh.so` under `app/src/main/jniLibs/arm64-v8a/`.
    3. Syncs NSH 0.11's `nsh-platform-android/java` runtime sources into `app/src/main/java/`.
    4. Invokes Gradle `assembleDebug` (unless `-SkipGradle` is specified).
#>
param(
    [switch]$Release,
    [switch]$SkipUiBundle,
    [switch]$SkipRustBuild,
    [switch]$SkipGradle,
    [switch]$Offline
)

$ErrorActionPreference = "Stop"
$runnerRoot = $PSScriptRoot
$repoRoot = Split-Path -Parent (Split-Path -Parent $runnerRoot)

function Resolve-AndroidSdk {
    foreach ($candidate in @($env:ANDROID_HOME, $env:ANDROID_SDK_ROOT, "$env:LOCALAPPDATA\Android\Sdk")) {
        if ($candidate -and (Test-Path $candidate)) {
            return $candidate
        }
    }
    throw "Android SDK not found. Set ANDROID_HOME or install Android SDK under `$env:LOCALAPPDATA\Android\Sdk."
}

function Resolve-AndroidNdk([string]$SdkRoot) {
    if ($env:ANDROID_NDK_HOME -and (Test-Path $env:ANDROID_NDK_HOME)) {
        return $env:ANDROID_NDK_HOME
    }
    $ndkParent = Join-Path $SdkRoot "ndk"
    if (Test-Path $ndkParent) {
        $latest = Get-ChildItem $ndkParent -Directory | Sort-Object Name -Descending | Select-Object -First 1
        if ($latest) { return $latest.FullName }
    }
    throw "Android NDK not found under $ndkParent. Install NDK via Android SDK Manager."
}

$sdkRoot = Resolve-AndroidSdk
$ndkRoot = Resolve-AndroidNdk $sdkRoot
$ndkToolchain = Join-Path $ndkRoot "toolchains\llvm\prebuilt\windows-x86_64"
$ndkBin = Join-Path $ndkToolchain "bin"
$clang = Join-Path $ndkBin "aarch64-linux-android26-clang.cmd"
$clangxx = Join-Path $ndkBin "aarch64-linux-android26-clang++.cmd"
$llvmAr = Join-Path $ndkBin "llvm-ar.exe"
$sysroot = (Join-Path $ndkToolchain "sysroot").Replace("\", "/")
$clangIncludeDir = Get-ChildItem (Join-Path $ndkToolchain "lib\clang") -Directory -ErrorAction SilentlyContinue |
    ForEach-Object { Join-Path $_.FullName "include" } |
    Where-Object { Test-Path $_ } |
    Select-Object -First 1
$bindgenArgs = "--target=aarch64-linux-android26 --sysroot=`"$sysroot`""
if ($clangIncludeDir) {
    $bindgenArgs += " -idirafter `"$($clangIncludeDir.Replace('\', '/'))`""
}

if (-not (Test-Path $clang)) {
    throw "NDK clang wrapper not found at $clang"
}

Write-Host "[android-runner] SDK: $sdkRoot" -ForegroundColor Cyan
Write-Host "[android-runner] NDK: $ndkRoot" -ForegroundColor Cyan

# 1. Bundle OreUI TSX -> assets/ore-ui/bundle.js + static assets
$assetsOut = Join-Path $runnerRoot "app\src\main\assets\ore-ui"
if (-not $SkipUiBundle) {
    New-Item -ItemType Directory -Force $assetsOut | Out-Null
    $bundleOut = Join-Path $assetsOut "bundle.js"
    $cargoArgs = @("run", "--manifest-path", (Join-Path $repoRoot "platforms\linux-runner\Cargo.toml"), "--features", "bundle-gen", "--bin", "bundle-ui")
    if ($Offline) { $cargoArgs += "--offline" }
    $cargoArgs += @("--", $bundleOut)
    Write-Host "[android-runner] Bundling UI -> $bundleOut" -ForegroundColor Cyan
    & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $uiAssetsSrc = Join-Path $repoRoot "ui\assets"
    # NSH resolves `asset:/assets/...` relative to `<bundleDir>/assets/`, requiring `<bundleDir>/assets/assets/...`.
    $uiAssetsDst = Join-Path $assetsOut "assets\assets"
    foreach ($sub in @("herologo", "wallpaper\winter-parallax")) {
        $srcSub = Join-Path $uiAssetsSrc $sub
        $dstSub = Join-Path $uiAssetsDst $sub
        if (Test-Path $srcSub) {
            New-Item -ItemType Directory -Force $dstSub | Out-Null
            Copy-Item -Force (Join-Path $srcSub "*") $dstSub
        }
    }
    Copy-Item -Force (Join-Path $repoRoot "ui\nsh.json") (Join-Path $assetsOut "app.json")
}

# 2. Cross-compile rust-host -> jniLibs/arm64-v8a/libnsh.so
function Import-AllowedDotEnvKeys([string]$DotEnvPath) {
    if (-not (Test-Path $DotEnvPath)) { return }
    $allowed = @(
        "ORE_MSA_CLIENT_ID",
        "MICROSOFT_CLIENT_ID",
        "ORE_CURSEFORGE_API_KEY",
        "VITE_CURSEFORGE_API_KEY",
        "CURSEFORGE_API_KEY"
    )
    foreach ($rawLine in (Get-Content -Path $DotEnvPath -Encoding UTF8)) {
        $line = $rawLine.Trim()
        if (-not $line -or $line.StartsWith("#")) { continue }
        if ($line.StartsWith("export ")) { $line = $line.Substring(7).Trim() }
        $eq = $line.IndexOf("=")
        if ($eq -le 0) { continue }
        $key = $line.Substring(0, $eq).Trim()
        if ($allowed -notcontains $key) { continue }
        if (-not [string]::IsNullOrWhiteSpace([Environment]::GetEnvironmentVariable($key))) { continue }
        $val = $line.Substring($eq + 1).Trim()
        if ($val.Length -ge 2 -and $val.StartsWith("'") -and $val.EndsWith("'")) {
            $val = $val.Substring(1, $val.Length - 2).Trim()
        } elseif ($val.Length -ge 2 -and $val.StartsWith('"') -and $val.EndsWith('"')) {
            $val = $val.Substring(1, $val.Length - 2).Trim().Replace('\$', '$')
        } else {
            $hashIdx = $val.IndexOf(" #")
            if ($hashIdx -ge 0) { $val = $val.Substring(0, $hashIdx) }
            $val = $val.Trim().Replace('\$', '$')
        }
        if (-not [string]::IsNullOrWhiteSpace($val)) {
            [Environment]::SetEnvironmentVariable($key, $val, "Process")
        }
    }
}

if (-not $SkipRustBuild) {
    Import-AllowedDotEnvKeys (Join-Path $repoRoot ".env")
    $hasMsa = (-not [string]::IsNullOrWhiteSpace($env:ORE_MSA_CLIENT_ID)) -or (-not [string]::IsNullOrWhiteSpace($env:MICROSOFT_CLIENT_ID))
    $hasCf = (-not [string]::IsNullOrWhiteSpace($env:ORE_CURSEFORGE_API_KEY)) -or (-not [string]::IsNullOrWhiteSpace($env:VITE_CURSEFORGE_API_KEY)) -or (-not [string]::IsNullOrWhiteSpace($env:CURSEFORGE_API_KEY))
    Write-Host "[android-runner] Compile-time secrets: MSA=$hasMsa, CurseForge=$hasCf" -ForegroundColor Cyan

    $env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $clang
    $env:CC_aarch64_linux_android = $clang
    $env:CXX_aarch64_linux_android = $clangxx
    if (Test-Path $llvmAr) {
        $env:AR_aarch64_linux_android = $llvmAr
    }
    $env:BINDGEN_EXTRA_CLANG_ARGS_aarch64_linux_android = $bindgenArgs
    $env:ANDROID_NDK_HOME = $ndkRoot

    $rustManifest = Join-Path $runnerRoot "rust-host\Cargo.toml"
    $rustArgs = @("build", "--manifest-path", $rustManifest, "--target", "aarch64-linux-android")
    if ($Release) { $rustArgs += "--release" }
    if ($Offline) { $rustArgs += "--offline" }
    Write-Host "[android-runner] Compiling rust-host (aarch64-linux-android)..." -ForegroundColor Cyan
    & cargo @rustArgs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

    $profileDir = if ($Release) { "release" } else { "debug" }
    $builtSo = Join-Path $runnerRoot "rust-host\target\aarch64-linux-android\$profileDir\libnsh.so"
    if (-not (Test-Path $builtSo)) {
        throw "Expected compiled library not found at $builtSo"
    }
    $jniOut = Join-Path $runnerRoot "app\src\main\jniLibs\arm64-v8a"
    New-Item -ItemType Directory -Force $jniOut | Out-Null
    Copy-Item -Force $builtSo (Join-Path $jniOut "libnsh.so")
    Write-Host "[android-runner] Staged $jniOut\libnsh.so" -ForegroundColor Green

    # Compile libore_jre_exec.so directly via NDK clang++ if SDK CMake is not installed.
    $hasSdkCmake = (Get-ChildItem (Join-Path $sdkRoot "cmake") -Directory -ErrorAction SilentlyContinue).Count -gt 0
    if (-not $hasSdkCmake) {
        $cppSrc = Join-Path $runnerRoot "app\src\main\cpp\ore_jre_exec.cpp"
        $jreExecOut = Join-Path $jniOut "libore_jre_exec.so"
        Write-Host "[android-runner] Compiling libore_jre_exec.so via NDK clang++..." -ForegroundColor Cyan
        & $clangxx -std=c++17 -O2 -Wall -Wextra -Werror -shared -fPIC $cppSrc -landroid -llog -ldl -o $jreExecOut
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
        Write-Host "[android-runner] Staged $jreExecOut" -ForegroundColor Green
    }
}

# 3. Sync NSH 0.11 Java runtime sources from Cargo checkout into app/src/main/java
$nshCheckout = Get-ChildItem "$env:USERPROFILE\.cargo\git\checkouts\nsh-*\*\crates\nsh-platform-android\java" -Directory -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1
if ($nshCheckout) {
    $javaDst = Join-Path $runnerRoot "app\src\main\java"
    New-Item -ItemType Directory -Force $javaDst | Out-Null
    Copy-Item -Recurse -Force (Join-Path $nshCheckout.FullName "*") $javaDst
    Write-Host "[android-runner] Synced NSH Java sources from $($nshCheckout.FullName)" -ForegroundColor Cyan
} else {
    Write-Warning "Could not locate cached nsh-platform-android/java checkout; ensure Cargo dependencies were fetched."
}

# 3.5 Ensure GPL-3.0 Android Minecraft runtime libraries (libpojavexec, SDL3, MobileGlues, GL4ES, OpenAL, MioLibPatcher, LWJGL 3.3.3/3.4.1) are staged
$pojavLibPath = Join-Path $runnerRoot "app\src\main\jniLibs\arm64-v8a\libpojavexec.so"
$sdl3LibPath = Join-Path $runnerRoot "app\src\main\jniLibs\arm64-v8a\libSDL3.so"
$patcherJarPath = Join-Path $runnerRoot "app\src\main\assets\app_runtime\patcher\MioLibPatcher.jar"
$lwjgl341Jar = Join-Path $runnerRoot "app\src\main\assets\app_runtime\lwjgl\3.4.1\lwjgl.jar"
if (-not (Test-Path $pojavLibPath) -or -not (Test-Path $sdl3LibPath) -or -not (Test-Path $patcherJarPath) -or -not (Test-Path $lwjgl341Jar)) {
    $syncScript = Join-Path $runnerRoot "sync-android-runtime.ps1"
    if (Test-Path $syncScript) {
        Write-Host "[android-runner] Staging Android Minecraft runtime binaries (libpojavexec + SDL3 + MobileGlues + GL4ES + OpenAL + MioLibPatcher + LWJGL 3.3.3/3.4.1)..." -ForegroundColor Cyan
        & powershell -ExecutionPolicy Bypass -File $syncScript
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
}

# 4. Build Debug/Release APK via Gradle
if (-not $SkipGradle) {
    $env:ANDROID_HOME = $sdkRoot
    $env:ANDROID_SDK_ROOT = $sdkRoot
    if (-not $env:JAVA_HOME -and (Test-Path "C:\Program Files\Android\Android Studio\jbr")) {
        $env:JAVA_HOME = "C:\Program Files\Android\Android Studio\jbr"
    }
    $gradleTask = if ($Release) { "assembleRelease" } else { "assembleDebug" }
    $gradlew = Join-Path $runnerRoot "gradlew.bat"
    if (Test-Path $gradlew) {
        Push-Location $runnerRoot
        & $gradlew $gradleTask
        $code = $LASTEXITCODE
        Pop-Location
        if ($code -ne 0) { exit $code }
    } elseif (Get-Command gradle -ErrorAction SilentlyContinue) {
        Push-Location $runnerRoot
        & gradle $gradleTask
        $code = $LASTEXITCODE
        Pop-Location
        if ($code -ne 0) { exit $code }
    } else {
        $cachedGradle = Get-ChildItem "$env:USERPROFILE\.gradle\wrapper\dists\gradle-8*\*\gradle-8*\bin\gradle.bat" -File -ErrorAction SilentlyContinue |
            Sort-Object FullName -Descending |
            Select-Object -First 1
        if ($cachedGradle) {
            Write-Host "[android-runner] Using cached Gradle: $($cachedGradle.FullName)" -ForegroundColor Cyan
            Push-Location $runnerRoot
            & $cachedGradle.FullName $gradleTask
            $code = $LASTEXITCODE
            Pop-Location
            if ($code -ne 0) { exit $code }
        } else {
            Write-Warning "Neither gradlew.bat nor global/cached gradle 8.x was found. Open platforms/android-runner in Android Studio or install Gradle to run $gradleTask."
        }
    }
    $apkVariant = if ($Release) { "release" } else { "debug" }
    $apkDir = Join-Path $runnerRoot "app\build\outputs\apk\$apkVariant"
    $builtApk = Get-ChildItem $apkDir -Filter "*.apk" -File -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1
    if ($builtApk) {
        $distAndroidDir = Join-Path $repoRoot "dist\android"
        New-Item -ItemType Directory -Force $distAndroidDir | Out-Null
        $distApk = Join-Path $distAndroidDir "PiLauncher.apk"
        Copy-Item -Force $builtApk.FullName $distApk
        Write-Host "[android-runner] APK staged -> $distApk" -ForegroundColor Green
        if ($Release) {
            $testApk = Join-Path $distAndroidDir "PiLauncher-0.1.0-alpha.1-android-arm64-test.apk"
            Copy-Item -Force $builtApk.FullName $testApk
            Write-Host "[android-runner] Release test APK exported -> $testApk" -ForegroundColor Green
        }
    }
}

Write-Host "[android-runner] Build pipeline completed." -ForegroundColor Green
