# Start WSA, give ARM apps a 4-processor cpuinfo (real VM has 8 vCPUs; stock file says 2),
# raise WsaClient's priority, then start the game. Nothing in the game is modified.
# The cpuinfo mount is temporary: it disappears when WSA stops.
param([int]$Cores = 4, [switch]$Stock, [switch]$NoAudioBoost)

$adb = 'D:\GameRunner\sdk\platform-tools\adb.exe'
$s   = '127.0.0.1:58526'
$pkg = 'com.zy.wqmt.global'
$act = "$pkg/com.papegames.gamelib_unity.BaseUnityImplActivity"
$src = "D:\GameRunner\bench\cpuinfo\cpuinfo.arm64.$Cores.txt"

function Wait-Boot {
    for ($i = 0; $i -lt 60; $i++) {
        & $adb connect $s | Out-Null
        $b = ((& $adb -s $s shell getprop sys.boot_completed 2>$null) -join '').Trim()
        if ($b -eq '1') { return $true }
        Start-Sleep -Seconds 3
    }
    return $false
}

# adb connect also starts Android when it is not running (WSA-Next's relay).
if (-not (Wait-Boot)) { Write-Host 'Android did not start. Is developer mode on? (WSA-Next.exe developer-mode on)'; exit 1 }

& $adb -s $s shell am force-stop $pkg | Out-Null

if (-not $Stock) {
    if (-not (Test-Path $src)) { Write-Host "Missing $src"; exit 1 }
    $now = ((& $adb -s $s shell "grep -c processor /system/etc/cpuinfo.arm64.txt") -join '').Trim()
    if ($now -ne "$Cores") {
        & $adb -s $s root | Out-Null
        Start-Sleep -Seconds 4
        if (-not (Wait-Boot)) { Write-Host 'adb did not come back after root'; exit 1 }
        & $adb -s $s push $src /data/local/tmp/cpuinfo.arm64.$Cores.txt 2>&1 | Out-Null
        & $adb -s $s shell "chmod 644 /data/local/tmp/cpuinfo.arm64.$Cores.txt; chcon u:object_r:system_file:s0 /data/local/tmp/cpuinfo.arm64.$Cores.txt; nsenter -t 1 -m -- mount --bind /data/local/tmp/cpuinfo.arm64.$Cores.txt /system/etc/cpuinfo.arm64.txt"
        & $adb -s $s unroot | Out-Null
        Start-Sleep -Seconds 4
        Wait-Boot | Out-Null
    }
    $now = ((& $adb -s $s shell "grep -c processor /system/etc/cpuinfo.arm64.txt") -join '').Trim()
    Write-Host "ARM cpuinfo processors: $now"
}

# WsaClient priority is left alone: raising it to AboveNormal coincided with audio crackle on 2026-12-16.
# Exclude wsaclient.exe from ProBalance in Process Lasso instead.
# Get-Process WsaClient -ErrorAction SilentlyContinue | ForEach-Object { $_.PriorityClass = 'AboveNormal' }

& $adb -s $s shell am start -n $act | Out-Null
Start-Sleep -Seconds 12
$line = (& $adb -s $s shell "logcat -d | grep 'SystemInfo CPU' | tail -1") -join ''
Write-Host ($line -replace '^.*Unity\s+:\s*', 'Unity: ')

# Give the game's audio threads real-time priority so loading threads cannot push them aside.
# Wwise mixes on "NativeThread" (about 0.6 of a core, translated ARM code) at normal priority by default.
# Scheduling only: nothing in the game is changed. Applied once, right after start; lost when the game restarts.
if (-not $NoAudioBoost) {
    & $adb -s $s root | Out-Null
    Start-Sleep -Seconds 4
    if (Wait-Boot) {
        $done = ''
        for ($i = 0; $i -lt 30 -and $done -notmatch 'NativeThread'; $i++) {
            Start-Sleep -Seconds 2
            $done = (& $adb -s $s shell "p=`$(pidof $pkg); for d in /proc/`$p/task/*; do n=`$(cat `$d/comm 2>/dev/null); case `"`$n`" in NativeThread|AudioTrack) chrt -f -p `${d##*/} 2 >/dev/null 2>&1; echo `$n=`$(awk '{print `$41}' `$d/stat);; esac; done") -join ' '
        }
        Write-Host "Audio threads (1 = real-time): $done"
        & $adb -s $s unroot | Out-Null
        Start-Sleep -Seconds 4
        Wait-Boot | Out-Null
    }
}
