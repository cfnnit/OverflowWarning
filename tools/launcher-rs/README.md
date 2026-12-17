# Overflow Warning (Rust launcher)

**Overflow Warning** is a small Windows launcher for Path to Nowhere (무기미도) on WSA-Next. The name
comes from a line about the program in the game's story. The project's own parts (the ANGLE DLLs and
the custom graphics module) are called **Oww** in the UI. WSA-Next's original files are called
**WSA-Next** (for example "그래픽: Oww 적용됨" / "그래픽: WSA-Next 원본"). Internal data paths and file names
are unchanged (`%LOCALAPPDATA%\Mugimido`, `mugimido.ini`, `launcher.json`), so the DLL contract and the
installer layout still hold. It is a Rust port (eframe/egui, glow renderer) of the C# WinForms launcher in `D:\GameRunner\launcher`. It
does the same things with a new look and needs no .NET runtime. The contract with the graphics DLL
(`mugimido.ini` keys and data folders) is in `..\launcher\SPEC.md`.

- Source: `src\` (`main.rs`, `app.rs` UI, `theme.rs` colors/widgets, `wsa.rs` WSA control and
  status, `proc.rs` process runner, `paths.rs`, `ini.rs`, `settings.rs`, `update.rs`)
- Build: `cargo build --release -j 2` -> `target\release\OverflowWarning.exe` (single exe, ~6 MB, copied to
  `dist\OverflowWarning.exe`). `build.rs` (winresource) embeds `assets\app.ico` and the version
  info (FileDescription / ProductName "Overflow Warning"). The window and taskbar icon is
  `assets\app-256.png` (`include_bytes!`). The icon images were made from the user's picture
  (`assets\icon-source.webp`).
- Unit tests: `cargo test` (ini editing, version and `WSA-Next.exe check` parsing, cpuinfo text).
  `cargo test -- --ignored --nocapture live` runs the real update check (read-only).

## Disclaimer / 면책

- \* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
- \* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.

In English: all game images and resources are copyright AISNO Games. This program is a
non-commercial fan-made tool and has no connection with the official service.

The launcher bundles no game art and no fonts. The background picture is loaded at runtime from the
user's own file, and Malgun Gothic is loaded from `C:\Windows\Fonts`, with egui's own fonts as the
fallback.

## Feedback

Feedback goes to the Discord server <https://discord.gg/H3dVYcMAyx>. The Discord icon in the bottom-left
corner of the main window opens it in the browser. The link is the `DISCORD_INVITE` constant in
`src\app.rs`.

## First-run setup (처음 설정)

At start-up the launcher checks the PC in the background without contacting Android. When a step
is missing, it opens a checklist view in the same theme. "← 나중에 하기" returns to the main view,
and 고급 설정 › 런처 › "설정 다시 확인" opens the checklist again. Every action re-checks when it
finishes, and so does "다시 확인".

| Step | Done when | Action |
|---|---|---|
| 이 PC에 설치 (only when running elsewhere) | the running exe is `%LOCALAPPDATA%\Mugimido\OverflowWarning.exe` | copies the exe and the bundled `dll\` there, creates "Overflow Warning" desktop and Start menu shortcuts (a temporary PowerShell script using WScript.Shell, exe icon), clears the Oww DLL folder setting, starts the installed copy and closes |
| WSA-Next 설치 | Get-AppxPackage finds the package and `WSA-Next.exe` exists | "WSA-Next 받기" opens https://github.com/wesmar/wsa-next/releases/latest |
| 개발자 모드 (adb) | `WSA-Next.exe developer-mode` ends with "on" | `WSA-Next.exe developer-mode on` |
| adb 도구 | `adb.exe` found (installed or fallback path) | downloads Google's platform-tools zip (ureq, progress bar) and extracts only `platform-tools/` entries into `%LOCALAPPDATA%\Mugimido` |
| Google Play 기기 등록 | the user ticks "완료했어요" (`PlayRegistered` in launcher.json) | `WSA-Next.exe register` |
| 무기미도 설치 | `adb shell pm list packages com.zy.wqmt.global` (only while WSA runs, only on a button press); remembered as `GameInstalledSeen` | "WSA 켜고 확인", "Play 스토어에서 설치" (`am start -a android.intent.action.VIEW -d market://details?id=...`) |
| Oww 그래픽 모듈 | installed libGLESv2/libEGL equal the Oww DLL folder's | "Oww 설치" (same confirmations as 관리) |
| AVX2 | `IsProcessorFeaturePresent(40)` | none; without AVX2 a warning says Oww cannot be used |

## Elevation for Oww 설치 / 복원

WSA-Next's default folder is under `C:\Program Files`. If the WSA folder is not writable (a test
file cannot be created), the launcher stops WSA as usual. Then it re-runs itself with
`ShellExecuteExW("runas")` in a hidden helper mode, waits for it, and copies the helper's log lines
into its own log:

- `OverflowWarning.exe --oww-install <oww dll dir> <wsa dir> <backup dir> <log file>`
- `OverflowWarning.exe --oww-restore <wsa dir> <backup dir> <log file>`

The helper only copies and verifies the SHA-256, then exits with 0 or 1. All paths are passed in,
so an elevated process running as another admin account still uses the user's folders. On install,
WSA-Next's own DLLs are first copied to `<backup dir>\<name>.orig`, once, unless the installed file
is already Oww's. The backup dir is `%LOCALAPPDATA%\Mugimido\backup`, or `D:\GameRunner\backup` when
only that one has backups (development PC).

## Release package

`powershell -ExecutionPolicy Bypass -File make-release.ps1` builds the release and writes
`release\OverflowWarning-v<version>.zip`. The zip holds `OverflowWarning.exe`, `dll\libGLESv2.dll`,
`dll\libEGL.dll` (from `D:\GameRunner\angle\dist`, or `-DllDir`), `README-사용법.txt` (Korean user guide,
UTF-8 with BOM) and `LICENSE-NOTICES.txt` (ANGLE, astc-encoder, xxHash, zlib, WSA-Next MIT notice,
disclaimer). Both texts live in `docs\`. The Oww DLL folder defaults to `%LOCALAPPDATA%\Mugimido\dll`,
then `dll\` next to the exe, then the development build folder.

## Paths (resolved at runtime)

| What | Order |
|---|---|
| WSA package folder | `Get-AppxPackage MicrosoftCorporationII.WindowsSubsystemForAndroid` InstallLocation (PowerShell, hidden, run once in the background and cached), else `D:\WSA-Next` |
| adb | `%LOCALAPPDATA%\Mugimido\platform-tools\adb.exe`, else `D:\GameRunner\sdk\platform-tools\adb.exe` |
| backups | `%LOCALAPPDATA%\Mugimido\backup\<name>.orig`, else `D:\GameRunner\backup\<name>.orig` (per file) |
| Oww DLL folder | `ForkDllFolder` in launcher.json, else `%LOCALAPPDATA%\Mugimido\dll` if it exists, else `D:\GameRunner\angle\dist` |
| background picture | `BackgroundImage` in launcher.json, else `%LOCALAPPDATA%\Mugimido\background.webp` if it exists, else a dark background |
| launcher settings | `%LOCALAPPDATA%\WSA-Next\launcher.json` (same keys as the C# launcher: `ForkDllFolder`, `FourCores`, `AudioPriority`, `BackgroundImage`; unknown keys are kept) |
| DLL settings / caches / trace | `%LOCALAPPDATA%\WSA-Next\mugimido.ini`, `angle-blob-cache`, `angle-texture-cache`, `angle-trace` |
| WSA-Next | `%ProgramFiles%\WSA-Next\WSA-Next.exe` |

고급 설정 → 런처 lists every resolved path and flags missing ones. The 4-core cpuinfo file is
generated by the launcher (same bytes as `bench\cpuinfo\cpuinfo.arm64.4.txt`), so it does not depend on
`D:\GameRunner`.

## Main window (880 x 540, fixed size, DPI-aware)

The picture fills the left part only (scaled to cover, top-aligned so the logo in the key art stays
visible), with a slight dark gradient at the top. The right part is a near-black panel whose left
edge is a gentle diagonal (55 % of the width at the top, 47 % at the bottom) with a thin crimson line. The
panel holds:

- WSA status (dot: 실행 중 / 꺼짐) and the graphics state ("그래픽: Oww 적용됨", or an
  amber warning: "그래픽: WSA-Next 원본" or an unknown build)
- **게임 실행** (crimson): the play.ps1 start sequence, see below
- **WSA 켜기 / WSA 끄기**: starts Android only (adb connect, `WSA-Next.exe launch` fallback,
  waits for boot), or stops WSA. Stopping first runs `adb disconnect 127.0.0.1:58526` and
  `adb kill-server` when an adb server is running. Otherwise the server keeps the device from
  earlier `adb connect` calls and reconnects, and WSA-Next's relay starts Android again. Then
  `WsaClient /shutdown` runs and the launcher waits up to 90 s. Once the VM is gone it drops adb
  again. When WsaService is stuck in StopPending, a dialog shows `taskkill /F /PID <pid>` with a
  copy button.
- **업데이트 확인**: GitHub `cfnnit/mugimido-wsa` latest release (unauthenticated; while the repository is
  private, the 404 shows as "확인할 수 없음") plus `WSA-Next.exe check` (the `Update` line and the
  components marked `download`). The results appear in a dialog. A "릴리스 페이지 열기" button
  appears when a newer launcher exists. Nothing is downloaded or installed.
- a thin animated bar and one status line while an operation runs (all buttons disabled)
- bottom-left: Discord icon (feedback), bottom-right: **고급 설정**, top-right: launcher version

The process check repeats every 3 s, so the WSA state follows changes made outside the launcher.

## 고급 설정

The advanced view uses the whole window, like the C# advanced window: a section list on the left,
content on the right, and the log at the bottom. "← 뒤로" returns to the main view.

- **시작 옵션**: 4코어로 인식 (default on), 소리 스레드 우선순위 (default on), saved in launcher.json
- **상태**: WSA, WsaService state/PID, libGLESv2/libEGL (Oww / WSA-Next 원본 / 알 수 없음 by SHA-256
  against the Oww DLL folder and the backups), gfxstream_backend.dll (WSA-Next 원본 / 수정됨; without a
  backup it is compared with the known WSA 2407.40000.4.0 hash), WSA-Next version, installed Android
  release. `WSA-Next.exe status` runs only while WSA is already running; otherwise the version comes
  from the exe's file version.
- **캐시** (all cache options, saved to mugimido.ini as soon as they change):
  - 셰이더 캐시: `disk_cache` on/off, a usage bar (relative to 1 GB) with size and file count, and
    비우기.
  - 텍스처 캐시: a single choice 끔 / 4GB / 8GB / 12GB / 32GB (default 8GB). 끔 writes
    `texture_cache=0`; the others write `texture_cache=1` and `texture_cache_max_mb`. Any other value
    in the file shows as "사용자 지정 (N MB)" until a size is picked. A usage bar shows used / limit,
    and 비우기 is there too.
  - `texture_cache_min_pixels` is a small number field, saved when it loses focus.
  - 비우기 works only while WSA is stopped, after confirmation.
- **그래픽 설정**: `guest_astc`, `astc_decoder` (Oww / WSA-Next) and `astc_threads`. 저장 re-reads the file
  and changes only these keys (comments and unknown keys are kept, UTF-8 without BOM). 다시 읽기 and
  기본값 are here too, and environment variable overrides are listed. The 진단 기록 toggle creates or
  deletes `angle-trace` (asks before deleting files), shows its size, and has a 폴더 열기 button.
- **관리**: Oww DLL folder (text or folder picker). **Oww 설치** uses Oww's DLLs and the custom
  graphics module. **WSA-Next 원본으로 복원** goes back to WSA-Next's original graphics module. Both
  warn when the installed DLLs are neither build, ask for confirmation, stop WSA first, and copy and
  verify the SHA-256 of each file.
- **런처**: background picture (Windows file dialog; only the path is stored), resolved paths, version and
  the disclaimer

## Game start (port of play.ps1 / Wsa.cs)

`adb connect 127.0.0.1:58526` (this also starts Android). After ~30 s without a VM it runs
`WSA-Next.exe launch` once. It waits for `sys.boot_completed=1` (up to ~3 min) and runs
`am force-stop com.zy.wqmt.global`. With 4코어 on and when `/system/etc/cpuinfo.arm64.txt` lists a
different number of processors, it runs `adb root`, pushes the 4-core cpuinfo, `chmod`/`chcon` it,
runs `nsenter -t 1 -m -- mount --bind` over the system file, then `adb unroot`. Then it runs
`am start -n com.zy.wqmt.global/com.papegames.gamelib_unity.BaseUnityImplActivity` and logs Unity's
`SystemInfo CPU` line after 12 s. With 소리 on: `adb root`, then every 2 s (max 60 s) it runs
`chrt -f -p <tid> 2` on the game's `NativeThread` / `AudioTrack` threads, then `adb unroot`.

Only 게임 실행, WSA 켜기 and the setup buttons (WSA 켜고 확인, 확인, Play 스토어에서 설치, 등록 시작) run
`adb connect`, adb shell commands, `WSA-Next.exe launch` or `register`.
WSA 끄기 and the stop before 설치/복원 run only `adb disconnect` and `adb kill-server`. The status
refresh, the 3 s process check, the cache view and 업데이트 확인 never run adb or `launch`. They use
a process list, the service query, file hashes, `WSA-Next.exe status` (only while WSA is running)
and `WSA-Next.exe check`.

Every external program (adb, WSA-Next.exe, WsaClient.exe, powershell for the package path) is started with an argument
list, `CREATE_NO_WINDOW`, captured output, and a timeout, on a worker thread. Only one operation runs at a time.
Closing during an operation asks first and cancels it.

## Review screenshots

`OverflowWarning.exe --shot <scene> <out.png>` renders one view with fake status values and exits. It makes
no status calls and writes no settings. Scenes: `main-off`, `main-on`, `main-busy`, `setup-missing`, `setup-done`, `adv-start`,
`adv-status`, `adv-cache`, `adv-settings`, `adv-manage`, `adv-launcher`. The renders are in `screens\`,
with `live-main-wsa-on.png` captured from a normal run. They contain the user's background picture:
keep `screens\` out of the repository (see `.gitignore`).
