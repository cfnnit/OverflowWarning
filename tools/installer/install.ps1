# Overflow Warning (Oww) for WSA-Next - installer / uninstaller (unofficial, single-game tuning for "Path to Nowhere")
#
#   powershell -ExecutionPolicy Bypass -File install.ps1            install or update
#   powershell -ExecutionPolicy Bypass -File install.ps1 -Uninstall restore WSA's own DLLs, remove the launcher
#
# Run it from the folder it was unpacked to (it expects OverflowWarning.exe and dll\ next to it).
# What it does (and nothing else):
#   1. checks the PC: AVX2 CPU, WSA-Next installed (package 2407.40000.4.0)
#   2. stops WSA, keeps a copy of WSA's libGLESv2.dll / libEGL.dll in %LOCALAPPDATA%\Mugimido\backup
#   3. copies Oww's libGLESv2.dll / libEGL.dll into the WSA package folder and checks them
#   4. installs the launcher to %LOCALAPPDATA%\Mugimido\OverflowWarning.exe and adds desktop and Start menu
#      shortcuts "Overflow Warning" (an old "무기미도" shortcut pointing into that folder is removed)
#   5. downloads Google's platform-tools (adb) from dl.google.com if they are not there yet
#   6. writes %LOCALAPPDATA%\WSA-Next\mugimido.ini with defaults if it does not exist
# The game itself is never touched.
param([switch]$Uninstall)
$ErrorActionPreference = 'Stop'

$here      = Split-Path -Parent $MyInvocation.MyCommand.Path
$appDir    = Join-Path $env:LOCALAPPDATA 'Mugimido'
$backupDir = Join-Path $appDir 'backup'
$iniPath   = Join-Path $env:LOCALAPPDATA 'WSA-Next\mugimido.ini'
$dlls      = 'libGLESv2.dll', 'libEGL.dll'
$knownGfxstream = '27714F31B4771A375FBF98E70E9018C207229C19630A44171E073865AB512778'

function Say($text) { Write-Host $text }
function Fail($text) { Write-Host "[중단] $text" -ForegroundColor Red; exit 1 }

function Get-WsaFolder {
    $pkg = Get-AppxPackage -Name 'MicrosoftCorporationII.WindowsSubsystemForAndroid' -ErrorAction SilentlyContinue |
        Select-Object -First 1
    if (-not $pkg) { return $null }
    return [pscustomobject]@{ Folder = $pkg.InstallLocation; Version = $pkg.Version }
}

function Stop-Wsa {
    $alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe\WsaClient.exe'
    if (Get-Process WsaClient, vmmemWSA -ErrorAction SilentlyContinue) {
        Say 'WSA를 끄는 중...'
        if (Test-Path $alias) { & $alias /shutdown | Out-Null }
    }
    for ($i = 0; $i -lt 45 -and (Get-Process WsaClient, vmmemWSA -ErrorAction SilentlyContinue); $i++) { Start-Sleep 2 }
    for ($i = 0; $i -lt 30 -and (Get-Service WsaService -ErrorAction SilentlyContinue).Status -notin @('Stopped', $null); $i++) { Start-Sleep 2 }
    if (Get-Process WsaClient -ErrorAction SilentlyContinue) { Fail 'WSA가 꺼지지 않았습니다. WSA 창을 모두 닫고 다시 실행하세요.' }
    $svc = Get-Service WsaService -ErrorAction SilentlyContinue
    if ($svc -and $svc.Status -eq 'StopPending') {
        $pid0 = (Get-CimInstance Win32_Service -Filter "Name='WsaService'").ProcessId
        Fail "WSA 서비스가 멈춰 있습니다. 관리자 PowerShell에서 'taskkill /F /PID $pid0' 를 실행한 뒤 다시 시도하세요."
    }
}

function Test-Avx2 {
    Add-Type -Namespace Mugimido -Name Cpu -MemberDefinition '[DllImport("kernel32.dll")] public static extern bool IsProcessorFeaturePresent(uint feature);'
    return [Mugimido.Cpu]::IsProcessorFeaturePresent(40)  # PF_AVX2_INSTRUCTIONS_AVAILABLE
}

function New-Shortcut($path, $target) {
    $shell = New-Object -ComObject WScript.Shell
    $link  = $shell.CreateShortcut($path)
    $link.TargetPath       = $target
    $link.WorkingDirectory = Split-Path -Parent $target
    $link.Description      = 'Overflow Warning (unofficial fan-made launcher)'
    $link.IconLocation     = "$target,0"
    $link.Save()
}

$wsa = Get-WsaFolder
if (-not $wsa) { Fail 'WSA-Next가 설치되어 있지 않습니다. 먼저 https://github.com/wesmar/wsa-next 에서 설치하세요.' }
$desktopLink = Join-Path ([Environment]::GetFolderPath('Desktop')) 'Overflow Warning.lnk'
$startLink   = Join-Path ([Environment]::GetFolderPath('Programs')) 'Overflow Warning.lnk'
$oldLinks    = @((Join-Path ([Environment]::GetFolderPath('Desktop')) '무기미도.lnk'),
                 (Join-Path ([Environment]::GetFolderPath('Programs')) '무기미도.lnk'))

# Removes the shortcuts of the previous launcher name, but only when they point into our own folder.
function Remove-OldShortcuts {
    $shell = New-Object -ComObject WScript.Shell
    foreach ($l in $oldLinks) {
        if (-not (Test-Path $l)) { continue }
        $target = $shell.CreateShortcut($l).TargetPath
        if ($target -and $target.StartsWith($appDir, [StringComparison]::OrdinalIgnoreCase)) {
            Remove-Item $l -ErrorAction SilentlyContinue
            Say "이전 바로가기 삭제: $l"
        }
    }
}

if ($Uninstall) {
    Stop-Wsa
    foreach ($f in $dlls) {
        $b = Join-Path $backupDir "$f.orig"
        if (Test-Path $b) { Copy-Item $b (Join-Path $wsa.Folder $f) -Force; Say "$f 원래대로 되돌림" }
        else { Say "$f 백업이 없어 그대로 둡니다 (WSA-Next를 다시 설치하면 원래 파일로 돌아옵니다)." }
    }
    Remove-Item $desktopLink, $startLink -ErrorAction SilentlyContinue
    Remove-OldShortcuts
    Say "런처와 백업은 $appDir 에 남아 있습니다. 필요 없으면 직접 지우세요. 캐시: %LOCALAPPDATA%\WSA-Next\angle-*"
    exit 0
}

if (-not (Test-Avx2)) { Fail '이 CPU는 AVX2를 지원하지 않아 쓸 수 없습니다.' }
if ($wsa.Version -ne '2407.40000.4.0') { Fail "WSA 패키지 버전이 $($wsa.Version) 입니다. 2407.40000.4.0 (WSA-Next)만 지원합니다." }
foreach ($f in $dlls) { if (-not (Test-Path (Join-Path $here "dll\$f"))) { Fail "dll\$f 가 없습니다. 압축을 전부 풀고 실행하세요." } }
if (-not (Test-Path (Join-Path $here 'OverflowWarning.exe'))) { Fail 'OverflowWarning.exe 가 없습니다.' }

$gfx = Join-Path $wsa.Folder 'gfxstream_backend.dll'
if ((Get-FileHash $gfx).Hash -ne $knownGfxstream) {
    Say '[주의] gfxstream_backend.dll 이 알려진 WSA-Next 버전과 다릅니다. Oww의 압축 텍스처 최적화는 꺼진 채로 동작합니다.'
}

Stop-Wsa
New-Item -ItemType Directory -Force $backupDir | Out-Null
foreach ($f in $dlls) {
    $installed = Join-Path $wsa.Folder $f
    $b = Join-Path $backupDir "$f.orig"
    $isOurs = (Get-FileHash $installed).Hash -eq (Get-FileHash (Join-Path $here "dll\$f")).Hash
    if (-not (Test-Path $b) -and -not $isOurs) { Copy-Item $installed $b; Say "$f 원본 백업" }
    Copy-Item (Join-Path $here "dll\$f") $installed -Force
    if ((Get-FileHash $installed).Hash -ne (Get-FileHash (Join-Path $here "dll\$f")).Hash) { Fail "$f 복사 확인 실패" }
    Say "$f 설치됨 (Oww)"
}

New-Item -ItemType Directory -Force (Join-Path $appDir 'dll') | Out-Null
Copy-Item (Join-Path $here 'OverflowWarning.exe') $appDir -Force
foreach ($f in $dlls) { Copy-Item (Join-Path $here "dll\$f") (Join-Path $appDir "dll\$f") -Force }
$exe = Join-Path $appDir 'OverflowWarning.exe'
Remove-OldShortcuts
New-Shortcut $desktopLink $exe
New-Shortcut $startLink $exe
Say "런처 설치: $exe"

$adb = Join-Path $appDir 'platform-tools\adb.exe'
if (-not (Test-Path $adb)) {
    Say 'Google platform-tools(adb) 내려받는 중 (dl.google.com)...'
    $zip = Join-Path $env:TEMP 'platform-tools-latest-windows.zip'
    Invoke-WebRequest 'https://dl.google.com/android/repository/platform-tools-latest-windows.zip' -OutFile $zip -UseBasicParsing
    Expand-Archive $zip -DestinationPath $appDir -Force
    Remove-Item $zip -ErrorAction SilentlyContinue
}
if (-not (Test-Path $adb)) { Fail 'adb 를 준비하지 못했습니다.' }

if (-not (Test-Path $iniPath)) {
    New-Item -ItemType Directory -Force (Split-Path -Parent $iniPath) | Out-Null
    @(
        '# Overflow Warning (Oww) settings (the launcher edits this; changes apply at the next WSA start)'
        'disk_cache=1'
        'guest_astc=1'
        'astc_decoder=fork'
        'astc_threads=4'
        'texture_cache=1'
        'texture_cache_max_mb=8192'
        'texture_cache_min_pixels=1048576'
    ) | Set-Content -Path $iniPath -Encoding ASCII
    Say "설정 파일 생성: $iniPath"
}

& 'C:\Program Files\WSA-Next\WSA-Next.exe' developer-mode on 2>$null | Out-Null
Say ''
Say '설치 완료. 바탕 화면의 "Overflow Warning" 으로 시작하세요.'
