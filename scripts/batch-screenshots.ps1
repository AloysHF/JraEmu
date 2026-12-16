# Batch-render screenshots for the JRA compatibility corpus.
param(
    [Parameter(Mandatory = $true)][string]$GameDirectory,
    [string]$OutputDirectory = "docs/images",
    [int]$Frames = 90,
    [string]$Binary = "target/release/jraemu.exe"
)

if (-not (Test-Path $Binary)) {
    Write-Host "Building $Binary ..."
    cargo build --release -p jraemu --bin jraemu
}

New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null

$games = Get-ChildItem -LiteralPath $GameDirectory -Recurse -File |
    Where-Object { $_.Extension -ieq ".jra" } |
    Sort-Object FullName

$pass = 0; $fail = 0
foreach ($game in $games) {
    $title = [System.IO.Path]::GetFileNameWithoutExtension($game.Name)
    $out = Join-Path $OutputDirectory "$title.png"
    & $Binary $game.FullName --headless --frames $Frames --screenshot $out 2>$null | Out-Null
    if (Test-Path $out) {
        $pass++
        Write-Host "OK   $title"
    } else {
        $fail++
        Write-Host "FAIL $title"
    }
}
Write-Host "Done: $pass rendered, $fail failed"
