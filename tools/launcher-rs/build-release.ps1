# Builds the release exe without local folder names in it (panic locations of std and of the
# crates would otherwise carry the builder's user folder and project path).
# Usage: powershell -ExecutionPolicy Bypass -File build-release.ps1
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$maps = @(
    "--remap-path-prefix=$PSScriptRoot=src-root",
    "--remap-path-prefix=$cargoHome=cargo",
    "--remap-path-prefix=$rustupHome=rustup",
    "--remap-path-prefix=$env:USERPROFILE=home"
)
$env:RUSTFLAGS = ($maps -join ' ')
$p = Start-Process cargo -ArgumentList 'build', '--release', '-j', '4' -NoNewWindow -PassThru -Wait
if ($p.ExitCode -ne 0) { throw "cargo build failed ($($p.ExitCode))" }
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\OverflowWarning.exe dist\OverflowWarning.exe -Force
$bytes = [IO.File]::ReadAllBytes((Resolve-Path dist\OverflowWarning.exe))
$text = [Text.Encoding]::ASCII.GetString($bytes)
foreach ($needle in @($env:USERNAME, $PSScriptRoot)) {
    if ($needle -and $text.IndexOf($needle, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "dist exe still contains '$needle'" }
}
'dist\OverflowWarning.exe built (no local paths)'
