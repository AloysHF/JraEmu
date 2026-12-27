<#
.SYNOPSIS
    Capture screenshots for JRA apple application packages (.jra and installed
    apple/<app> directories).

.DESCRIPTION
    Runs the jraemu headless harness for every application found under the
    selected game directory. PNG screenshots are written to
    tmp/work/batch-screenshots by default. When no binary is supplied, the
    latest release harness is built before capture.

.PARAMETER Frames
    Number of frames to run before capturing. Default: 200. Selected
    applications use capture-specific frame counts.

.PARAMETER Binary
    Path to the jra_headless executable. Default: the release build output.

.PARAMETER GameDirectory
    Directory searched recursively for .jra packages and directories that
    contain an .aif manifest.

.PARAMETER OutputDirectory
    Directory for installed application PNGs. Archive captures go in the
    packages subdirectory so they cannot displace installed captures.

.PARAMETER InstructionLimit
    Shared instruction budget for boot and a fresh budget per frame.

.PARAMETER ReportPath
    Optional JSON report with a row for every application and its capture
    result. Includes SHA-256 for archives.

.PARAMETER NoRecipes
    Use Frames and Press for all inputs, ignoring the built-in schedules.
    Installed applet dependencies remain available.

.PARAMETER Press
    Repeatable frame:key schedule applied to packages without their own
    recipe, for example 40:lsk,200:ok. Use an empty per-title recipe Press
    array to capture that title without presses.
#>

param(
    [ValidateRange(0, [int]::MaxValue)]
    [int]$Frames = 200,
    [string]$Binary = "",
    [Parameter(Mandatory)]
    [string]$GameDirectory,
    [string]$OutputDirectory = "",
    [string[]]$Press = @(),
    [long]$InstructionLimit = 20000000,
    [string]$ReportPath = "",
    [switch]$NoRecipes
)

$ErrorActionPreference = "Stop"
$repoRoot = Split-Path -Parent $PSScriptRoot

if (-not $OutputDirectory) {
    $OutputDirectory = Join-Path $repoRoot "tmp/work/batch-screenshots"
}
if (-not (Test-Path -LiteralPath $GameDirectory -PathType Container)) {
    Write-Error "Game directory not found: $GameDirectory"
    exit 1
}

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null

if (-not $Binary) {
    $Binary = Join-Path $repoRoot "target/release/jra_headless"
    if ([Environment]::OSVersion.Platform -eq [PlatformID]::Win32NT) {
        $Binary += ".exe"
    }

    Write-Host "Building the latest release harness..." -ForegroundColor Yellow
    try {
        Push-Location $repoRoot
        cargo build --release -p jraemu-tools --bin jra_headless
        if ($LASTEXITCODE -ne 0) {
            throw "Release build failed with exit code $LASTEXITCODE."
        }
    } finally {
        Pop-Location
    }
}

if (-not (Test-Path -LiteralPath $Binary -PathType Leaf)) {
    Write-Error "jra_headless binary not found: $Binary"
    exit 1
}

# Per-title bring-up recipes: the scripted key presses (frame:key) needed to
# reach a representative screen. Keys: up, down, left, right, ok, lsk, rsk,
# 0-9, star, pound. Titles not listed use the default frame count and the
# global -Press schedule. Update this table after verifying a new recipe in
# docs/Game-Compatibility.md.
$recipes = @{
    "abook"        = @{ Frames = 60;  Press = @() }
    "umbookdown"   = @{ Frames = 200; Press = @("100:rsk", "130:left", "160:left") }
    "ddz_240320"   = @{ Frames = 120; Press = @("40:lsk") }
    "zwjs_240320"  = @{
        Frames = 630
        Press = @("40:ok", "200:ok", "405:3", "460:ok", "500:ok", "560:right", "590:ok")
        Output = "zwjs_plant"
    }
    "fish_240320"  = @{ Frames = 120; Press = @() }
    "bsfb_240320"  = @{ Frames = 240; Press = @("40:lsk"); Output = "bsfb_menu" }
    "cs_240320"    = @{ Frames = 240; Press = @("40:lsk"); Output = "cs_menu" }
    "race_240320"  = @{
        Frames = 1330
        Press = @("100:rsk", "900:ok", "950:ok", "1000:ok", "1050:ok")
        Output = "race_track"
    }
    "sjb_240320"   = @{ Frames = 300; Press = @("40:lsk", "230:ok") }
    "jmfx_240320"  = @{ Frames = 200; Press = @("150:down") }
    "nkxnc_240320" = @{ Frames = 200; Press = @("150:down") }
    "mryg_240320"  = @{ Frames = 200; Press = @("150:right") }
    "tlol_240320"  = @{ Frames = 200; Press = @("150:right") }
}

# Advance past the sound prompt.
foreach ($title in @(
    "emc_240320", "fczz_240320", "fy_240320", "hb_240320", "hy_240320",
    "kxgy_240320", "ltzy_240320", "rzg_240320", "wytq_240320",
    "xbqs_240320", "xqj_240320", "xyj_240320"
)) {
    $recipes[$title] = @{ Frames = 200; Press = @("40:lsk") }
}

# Some titles finish loading the sound or touch prompt later.
foreach ($title in @(
    "god_2400320", "hybird_240320", "kxct_240320", "kxmc_240320",
    "msbflzc2_240320", "msfind", "msfkkdc_240320", "mshlddz_240320",
    "msjwt_240320", "msld_240400", "mssgws", "mstom", "msturn176"
)) {
    $recipes[$title] = @{ Frames = 320; Press = @("120:lsk") }
}
foreach ($title in @("hyxhsxy_240320", "hyxssjx_240320", "msslug")) {
    $recipes[$title] = @{ Frames = 500; Press = @("260:lsk") }
}

function Get-CaptureRecipe($Application) {
    if ($NoRecipes) { return @{} }
    if ($recipes.ContainsKey($Application.Name)) { return $recipes[$Application.Name] }
    if ($Application.Kind -ne "package") { return @{} }

    # Renamed archives may still have an unambiguous manifest.
    $zip = $null
    try {
        $zip = [System.IO.Compression.ZipFile]::OpenRead($Application.Path)
        $entries = @($zip.Entries | Where-Object Name -like "*.aif")
        if ($entries.Count -eq 1) {
            $stem = [System.IO.Path]::GetFileNameWithoutExtension($entries[0].Name)
            if ($recipes.ContainsKey($stem)) { return $recipes[$stem] }
        }
    } catch {
        # Let the harness report invalid packages alongside other failures.
        Write-Warning "Cannot inspect $($Application.Name): $_"
    } finally {
        if ($zip) { $zip.Dispose() }
    }
    return @{}
}

# Collect .jra packages and installed application directories (a directory
# holding a top-level .aif manifest).
$applications = [System.Collections.Generic.List[object]]::new()
$seenDirectories = [System.Collections.Generic.HashSet[string]]::new(
    [System.StringComparer]::OrdinalIgnoreCase
)

$packages = @(Get-ChildItem -LiteralPath $GameDirectory -Recurse -File -Filter "*.jra" |
    Sort-Object FullName)
foreach ($package in $packages) {
    $applications.Add([pscustomobject]@{
        Name = [System.IO.Path]::GetFileNameWithoutExtension($package.Name)
        Path = $package.FullName
        Kind = "package"
    })
}

$manifests = @(Get-ChildItem -LiteralPath $GameDirectory -Recurse -File -Filter "*.aif" |
    Sort-Object FullName)
foreach ($manifest in $manifests) {
    $directory = $manifest.Directory.FullName
    if (-not $seenDirectories.Add($directory)) {
        continue
    }
    # Different installations can share the same manifest filename.
    $applications.Add([pscustomobject]@{
        Name = $manifest.Directory.Name
        Path = $directory
        Kind = "directory"
    })
}

if ($packages.Count) {
    $packageOutput = Join-Path $OutputDirectory "packages"
    New-Item -ItemType Directory -Force -Path $packageOutput | Out-Null
}

$applications = @($applications | Sort-Object Name, Path)

# Mount only declared companions found in the selected installation tree.
# The guest chooses the registered applet by manifest ID.
$companions = @{ "umbookdown" = "umbook" }

if ($applications.Count -eq 0) {
    Write-Warning "No .jra packages or .aif applications found under $GameDirectory"
    exit 0
}

function Get-SafeBaseName {
    param(
        [Parameter(Mandatory)]
        [string]$BaseName
    )

    $safeName = $BaseName -replace '[<>:"/\\|?*\x00-\x1F]', '_'
    $safeName = $safeName.Trim().TrimEnd('.')
    if (-not $safeName) {
        return "unnamed"
    }
    return $safeName
}

Write-Host "Using binary: $Binary"
Write-Host "Game dir:     $GameDirectory"
Write-Host "Output dir:   $OutputDirectory"
Write-Host "Frames:       $Frames"
Write-Host "Apps:         $($applications.Count)"
Write-Host ""

$success = 0
$warned = 0
$failed = 0
$usedNames = [System.Collections.Generic.HashSet[string]]::new(
    [System.StringComparer]::OrdinalIgnoreCase
)
$captureResults = [System.Collections.Generic.List[object]]::new()
$corpusRoot = (Resolve-Path -LiteralPath $GameDirectory).Path.TrimEnd([char[]]"\/")

foreach ($application in $applications) {
    $baseName = $application.Name
    $applet = $null
    if ($application.Kind -eq "directory" -and $companions.ContainsKey($baseName)) {
        $sibling = Join-Path (Split-Path -Parent $application.Path) $companions[$baseName]
        if ($seenDirectories.Contains($sibling)) { $applet = $sibling }
    }
    $recipe = Get-CaptureRecipe $application
    $captureFrames = if ($recipe.ContainsKey("Frames")) { $recipe["Frames"] } else { $Frames }
    $capturePress = if ($recipe.ContainsKey("Press")) {
        $recipe["Press"]
    } else {
        $Press
    }
    $frameLabel = if ($captureFrames -eq 1) { "1 frame" } else { "$captureFrames frames" }

    $outputName = if ($recipe.ContainsKey("Output")) { $recipe["Output"] } else { $baseName }
    $safeName = Get-SafeBaseName $outputName
    $imageName = "$safeName.png"
    $destination = if ($application.Kind -eq "package") { $packageOutput } else { $OutputDirectory }
    $outPath = Join-Path $destination $imageName
    $duplicate = 2
    while (-not $usedNames.Add($outPath)) {
        $imageName = "$safeName-$duplicate.png"
        $outPath = Join-Path $destination $imageName
        $duplicate++
    }
    Write-Host -NoNewline "  $($application.Kind) $baseName ($frameLabel) ... "

    # The harness overwrites the PNG in place. Record the start time so a
    # stale file cannot be reported as the current result.
    $captureStarted = Get-Date

    $status = "Fail"
    $detail = "Execution failed"
    $displayUpdates = $null
    $exitCode = -1
    $pressList = @($capturePress)
    $previousErrorActionPreference = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $captureArgs = @($application.Path,
            "--frames", $captureFrames,
            "--instruction-limit", $InstructionLimit,
            "--screenshot", $outPath)
        if ($applet) { $captureArgs += @("--applet", $applet) }
        foreach ($pressSpec in $pressList) {
            $captureArgs += @("--press", $pressSpec)
        }
        $output = & $Binary @captureArgs 2>&1
        $exitCode = $LASTEXITCODE
        $diagnostics = ($output | Out-String) -replace '\x1B\[[0-?]*[ -/]*[@-~]', ''
        if ($diagnostics -match 'ran (\d+) frames, (\d+) display updates') {
            $displayUpdates = [int]$Matches[2]
        }

        $captureSucceeded = $false
        if ($exitCode -eq 0 -and (Test-Path -LiteralPath $outPath -PathType Leaf)) {
            $file = Get-Item -LiteralPath $outPath
            if ($file.LastWriteTime -ge $captureStarted.AddSeconds(-1) -and $file.Length -gt 0) {
                $captureSucceeded = $true
            }
        }

        if ($captureSucceeded) {
            $status = "Pass"
            $detail = "Captured $($file.Length) bytes"
            $success++
            Write-Host "ok ($($file.Length) bytes, updates=$displayUpdates)" -ForegroundColor Green
        } else {
            $diagnosticLines = @($diagnostics -split '\r?\n' |
                ForEach-Object { $_.Trim() } |
                Where-Object { $_ })
            if ($diagnosticLines.Count -gt 0) {
                $detail = $diagnosticLines[$diagnosticLines.Count - 1]
                $detail = $detail -replace '^\d+:\s*', ''
                $detail = $detail -replace '^Error:\s*', ''
            }
            if ($exitCode -eq 0) {
                $status = "Warn"
                $warned++
                Write-Host "warn ($detail)" -ForegroundColor Yellow
            } else {
                $failed++
                Write-Host "fail ($detail)" -ForegroundColor Red
            }
        }
    } catch {
        $detail = $_.Exception.Message
        $failed++
        Write-Host "fail ($detail)" -ForegroundColor Red
    } finally {
        $ErrorActionPreference = $previousErrorActionPreference
    }

    $captureResults.Add([pscustomobject]@{
        name = $baseName
        kind = $application.Kind
        package_sha256 = if ($ReportPath -and $application.Kind -eq "package") {
            (Get-FileHash -LiteralPath $application.Path -Algorithm SHA256).Hash.ToLowerInvariant()
        }
        path = $application.Path
        applet = $applet
        frames = $captureFrames
        instruction_limit = $InstructionLimit
        presses = @($pressList)
        exit_code = $exitCode
        display_updates = $displayUpdates
        status = $status
        detail = $detail
        screenshot = if ($status -eq "Pass") { $outPath }
    })
}

Write-Host ""
Write-Host "Done: $success rendered, $warned warnings, $failed failed"

if ($ReportPath) {
    $reportDirectory = Split-Path -Parent $ReportPath
    if ($reportDirectory) {
        New-Item -ItemType Directory -Force -Path $reportDirectory | Out-Null
    }
    [pscustomobject]@{
        generated_at = (Get-Date).ToUniversalTime().ToString("o")
        game_directory = $corpusRoot
        output_directory = $OutputDirectory
        results = $captureResults
    } | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $ReportPath -Encoding UTF8
    Write-Host "Report: $ReportPath"
}

if ($failed -gt 0) {
    exit 1
}
