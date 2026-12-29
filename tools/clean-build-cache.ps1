<#
.SYNOPSIS
    Cleans expired/stale historical Cargo build cache artifacts for OreLauncher
    without invalidating active incremental compilation caches.

.DESCRIPTION
    1. Desktop runner (`platforms\desktop-runner\target\<profile>`):
       Uses `cargo build --message-format=json` to discover the exact active
       artifact hash set, then removes obsolete historical hashes from `deps/`,
       `build/`, and `.fingerprint/`, plus superseded crate directories from
       `incremental/` (keeping the newest directory per crate).
    2. Root workspace (`target\<profile>`):
       - By default, performs a fast, safe historical sweep without triggering a
         workspace compile: removes superseded `incremental/` crate directories
         and obsolete hashed test/binary `.exe`/`.pdb`/`.d` artifacts in `deps/`.
       - With `-WorkspaceExact`, also queries Cargo's active build + check graphs
         for the root workspace to prune obsolete `.rlib`/`.rmeta`/`build`/`.fingerprint`
         artifacts in `target\<profile>`.

.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\clean-build-cache.ps1 -DryRun
.EXAMPLE
    powershell -NoProfile -ExecutionPolicy Bypass -File tools\clean-build-cache.ps1 -WorkspaceExact
#>
[CmdletBinding()]
param(
    [ValidateSet('debug', 'release')]
    [string]$Profile = 'debug',

    [int]$KeepIncrementalPerCrate = 1,

    [int]$KeepWorkspaceIncrementalPerCrate = 2,

    [switch]$OnlyIfChanged,

    [switch]$SkipWorkspace,

    [switch]$WorkspaceExact,

    [switch]$DryRun
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$DesktopManifest = Join-Path $RepoRoot 'platforms\desktop-runner\Cargo.toml'
$DesktopTargetDir = Join-Path $RepoRoot 'platforms\desktop-runner\target'
$WorkspaceManifest = Join-Path $RepoRoot 'Cargo.toml'
$WorkspaceTargetDir = Join-Path $RepoRoot 'target'

function Format-ByteSize {
    param([long]$Bytes)
    if ($Bytes -ge 1GB) { return '{0:N2} GB' -f ($Bytes / 1GB) }
    if ($Bytes -ge 1MB) { return '{0:N1} MB' -f ($Bytes / 1MB) }
    if ($Bytes -ge 1KB) { return '{0:N1} KB' -f ($Bytes / 1KB) }
    return "$Bytes B"
}

function Get-DirectorySize {
    param([string]$Path)
    $total = 0L
    try {
        $enum = [System.IO.Directory]::EnumerateFiles($Path, '*', [System.IO.SearchOption]::AllDirectories)
        foreach ($file in $enum) {
            try {
                $total += ([System.IO.FileInfo]::new($file)).Length
            } catch {
                # Ignore transient/inaccessible files while sizing.
            }
        }
    } catch {
        # Fallback if directory vanished or is partially inaccessible.
    }
    return $total
}

function Remove-PathSafely {
    param(
        [string]$Path,
        [bool]$IsDirectory,
        [switch]$DryRun
    )
    if ($DryRun) { return $true }
    try {
        if ($IsDirectory) {
            [System.IO.Directory]::Delete($Path, $true)
        } else {
            [System.IO.File]::Delete($Path)
        }
        return $true
    } catch {
        try {
            Remove-Item -LiteralPath $Path -Recurse:$IsDirectory -Force -ErrorAction Stop
            return $true
        } catch {
            Write-Warning "[OreLauncher] Skipped locked cache entry: $Path"
            return $false
        }
    }
}

function Get-PackageNameFromId {
    param([string]$PackageId)
    if ($PackageId -match '#([^@#]+)@') {
        return $Matches[1]
    }
    if ($PackageId -match '/([^/#]+)#[^@]+$') {
        return $Matches[1]
    }
    return $null
}

function Get-IncrementalLatestTick {
    param([System.IO.DirectoryInfo]$Dir)
    $maxTick = $Dir.LastWriteTimeUtc.Ticks
    try {
        foreach ($entry in [System.IO.Directory]::EnumerateFileSystemEntries($Dir.FullName)) {
            $t = [System.IO.File]::GetLastWriteTimeUtc($entry).Ticks
            if ($t -gt $maxTick) { $maxTick = $t }
        }
    } catch {
        # Ignore transient access errors.
    }
    return $maxTick
}

function Clean-IncrementalDir {
    param(
        [string]$ProfileDir,
        [int]$KeepPerCrate,
        [switch]$DryRun
    )
    $stats = @{ Items = 0; Bytes = 0L }
    $incDir = Join-Path $ProfileDir 'incremental'
    if (-not (Test-Path -LiteralPath $incDir)) { return $stats }

    $groups = @{}
    foreach ($dir in [System.IO.DirectoryInfo]::new($incDir).GetDirectories()) {
        if ($dir.Name -match '^(.+)-[0-9a-z]+$') {
            $crate = $Matches[1]
            if (-not $groups.ContainsKey($crate)) {
                $groups[$crate] = New-Object System.Collections.Generic.List[object]
            }
            $groups[$crate].Add([PSCustomObject]@{
                Dir  = $dir
                Tick = Get-IncrementalLatestTick -Dir $dir
            })
        }
    }

    foreach ($crate in $groups.Keys) {
        $entries = $groups[$crate]
        if ($entries.Count -le $KeepPerCrate) { continue }
        $sorted = $entries | Sort-Object -Property Tick -Descending
        for ($i = $KeepPerCrate; $i -lt $sorted.Count; $i++) {
            $targetDir = $sorted[$i].Dir
            $sz = Get-DirectorySize -Path $targetDir.FullName
            if (Remove-PathSafely -Path $targetDir.FullName -IsDirectory $true -DryRun:$DryRun) {
                $stats.Items++
                $stats.Bytes += $sz
            }
        }
    }

    return $stats
}

function Collect-ActiveHashesFromCargo {
    param(
        [string]$ManifestPath,
        [string[]]$CargoArgs,
        [System.Collections.Generic.HashSet[string]]$ActiveHashes,
        [System.Collections.Generic.HashSet[string]]$ActiveBinKeys
    )
    $allArgs = @($CargoArgs) + @('--manifest-path', $ManifestPath, '--message-format=json')
    $prevErrorAction = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $lines = & cargo @allArgs 2>$null
        $exitCode = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevErrorAction
    }

    if ($exitCode -ne 0) {
        return $false
    }

    foreach ($line in $lines) {
        if ([string]::IsNullOrEmpty($line) -or -not $line.StartsWith('{')) { continue }
        try {
            $obj = $line | ConvertFrom-Json
        } catch {
            continue
        }

        if ($obj.reason -eq 'compiler-artifact') {
            if ($null -ne $obj.filenames) {
                foreach ($f in $obj.filenames) {
                    if ($f -match '-([0-9a-f]{16})(?:[.\\]|$)') {
                        [void]$ActiveHashes.Add($Matches[1].ToLowerInvariant())
                    }
                }
            }
            if ($null -ne $obj.target -and $null -ne $obj.target.kind) {
                $kinds = @($obj.target.kind)
                if (($kinds -contains 'bin') -or ($kinds -contains 'example')) {
                    $pkgName = Get-PackageNameFromId -PackageId $obj.package_id
                    if (-not [string]::IsNullOrEmpty($pkgName)) {
                        $prefix = if ($kinds -contains 'bin') { 'bin' } else { 'example' }
                        [void]$ActiveBinKeys.Add("$pkgName|$prefix-$($obj.target.name)")
                    }
                }
            }
        } elseif ($obj.reason -eq 'build-script-executed') {
            if ($null -ne $obj.out_dir -and $obj.out_dir -match '-([0-9a-f]{16})[\\/]out$') {
                [void]$ActiveHashes.Add($Matches[1].ToLowerInvariant())
            }
        }
    }

    return $true
}

function Clean-ExactTargetCache {
    param(
        [string]$ManifestPath,
        [string]$TargetDir,
        [string]$Profile,
        [int]$KeepPerCrate,
        [bool]$IncludeWorkspaceTestsAndCheck,
        [switch]$DryRun
    )
    $stats = @{ Items = 0; Bytes = 0L; Skipped = $false }
    $profileDir = Join-Path $TargetDir $Profile
    if (-not (Test-Path -LiteralPath $profileDir)) { return $stats }

    $activeHashes = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    $activeBinKeys = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)

    $profileFlag = @()
    if ($Profile -eq 'release') { $profileFlag = @('--release') }

    if ($IncludeWorkspaceTestsAndCheck) {
        $okBuild = Collect-ActiveHashesFromCargo -ManifestPath $ManifestPath -CargoArgs (@('build', '--workspace', '--tests') + $profileFlag) -ActiveHashes $activeHashes -ActiveBinKeys $activeBinKeys
        $okCheck = Collect-ActiveHashesFromCargo -ManifestPath $ManifestPath -CargoArgs (@('check', '--workspace', '--tests') + $profileFlag) -ActiveHashes $activeHashes -ActiveBinKeys $activeBinKeys
        if (-not $okBuild -or -not $okCheck) {
            Write-Warning "[OreLauncher] Cargo metadata query failed for $ManifestPath; skipping exact cache clean."
            $stats.Skipped = $true
            return $stats
        }
    } else {
        $okBuild = Collect-ActiveHashesFromCargo -ManifestPath $ManifestPath -CargoArgs (@('build') + $profileFlag) -ActiveHashes $activeHashes -ActiveBinKeys $activeBinKeys
        if (-not $okBuild) {
            Write-Warning "[OreLauncher] Cargo metadata query failed for $ManifestPath; skipping exact cache clean."
            $stats.Skipped = $true
            return $stats
        }
    }

    # Safety guard: refuse to prune if Cargo returned unexpectedly few hashes.
    if ($activeHashes.Count -lt 10) {
        Write-Warning "[OreLauncher] Active hash set too small ($($activeHashes.Count)); skipping prune for safety."
        $stats.Skipped = $true
        return $stats
    }

    # Preserve newest fingerprint hash for unhashed bin/example targets.
    $fpDir = Join-Path $profileDir '.fingerprint'
    if ((Test-Path -LiteralPath $fpDir) -and $activeBinKeys.Count -gt 0) {
        $fpRoot = [System.IO.DirectoryInfo]::new($fpDir)
        foreach ($binKey in $activeBinKeys) {
            $parts = $binKey.Split('|', 2)
            $pkgName = $parts[0]
            $markerFile = $parts[1]
            $bestHash = $null
            $bestTick = -1L
            foreach ($dir in $fpRoot.GetDirectories("$pkgName-*")) {
                if ($dir.Name -match "^$([regex]::Escape($pkgName))-([0-9a-f]{16})$") {
                    $hash = $Matches[1].ToLowerInvariant()
                    $markerPath = Join-Path $dir.FullName $markerFile
                    if ([System.IO.File]::Exists($markerPath)) {
                        $tick = [System.IO.File]::GetLastWriteTimeUtc($markerPath).Ticks
                        if ($tick -gt $bestTick) {
                            $bestTick = $tick
                            $bestHash = $hash
                        }
                    }
                }
            }
            if ($null -ne $bestHash) {
                [void]$activeHashes.Add($bestHash)
            }
        }
    }

    # 1. Clean obsolete hashed files in deps/
    $depsDir = Join-Path $profileDir 'deps'
    if (Test-Path -LiteralPath $depsDir) {
        foreach ($file in [System.IO.DirectoryInfo]::new($depsDir).GetFiles()) {
            if ($file.Name -match '-([0-9a-f]{16})(?:\.[^.]+)+$') {
                $hash = $Matches[1].ToLowerInvariant()
                if (-not $activeHashes.Contains($hash)) {
                    $len = $file.Length
                    if (Remove-PathSafely -Path $file.FullName -IsDirectory $false -DryRun:$DryRun) {
                        $stats.Items++
                        $stats.Bytes += $len
                    }
                }
            }
        }
    }

    # 2. Clean obsolete hashed directories in build/
    $buildDir = Join-Path $profileDir 'build'
    if (Test-Path -LiteralPath $buildDir) {
        foreach ($dir in [System.IO.DirectoryInfo]::new($buildDir).GetDirectories()) {
            if ($dir.Name -match '-([0-9a-f]{16})$') {
                $hash = $Matches[1].ToLowerInvariant()
                if (-not $activeHashes.Contains($hash)) {
                    $sz = Get-DirectorySize -Path $dir.FullName
                    if (Remove-PathSafely -Path $dir.FullName -IsDirectory $true -DryRun:$DryRun) {
                        $stats.Items++
                        $stats.Bytes += $sz
                    }
                }
            }
        }
    }

    # 3. Clean obsolete hashed directories in .fingerprint/
    if (Test-Path -LiteralPath $fpDir) {
        foreach ($dir in [System.IO.DirectoryInfo]::new($fpDir).GetDirectories()) {
            if ($dir.Name -match '-([0-9a-f]{16})$') {
                $hash = $Matches[1].ToLowerInvariant()
                if (-not $activeHashes.Contains($hash)) {
                    $sz = Get-DirectorySize -Path $dir.FullName
                    if (Remove-PathSafely -Path $dir.FullName -IsDirectory $true -DryRun:$DryRun) {
                        $stats.Items++
                        $stats.Bytes += $sz
                    }
                }
            }
        }
    }

    # 4. Clean superseded crate directories in incremental/
    $incStats = Clean-IncrementalDir -ProfileDir $profileDir -KeepPerCrate $KeepPerCrate -DryRun:$DryRun
    $stats.Items += $incStats.Items
    $stats.Bytes += $incStats.Bytes

    return $stats
}

function Clean-WorkspaceSafeHistoricalCache {
    param(
        [string]$TargetDir,
        [string]$Profile,
        [int]$KeepPerCrate,
        [switch]$DryRun
    )
    $stats = @{ Items = 0; Bytes = 0L }
    $profileDir = Join-Path $TargetDir $Profile
    if (-not (Test-Path -LiteralPath $profileDir)) { return $stats }

    # 1. Remove superseded incremental/ crate directories (keeps newest per crate).
    $incStats = Clean-IncrementalDir -ProfileDir $profileDir -KeepPerCrate $KeepPerCrate -DryRun:$DryRun
    $stats.Items += $incStats.Items
    $stats.Bytes += $incStats.Bytes

    # 2. Remove obsolete hashed test/binary executables & PDBs in deps/
    #    (keeps newest hash per target name, plus any sibling built within 10 min).
    $depsDir = Join-Path $profileDir 'deps'
    if (Test-Path -LiteralPath $depsDir) {
        $depsInfo = [System.IO.DirectoryInfo]::new($depsDir)
        $exeGroups = @{}
        foreach ($exe in $depsInfo.GetFiles('*.exe')) {
            if ($exe.Name -match '^(.+)-([0-9a-f]{16})\.exe$') {
                $targetName = $Matches[1]
                $hash = $Matches[2].ToLowerInvariant()
                if (-not $exeGroups.ContainsKey($targetName)) {
                    $exeGroups[$targetName] = New-Object System.Collections.Generic.List[object]
                }
                $exeGroups[$targetName].Add([PSCustomObject]@{
                    Stem = "$targetName-$hash"
                    Time = $exe.LastWriteTimeUtc
                })
            }
        }

        foreach ($targetName in $exeGroups.Keys) {
            $entries = $exeGroups[$targetName]
            if ($entries.Count -le 1) { continue }
            $sorted = $entries | Sort-Object -Property Time -Descending
            $newestTime = $sorted[0].Time
            for ($i = 1; $i -lt $sorted.Count; $i++) {
                if (($newestTime - $sorted[$i].Time).TotalMinutes -gt 10) {
                    $stem = $sorted[$i].Stem
                    foreach ($artifact in $depsInfo.GetFiles("$stem.*")) {
                        $len = $artifact.Length
                        if (Remove-PathSafely -Path $artifact.FullName -IsDirectory $false -DryRun:$DryRun) {
                            $stats.Items++
                            $stats.Bytes += $len
                        }
                    }
                }
            }
        }
    }

    return $stats
}

$totalItems = 0
$totalBytes = 0L
$details = New-Object System.Collections.Generic.List[string]

# --- 1. Desktop runner target ---
$desktopExe = Join-Path $DesktopTargetDir "$Profile\orelauncher-desktop.exe"
$stampFile = Join-Path $DesktopTargetDir ".ore-cache-clean-$Profile.stamp"
$runDesktopClean = $true

if ($OnlyIfChanged -and (Test-Path -LiteralPath $desktopExe) -and (Test-Path -LiteralPath $stampFile)) {
    $currentTick = ([System.IO.File]::GetLastWriteTimeUtc($desktopExe)).Ticks.ToString()
    $savedTick = (Get-Content -LiteralPath $stampFile -Raw -ErrorAction SilentlyContinue)
    if ($null -ne $savedTick -and $savedTick.Trim() -eq $currentTick) {
        $runDesktopClean = $false
    }
}

if ($runDesktopClean -and (Test-Path -LiteralPath $DesktopManifest) -and (Test-Path -LiteralPath (Join-Path $DesktopTargetDir $Profile))) {
    $dStats = Clean-ExactTargetCache `
        -ManifestPath $DesktopManifest `
        -TargetDir $DesktopTargetDir `
        -Profile $Profile `
        -KeepPerCrate $KeepIncrementalPerCrate `
        -IncludeWorkspaceTestsAndCheck $false `
        -DryRun:$DryRun

    if ($dStats.Items -gt 0) {
        $totalItems += $dStats.Items
        $totalBytes += $dStats.Bytes
        $details.Add("desktop-runner: $(Format-ByteSize $dStats.Bytes)")
    }

    if (-not $DryRun -and -not $dStats.Skipped -and (Test-Path -LiteralPath $desktopExe)) {
        $tickNow = ([System.IO.File]::GetLastWriteTimeUtc($desktopExe)).Ticks.ToString()
        Set-Content -LiteralPath $stampFile -Value $tickNow -Encoding ASCII -NoNewline
    }
}

# --- 2. Root workspace target ---
if (-not $SkipWorkspace -and (Test-Path -LiteralPath (Join-Path $WorkspaceTargetDir $Profile))) {
    if ($WorkspaceExact) {
        $wStats = Clean-ExactTargetCache `
            -ManifestPath $WorkspaceManifest `
            -TargetDir $WorkspaceTargetDir `
            -Profile $Profile `
            -KeepPerCrate $KeepWorkspaceIncrementalPerCrate `
            -IncludeWorkspaceTestsAndCheck $true `
            -DryRun:$DryRun
    } else {
        $wStats = Clean-WorkspaceSafeHistoricalCache `
            -TargetDir $WorkspaceTargetDir `
            -Profile $Profile `
            -KeepPerCrate $KeepWorkspaceIncrementalPerCrate `
            -DryRun:$DryRun
    }

    if ($wStats.Items -gt 0) {
        $totalItems += $wStats.Items
        $totalBytes += $wStats.Bytes
        $details.Add("workspace: $(Format-ByteSize $wStats.Bytes)")
    }
}

$prefix = if ($DryRun) { '[OreLauncher] [DryRun]' } else { '[OreLauncher]' }
if ($totalItems -gt 0) {
    $detailText = $details -join ', '
    Write-Output "$prefix Cleaned $totalItems expired build cache entries, freed $(Format-ByteSize $totalBytes) ($detailText)."
} elseif (-not $OnlyIfChanged -or $DryRun) {
    Write-Output "$prefix Build cache is already clean."
}
