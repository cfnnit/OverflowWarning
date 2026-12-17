# Builds Overflow Warning and packs release\OverflowWarning-v<version>.zip:
#   OverflowWarning.exe, dll\libGLESv2.dll, dll\libEGL.dll, README-사용법.txt, README-English.txt,
#   LICENSE-NOTICES.txt
# Usage: powershell -ExecutionPolicy Bypass -File make-release.ps1 -DllDir <folder with the built libGLESv2.dll and libEGL.dll>
#        (or set OWW_DLL_DIR instead of passing -DllDir)
param([string]$DllDir = $env:OWW_DLL_DIR)
$ErrorActionPreference = 'Stop'
if (-not $DllDir) { throw 'pass -DllDir <folder with the built libGLESv2.dll and libEGL.dll> or set OWW_DLL_DIR' }
$root = Split-Path -Parent $MyInvocation.MyCommand.Path
Set-Location $root
# Both user guides must exist before anything is built.
$guides = @(
    @{ Src = 'README-사용법.md'; Txt = 'README-사용법.txt' },
    @{ Src = 'README-English.md'; Txt = 'README-English.txt' }
)
foreach ($g in $guides) {
    if (-not (Test-Path (Join-Path $root $g.Src))) {
        throw "missing $($g.Src): the user guide that goes into the zip as $($g.Txt)"
    }
}

$version = (Select-String -Path (Join-Path $root 'Cargo.toml') -Pattern '^version\s*=\s*"([^"]+)"' |
    Select-Object -First 1).Matches[0].Groups[1].Value
Write-Host "Overflow Warning v$version"

# Always build through build-release.ps1: it remaps local paths out of the exe and checks for them.
& (Join-Path $root 'build-release.ps1')
if (-not $?) { throw 'build-release.ps1 failed' }
$exe = Join-Path $root 'dist\OverflowWarning.exe'
if (-not (Test-Path $exe)) { throw "build-release.ps1 did not produce $exe" }

$stage = Join-Path $root 'release\stage'
$zip = Join-Path $root "release\OverflowWarning-v$version.zip"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force (Join-Path $stage 'dll') | Out-Null

Copy-Item $exe $stage
# Same local-path check as build-release.ps1, on the exe that actually goes into the zip.
$text = [Text.Encoding]::ASCII.GetString([IO.File]::ReadAllBytes((Join-Path $stage 'OverflowWarning.exe')))
foreach ($needle in @($env:USERNAME, $root)) {
    if ($needle -and $text.IndexOf($needle, [StringComparison]::OrdinalIgnoreCase) -ge 0) { throw "staged exe contains '$needle'" }
}
foreach ($f in 'libGLESv2.dll', 'libEGL.dll') {
    $src = Join-Path $DllDir $f
    if (-not (Test-Path $src)) { throw "missing $src" }
    Copy-Item $src (Join-Path $stage 'dll')
}
# Each user guide has one source (README-사용법.md, README-English.md); the zip gets it as UTF-8
# (BOM) text with CRLF.
foreach ($g in $guides) {
    $guide = [System.IO.File]::ReadAllText((Join-Path $root $g.Src), [System.Text.Encoding]::UTF8)
    $guide = $guide -replace "`r?`n", "`r`n"
    [System.IO.File]::WriteAllText((Join-Path $stage $g.Txt), $guide, (New-Object System.Text.UTF8Encoding $true))
}
Copy-Item (Join-Path $root 'docs\LICENSE-NOTICES.txt') $stage

if (Test-Path $zip) { Remove-Item $zip -Force }
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem
# Entries are added one by one with '/' separators (Windows PowerShell's CreateFromDirectory writes
# '\'); UTF-8 names keep README-사용법.txt readable in Explorer.
$archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create,
    [System.Text.Encoding]::UTF8)
try {
    Get-ChildItem $stage -Recurse -File | ForEach-Object {
        $name = $_.FullName.Substring($stage.Length + 1).Replace('\', '/')
        [void][System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $_.FullName, $name,
            [System.IO.Compression.CompressionLevel]::Optimal)
    }
} finally { $archive.Dispose() }
Remove-Item $stage -Recurse -Force

$z = [System.IO.Compression.ZipFile]::OpenRead($zip)
try { $z.Entries | ForEach-Object { '{0,12:N0}  {1}' -f $_.Length, $_.FullName } } finally { $z.Dispose() }
Write-Host ("-> {0} ({1:N1} MB)" -f $zip, ((Get-Item $zip).Length / 1MB))
