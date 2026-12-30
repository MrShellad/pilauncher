<#
.SYNOPSIS
    Scans UI TSX/TS files for hardcoded CJK strings outside comments and allowlists.
.DESCRIPTION
    Used during OreLauncher's incremental i18n rollout to track per-module remaining
    hardcoded Chinese text, and with -Strict as a zero-regression CI gate once complete.
#>
param(
    [switch]$Strict,
    [string]$Filter = ""
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot
$uiRoot = Join-Path $repoRoot "ui"

# Files that intentionally hold bilingual legal documents or i18n locale definitions.
$allowlistPaths = @(
    "src/data/legalDocuments.ts"
)

# Exact string literals that are intentionally self-named in their own script (e.g. language picker).
$allowlistLiterals = @(
    "简体中文",
    '"中"'
)

$targets = @()
$appEntry = Join-Path $uiRoot "App.tsx"
if (Test-Path $appEntry) {
    $targets += Get-Item $appEntry
}
$targets += Get-ChildItem -Path (Join-Path $uiRoot "src") -Recurse -File -Include *.ts, *.tsx

$results = @()
$totalHits = 0

foreach ($file in $targets) {
    $rel = $file.FullName.Substring($uiRoot.Length + 1).Replace("\", "/")
    if ($allowlistPaths -contains $rel) {
        continue
    }
    if ($Filter -and ($rel -notlike "*$Filter*")) {
        continue
    }

    $content = Get-Content -Path $file.FullName -Raw -Encoding UTF8
    if (-not $content) { continue }

    # Strip block comments /* ... */ while preserving line breaks for accurate counts.
    $stripped = [regex]::Replace($content, '/\*[\s\S]*?\*/', {
        param($m)
        return ([regex]::Replace($m.Value, '[^\r\n]', ' '))
    })

    $lines = $stripped -split "`r?`n"
    $hitCount = 0
    for ($i = 0; $i -lt $lines.Length; $i++) {
        $line = $lines[$i]
        # Remove single-line comments // ... (avoid stripping http:// or https://).
        $codeOnly = [regex]::Replace($line, '(?<!:)//.*$', '')
        foreach ($allowed in $allowlistLiterals) {
            $codeOnly = $codeOnly.Replace($allowed, '')
        }
        if ($codeOnly -match '[\u4e00-\u9fff]') {
            $hitCount++
        }
    }

    if ($hitCount -gt 0) {
        $totalHits += $hitCount
        $results += [PSCustomObject]@{
            File  = $rel
            Lines = $hitCount
        }
    }
}

$results = @($results | Sort-Object Lines -Descending)
Write-Host ("Scanned {0} UI files: {1} files with hardcoded CJK ({2} code lines)" -f $targets.Count, $results.Count, $totalHits)
if ($results.Count -gt 0) {
    $results | Format-Table -AutoSize
}

if ($Strict -and $totalHits -gt 0) {
    Write-Error "Hardcoded CJK gate failed: $totalHits code lines remain."
    exit 1
}
