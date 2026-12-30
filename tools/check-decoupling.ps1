<#
.SYNOPSIS
    Audits OreLauncher workspace decoupling, layer boundaries, and structural standards.
.DESCRIPTION
    Enforces the rules defined in docs/engineering-standards.md and docs/architecture.md:
      1. layer-deps        : Cargo.toml dependency matrix (L0 -> L1 -> L2 -> L3 -> L4)
      2. l3-l2-imports     : ore-app-core non-bootstrap production code referencing L2 crates
      3. l4-boundary       : ore-nsh-bridge referencing forbidden L2 crates or spawning OS processes
      4. l2-http-bypass    : ore-meta-mojang bypassing ore-ports::Downloader with reqwest
      5. lib-size          : crates/*/src/lib.rs exceeding 150 lines
      6. catchall-names    : crates/*/src/** named utils/util/misc/common/helpers/helper.rs
      7. cfg-os            : #[cfg(target_os|windows|unix|...)] outside platform/ modules
      8. async-blocking-io : direct std::fs / std::process::Command / std::thread::sleep inside async fn
      9. je-be-dto         : Java-specific fields flattened on InstanceDto instead of JavaInstanceConfigDto
     10. ui-bridge-layer   : UI files outside ui/src/bridge/ directly calling runtime "ore/launcher"
     11. god-files         : Rust or UI production files exceeding 1,000 lines
     12. crate-readmes     : crates/* missing README.md

    Run without -Strict to inspect current baseline metrics; pass -Strict to fail with exit code 1
    whenever any check reports violations.
#>
param(
    [switch]$Strict,
    [string]$Check = "",
    [switch]$Details
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$cratesRoot = Join-Path $repoRoot "crates"
$uiRoot = Join-Path $repoRoot "ui"

function Should-RunCheck([string]$Name) {
    if (-not $Check) { return $true }
    return ($Name -like "*$Check*")
}

function Strip-CfgTest([string]$Content) {
    $m = [regex]::Match($Content, '(?m)^\s*#\[cfg\(test\)\]\s*$')
    if ($m.Success) {
        return $Content.Substring(0, $m.Index)
    }
    return $Content
}

function Get-CargoDeps([string]$CargoTomlPath) {
    $lines = Get-Content -Path $CargoTomlPath -Encoding UTF8
    $deps = [System.Collections.Generic.HashSet[string]]::new()
    $inDeps = $false
    foreach ($line in $lines) {
        $s = $line.Trim()
        if ($s.StartsWith("[")) {
            $inDeps = (($s -eq "[dependencies]") -or ($s.EndsWith(".dependencies]"))) -and ($s -notlike "*dev-dependencies*") -and ($s -notlike "*build-dependencies*")
            continue
        }
        if (-not $inDeps -or -not $s -or $s.StartsWith("#")) { continue }
        if ($s -match '^([a-zA-Z0-9_-]+)(?:\.workspace)?\s*=') {
            [void]$deps.Add($Matches[1])
        }
    }
    return $deps
}

$summary = @()
$totalViolations = 0

function Record-Check([string]$Id, [string]$Description, [array]$Findings) {
    $script:totalViolations += $Findings.Count
    $script:summary += [PSCustomObject]@{
        Check       = $Id
        Violations  = $Findings.Count
        Description = $Description
    }
    if ($Details -and $Findings.Count -gt 0) {
        Write-Host ""
        Write-Host "[$Id] ($($Findings.Count))" -ForegroundColor Yellow
        foreach ($f in $Findings) {
            Write-Host "  - $f"
        }
    }
}

$crateDirs = Get-ChildItem -Path $cratesRoot -Directory | Sort-Object Name
$rsFiles = Get-ChildItem -Path $cratesRoot -Recurse -File -Filter *.rs | Where-Object {
    $rel = $_.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
    $rel -match '^crates/[^/]+/src/'
} | Sort-Object FullName

# 1. layer-deps
if (Should-RunCheck "layer-deps") {
    $findings = @()
    $l0AllowedOre = @()
    $l1AllowedOre = @("ore-domain")
    $l2AllowedOre = @("ore-domain", "ore-ports", "ore-event")
    $l4AllowedOre = @("ore-app-core", "ore-domain", "ore-ports", "ore-event", "ore-input", "ore-diagnostics", "ore-gpu-renderers")
    $l4GpuAllowedOre = @("ore-domain", "ore-ports")

    foreach ($dir in $crateDirs) {
        $name = $dir.Name
        $toml = Join-Path $dir.FullName "Cargo.toml"
        if (-not (Test-Path $toml)) { continue }
        $deps = Get-CargoDeps $toml
        $oreDeps = @($deps | Where-Object { $_ -like "ore-*" } | Sort-Object)

        if ($name -eq "ore-domain") {
            foreach ($d in $oreDeps) { $findings += "$name/Cargo.toml: L0 forbids $d" }
            foreach ($bad in @("sqlx", "reqwest", "tokio", "gilrs", "rodio", "nsh-core", "nsh-gpu")) {
                if ($deps.Contains($bad)) { $findings += "$name/Cargo.toml: L0 forbids $bad" }
            }
        }
        elseif ($name -in @("ore-ports", "ore-event")) {
            foreach ($d in $oreDeps) {
                if ($l1AllowedOre -notcontains $d) { $findings += "$name/Cargo.toml: L1 forbids $d" }
            }
            foreach ($bad in @("sqlx", "reqwest", "nsh-core", "nsh-gpu")) {
                if ($deps.Contains($bad)) { $findings += "$name/Cargo.toml: L1 forbids $bad" }
            }
        }
        elseif ($name -eq "ore-app-core") {
            foreach ($bad in @("ore-nsh-bridge", "ore-gpu-renderers", "sqlx", "nsh-core", "nsh-gpu")) {
                if ($deps.Contains($bad)) { $findings += "$name/Cargo.toml: L3 forbids $bad" }
            }
        }
        elseif ($name -eq "ore-nsh-bridge") {
            foreach ($d in $oreDeps) {
                if ($l4AllowedOre -notcontains $d) { $findings += "$name/Cargo.toml: L4 forbids direct L2 dep $d" }
            }
            foreach ($bad in @("sqlx", "reqwest")) {
                if ($deps.Contains($bad)) { $findings += "$name/Cargo.toml: L4 forbids $bad" }
            }
        }
        elseif ($name -eq "ore-gpu-renderers") {
            foreach ($d in $oreDeps) {
                if ($l4GpuAllowedOre -notcontains $d) { $findings += "$name/Cargo.toml: gpu renderer crate forbids $d" }
            }
        }
        elseif ($name -eq "ore-android-sensors") {
            # Isolated Android NDK FFI leaf crate (must not depend on any ore-* crate)
            foreach ($d in $oreDeps) {
                $findings += "$name/Cargo.toml: FFI leaf crate forbids $d"
            }
        }
        else {
            # L2 capability crate
            foreach ($d in $oreDeps) {
                $allowedLeaf = ($name -eq "ore-input" -and $d -eq "ore-android-sensors")
                if (($l2AllowedOre -notcontains $d) -and (-not $allowedLeaf)) {
                    $findings += "$name/Cargo.toml: L2 forbids cross-dep $d"
                }
            }
            if ($name -ne "ore-storage-sqlite" -and $deps.Contains("sqlx")) {
                $findings += "$name/Cargo.toml: only ore-storage-sqlite may depend on sqlx"
            }
            foreach ($bad in @("nsh-core", "nsh-gpu", "nsh-engine")) {
                if ($deps.Contains($bad)) { $findings += "$name/Cargo.toml: L2 forbids $bad" }
            }
        }
    }
    Record-Check "layer-deps" "Cargo.toml layer dependency matrix" $findings
}

# 2. l3-l2-imports
if (Should-RunCheck "l3-l2-imports") {
    $findings = @()
    $l2Pattern = '\b(ore_storage_sqlite|ore_download|ore_auth|ore_meta_mojang|ore_java|ore_edition_java|ore_edition_bedrock|ore_input|ore_diagnostics|ore_audio|ore_market_modrinth|ore_market_curseforge|ore_backdrop|ore_pack_transfer)\b'
    $appCoreFiles = $rsFiles | Where-Object {
        $rel = $_.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $rel -like "crates/ore-app-core/src/*" -and $_.Name -ne "bootstrap.rs" -and $_.Name -ne "tests.rs"
    }
    foreach ($file in $appCoreFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $prod = Strip-CfgTest (Get-Content -Path $file.FullName -Raw -Encoding UTF8)
        $matched = [System.Collections.Generic.HashSet[string]]::new()
        foreach ($line in ($prod -split "`r?`n")) {
            $s = $line.Trim()
            if ($s.StartsWith("//")) { continue }
            foreach ($m in [regex]::Matches($s, $l2Pattern)) {
                [void]$matched.Add($m.Groups[1].Value)
            }
        }
        if ($matched.Count -gt 0) {
            $list = ($matched | Sort-Object) -join ", "
            $findings += "${rel}: direct L2 reference ($list)"
        }
    }
    Record-Check "l3-l2-imports" "ore-app-core non-bootstrap production code referencing L2" $findings
}

# 3. l4-boundary
if (Should-RunCheck "l4-boundary") {
    $findings = @()
    $l4Forbidden = '\b(ore_storage_sqlite|ore_download|ore_auth|ore_meta_mojang|ore_java|ore_edition_java|ore_edition_bedrock|ore_audio|ore_market_modrinth|ore_market_curseforge|ore_pack_transfer|sqlx|reqwest)\b|std::process::Command|tokio::process::Command'
    $bridgeFiles = $rsFiles | Where-Object {
        $rel = $_.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $rel -like "crates/ore-nsh-bridge/src/*" -and $_.Name -ne "test_support.rs"
    }
    foreach ($file in $bridgeFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $prod = Strip-CfgTest (Get-Content -Path $file.FullName -Raw -Encoding UTF8)
        $lines = $prod -split "`r?`n"
        for ($i = 0; $i -lt $lines.Length; $i++) {
            $s = $lines[$i].Trim()
            if ($s.StartsWith("//")) { continue }
            if ($s -match $l4Forbidden) {
                $findings += "${rel}:L$($i + 1): $s"
            }
        }
    }
    Record-Check "l4-boundary" "ore-nsh-bridge forbidden L2 / process spawn" $findings
}

# 4. l2-http-bypass
if (Should-RunCheck "l2-http-bypass") {
    $findings = @()
    $metaToml = Join-Path $cratesRoot "ore-meta-mojang/Cargo.toml"
    if (Test-Path $metaToml) {
        $deps = Get-CargoDeps $metaToml
        if ($deps.Contains("reqwest")) {
            $findings += "crates/ore-meta-mojang/Cargo.toml: depends on reqwest directly (bypassing ore-ports::Downloader)"
        }
    }
    Record-Check "l2-http-bypass" "ore-meta-mojang reqwest bypass" $findings
}

# 5. lib-size
if (Should-RunCheck "lib-size") {
    $findings = @()
    foreach ($file in ($rsFiles | Where-Object { $_.Name -eq "lib.rs" })) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $count = (Get-Content -Path $file.FullName -Encoding UTF8).Count
        if ($count -gt 150) {
            $findings += "${rel}: $count lines (> 150)"
        }
    }
    Record-Check "lib-size" "crates/*/src/lib.rs exceeding 150 lines" $findings
}

# 6. catchall-names
if (Should-RunCheck "catchall-names") {
    $findings = @()
    $badStems = @("utils", "util", "misc", "common", "helpers", "helper")
    foreach ($file in $rsFiles) {
        if ($badStems -contains $file.BaseName) {
            $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
            $findings += $rel
        }
    }
    Record-Check "catchall-names" "Catch-all Rust filenames (helpers/utils/misc/common)" $findings
}

# 7. cfg-os
if (Should-RunCheck "cfg-os") {
    $findings = @()
    foreach ($file in $rsFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        if ($rel -match '/platform/' -or $rel -match '/platform\.rs$' -or $_.Name -eq "tests.rs") { continue }
        $prod = Strip-CfgTest (Get-Content -Path $file.FullName -Raw -Encoding UTF8)
        $hitLines = @()
        $lines = $prod -split "`r?`n"
        for ($i = 0; $i -lt $lines.Length; $i++) {
            if ($lines[$i] -match '#\[cfg\(.*(target_os|windows|unix|macos|linux|android)') {
                $hitLines += ($i + 1)
            }
        }
        if ($hitLines.Count -gt 0) {
            $findings += "${rel}: $($hitLines.Count) cfg(os) attrs (L$($hitLines -join ',L'))"
        }
    }
    Record-Check "cfg-os" "OS #[cfg(...)] scattered outside platform/" $findings
}

# 8. async-blocking-io
if (Should-RunCheck "async-blocking-io") {
    $findings = @()
    foreach ($file in $rsFiles) {
        if ($file.Name -eq "tests.rs" -or $file.Name -eq "test_support.rs") { continue }
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $prod = Strip-CfgTest (Get-Content -Path $file.FullName -Raw -Encoding UTF8)
        if ($prod -notmatch '\basync\s+fn\b') { continue }

        $lines = $prod -split "`r?`n"
        $inAsync = $false
        $asyncDepth = 0
        $inSb = $false
        $sbDepth = 0
        $depth = 0
        for ($i = 0; $i -lt $lines.Length; $i++) {
            $s = $lines[$i].Trim()
            if ($s.StartsWith("//")) { continue }
            if ($s -match '\basync\s+fn\b') { $inAsync = $true; $asyncDepth = $depth }
            if ($s -match 'spawn_blocking') { $inSb = $true; $sbDepth = $depth }
            if ($inAsync -and -not $inSb -and ($s -match '\bstd::(fs|process::Command|thread::sleep)\b')) {
                $findings += "${rel}:L$($i + 1): $s"
            }
            $opens = ([regex]::Matches($lines[$i], '\{')).Count
            $closes = ([regex]::Matches($lines[$i], '\}')).Count
            $depth += ($opens - $closes)
            if ($inSb -and $depth -le $sbDepth) { $inSb = $false }
            if ($inAsync -and $depth -le $asyncDepth) { $inAsync = $false }
        }
    }
    Record-Check "async-blocking-io" "Direct std::fs/process/sleep inside async fn" $findings
}

# 9. je-be-dto
if (Should-RunCheck "je-be-dto") {
    $findings = @()
    $dtoFiles = $rsFiles | Where-Object {
        $rel = $_.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $rel -like "crates/ore-nsh-bridge/src/dto*"
    }
    foreach ($file in $dtoFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $content = Get-Content -Path $file.FullName -Raw -Encoding UTF8
        if ($content -match '(?s)pub struct InstanceDto\s*\{(.*?)\n\}') {
            $body = $Matches[1]
            foreach ($field in @("memory_max_mb", "java_override_path", "extra_jvm_args", "wrapper_command")) {
                if ($body -match "\bpub\s+$field\s*:") {
                    $findings += "${rel}: InstanceDto flattens Java field '$field'"
                }
            }
        }
    }
    Record-Check "je-be-dto" "InstanceDto top-level Java field leakage" $findings
}

# 10. ui-bridge-layer
if (Should-RunCheck "ui-bridge-layer") {
    $findings = @()
    $uiFiles = @()
    $appTsx = Join-Path $uiRoot "App.tsx"
    if (Test-Path $appTsx) { $uiFiles += Get-Item $appTsx }
    $uiFiles += Get-ChildItem -Path (Join-Path $uiRoot "src") -Recurse -File -Include *.ts, *.tsx

    foreach ($file in $uiFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        if ($rel -like "ui/src/bridge/*") { continue }
        $content = Get-Content -Path $file.FullName -Raw -Encoding UTF8
        if (-not $content) { continue }
        $matches = [regex]::Matches($content, 'import\s+(?!type\b)\{([^}]+)\}\s+from\s+"ore/launcher"')
        $valSymbols = @()
        foreach ($m in $matches) {
            foreach ($part in ($m.Groups[1].Value -split ',')) {
                $t = $part.Trim()
                if ($t -and -not $t.StartsWith("type ")) {
                    $valSymbols += $t
                }
            }
        }
        if ($valSymbols.Count -gt 0) {
            $findings += "${rel}: direct runtime import ($($valSymbols -join ', '))"
        }
    }
    Record-Check "ui-bridge-layer" "UI files outside ui/src/bridge/ calling ore/launcher directly" $findings
}

# 11. god-files
if (Should-RunCheck "god-files") {
    $findings = @()
    foreach ($file in $rsFiles) {
        if ($file.Name -eq "tests.rs") { continue }
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $count = (Get-Content -Path $file.FullName -Encoding UTF8).Count
        if ($count -gt 1000) {
            $findings += "${rel}: $count lines (> 1000)"
        }
    }
    $uiFiles = @()
    $appTsx = Join-Path $uiRoot "App.tsx"
    if (Test-Path $appTsx) { $uiFiles += Get-Item $appTsx }
    $uiFiles += Get-ChildItem -Path (Join-Path $uiRoot "src") -Recurse -File -Include *.ts, *.tsx
    foreach ($file in $uiFiles) {
        $rel = $file.FullName.Substring($repoRoot.Length + 1).Replace("\", "/")
        $count = (Get-Content -Path $file.FullName -Encoding UTF8).Count
        if ($count -gt 1000) {
            $findings += "${rel}: $count lines (> 1000)"
        }
    }
    Record-Check "god-files" "Rust/UI production files exceeding 1,000 lines" $findings
}

# 12. crate-readmes
if (Should-RunCheck "crate-readmes") {
    $findings = @()
    foreach ($dir in $crateDirs) {
        if (-not (Test-Path (Join-Path $dir.FullName "README.md"))) {
            $findings += "crates/$($dir.Name)/README.md missing"
        }
    }
    Record-Check "crate-readmes" "Workspace crates missing README.md" $findings
}

Write-Host ""
Write-Host "=== OreLauncher Decoupling Audit Summary ===" -ForegroundColor Cyan
$summary | Format-Table -AutoSize
Write-Host ("Total violations across {0} checks: {1}" -f $summary.Count, $totalViolations)

if ($Strict -and $totalViolations -gt 0) {
    Write-Error "Decoupling gate failed with $totalViolations violation(s). Run with -Details to inspect."
    exit 1
}
