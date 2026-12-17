# Overflow Warning (Rust launcher)

**Overflow Warning** is a small Windows launcher for Path to Nowhere (무기미도) on WSA-Next. The name
comes from a line about the program in the game's story. The project's own parts (the ANGLE DLLs and
the custom graphics module) are called **Oww** in the UI. WSA-Next's original files are called
**WSA-Next** (for example "그래픽: Oww 적용됨" / "그래픽: WSA-Next 원본"). Internal data paths and file names
keep their original names (`%LOCALAPPDATA%\Mugimido`, `%LOCALAPPDATA%\WSA-Next\mugimido.ini`,
`launcher.json`) so existing installs and the DLL contract keep working. It is written in Rust
(eframe/egui, glow renderer), ships as a single exe and needs no .NET runtime. The contract with the
graphics DLL (`mugimido.ini` keys and data folders) is in [`SPEC.md`](SPEC.md).

- Source: `src\` (`main.rs`, `app.rs` UI, `theme.rs` colors/widgets, `wsa.rs` WSA control and
  status, `setup.rs` first-run setup, `proc.rs` process runner, `paths.rs`, `ini.rs`, `settings.rs`,
  `update.rs`, `i18n.rs` UI language)
- Build: `powershell -ExecutionPolicy Bypass -File build-release.ps1` -> `dist\OverflowWarning.exe`
  (single exe, ~6 MB; built with `--remap-path-prefix` so no local folder names end up in it, and
  checked for them). Use it for anything that is shipped; plain `cargo build` is for local work.
  `build.rs` (winresource) embeds `assets\app.ico` and the version info (FileDescription /
  ProductName "Overflow Warning"). The window and taskbar icon is `assets\app-256.png`
  (`include_bytes!`).
- Unit tests: `cargo test` (ini editing, version and `WSA-Next.exe check` parsing, cpuinfo text,
  settings files with and without `Language`, and a source scan that every `tr!`/`trf!` has a
  non-empty Korean and English text and that no Korean string is left outside them, including
  Korean literals nested in a format argument; and a check that every label `README-English.md`
  quotes in "…" is an English text of the launcher, apart from a short list of WSA-Next, Windows
  and Google wording).
  `cargo test -- --ignored --nocapture live` runs the real update check (read-only).

## Disclaimer / 면책

- \* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
- \* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.

- \* All game images and resources are the property of AISNO Games.
- \* This program is a non-commercial fan-made tool and is not affiliated with the official service.

The launcher shows the disclaimer in the UI language (고급 설정 › 런처 › 정보).

The launcher bundles no game art and no fonts. The background picture is loaded at runtime from the
user's own file, and Malgun Gothic is loaded from `C:\Windows\Fonts`, with egui's own fonts as the
fallback. In English, Segoe UI (also from `C:\Windows\Fonts`) comes first, because Malgun Gothic
draws `\` as `₩`, which garbles paths in English text; Malgun Gothic stays behind it for Korean
characters. Without these files the UI still works with egui's fonts (Korean text then shows as
boxes, and the back links use `<` instead of `←`).

## Language / 언어

Every user-visible text (views, dialogs, status lines, tooltips, log lines, error messages, update
results, the disclaimer) exists in Korean and English. `src\i18n.rs` holds the mechanism: a global
flag and two macros, `tr!("한국어", "English")` (a `&'static str`) and `trf!("{n}개", "{n} files", …)`
(`format!` in the current language). Both texts are literals at the call site, a compile-time check
rejects an empty one, and a unit test scans the sources for Korean strings outside the macros.

- Setting: `Language` in launcher.json, `"auto"` (default), `"ko"` or `"en"`. Files without the key
  (or with an unknown value) load as auto. Auto = Korean when the Windows display language is Korean
  (`GetUserDefaultUILanguage`, primary language 0x12), otherwise English.
- 고급 설정 › 런처 › 언어 · Language: 자동 / 한국어 / English. The change is saved and applies on the
  next frame (no restart); log lines already written stay in their language.
- The elevated `--oww-install` / `--oww-restore` helper gets `--lang ko|en` so its log lines match.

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
| WSA-Next 설치 | Get-AppxPackage finds the package and `WSA-Next.exe` exists | "WSA-Next 받기" opens https://github.com/wesmar/wsa-next/releases/latest; a one-line status plus a "설치 방법 보기" toggle with the six install steps (msi → Install → UAC 예 → allow developer mode / Virtual Machine Platform, maybe one restart → first Android start takes minutes → 다시 확인) |
| 개발자 모드 (adb) | `WSA-Next.exe developer-mode` ends with "on" | `WSA-Next.exe developer-mode on` |
| adb 도구 | `%LOCALAPPDATA%\Mugimido\platform-tools\adb.exe` exists | downloads Google's platform-tools zip (ureq, progress bar) and extracts only `platform-tools/` entries into `%LOCALAPPDATA%\Mugimido` |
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
is already Oww's. The backup dir is `%LOCALAPPDATA%\Mugimido\backup`. Without a WSA package folder
(no package registered and no `OWW_WSA_DIR`) Oww 설치 / 복원 refuse to run.

## Release package

`powershell -ExecutionPolicy Bypass -File make-release.ps1 -DllDir <folder with the built DLLs>` (or
set `OWW_DLL_DIR`) builds the exe with `build-release.ps1`, checks the staged exe for local paths
and writes `release\OverflowWarning-v<version>.zip`. The zip
holds `OverflowWarning.exe`, `dll\libGLESv2.dll`, `dll\libEGL.dll` (from `-DllDir`),
`README-사용법.txt`, `README-English.txt` and `LICENSE-NOTICES.txt` (ANGLE, astc-encoder, xxHash, zlib,
WSA-Next MIT notice, disclaimer). Each user guide has one source, [`README-사용법.md`](README-사용법.md)
(Korean) and [`README-English.md`](README-English.md) (English); the script writes them into the zip as
`README-사용법.txt` and `README-English.txt` (UTF-8 with BOM, CRLF) and stops with an error before
building if either source is missing. `LICENSE-NOTICES.txt` lives in `docs\`.
The Oww DLL folder defaults to `%LOCALAPPDATA%\Mugimido\dll`, then `dll\` next to the exe.

## Paths (resolved at runtime)

| What | Order |
|---|---|
| WSA package folder | `Get-AppxPackage MicrosoftCorporationII.WindowsSubsystemForAndroid` InstallLocation (PowerShell, hidden, run once in the background and cached), else `OWW_WSA_DIR`, else not found (retried by 다시 확인) |
| adb | `%LOCALAPPDATA%\Mugimido\platform-tools\adb.exe` |
| backups | `%LOCALAPPDATA%\Mugimido\backup\<name>.orig` |
| Oww DLL folder | `ForkDllFolder` in launcher.json, else `%LOCALAPPDATA%\Mugimido\dll` if it exists, else `dll\` next to the exe |
| background picture | `BackgroundImage` in launcher.json, else `%LOCALAPPDATA%\Mugimido\background.webp` if it exists, else a dark background |
| launcher settings | `%LOCALAPPDATA%\WSA-Next\launcher.json` (keys: `ForkDllFolder`, `FourCores`, `AudioPriority`, `BackgroundImage`, `PlayRegistered`, `GameInstalledSeen`, `Language`; unknown keys are kept) |
| DLL settings / trace | `%LOCALAPPDATA%\WSA-Next\mugimido.ini`, `angle-trace` (never moved) |
| caches | `paths::cache_root()`, same rule as the DLL: trimmed `ANGLE_WSA_CACHE_DIR` if non-blank, else trimmed `cache_dir` in mugimido.ini; the value must be absolute as written and at most 160 characters, else `%LOCALAPPDATA%\WSA-Next`; then `angle-blob-cache` (or `ANGLE_WSA_DISK_CACHE_DIR`, which the launcher shows but never clears) and `angle-texture-cache` |
| WSA-Next | `%ProgramFiles%\WSA-Next\WSA-Next.exe` |

고급 설정 → 런처 lists every resolved path and flags missing ones. The 4-core cpuinfo file is
generated by the launcher (`paths::cpuinfo_4`).

For development without the installed layout, `OWW_DEV_ROOT=<folder>` makes the launcher use
`<folder>\sdk\platform-tools\adb.exe`, `<folder>\backup\` and `<folder>\angle\dist\` where the
installed copies are missing. Release users never need it.

## Main window (880 x 540, fixed size, DPI-aware)

The picture fills the left part only (scaled to cover, top-aligned so the logo in the key art stays
visible), with a slight dark gradient at the top. The right part is a near-black panel whose left
edge is a gentle diagonal (55 % of the width at the top, 47 % at the bottom) with a thin crimson line. The
panel holds:

- WSA status (dot: 실행 중 / 꺼짐) and the graphics state ("그래픽: Oww 적용됨", or an
  amber warning: "그래픽: WSA-Next 원본" or an unknown build)
- **게임 실행** (crimson): the start sequence, see Game start below
- **WSA 켜기 / WSA 끄기**: starts Android only (adb connect, `WSA-Next.exe launch` fallback,
  waits for boot), or stops WSA. Stopping first runs `adb disconnect 127.0.0.1:58526` and
  `adb kill-server` when an adb server is running. Otherwise the server keeps the device from
  earlier `adb connect` calls and reconnects, and WSA-Next's relay starts Android again. Then
  `WsaClient /shutdown` runs and the launcher waits up to 90 s. Once the VM is gone it drops adb
  again. When WsaService is stuck in StopPending, a dialog shows `taskkill /F /PID <pid>` with a
  copy button.
- **업데이트 확인**: GitHub `cfnnit/OverflowWarning` latest release (unauthenticated; a 404, meaning no
  release yet, shows as "확인할 수 없음"; 1.0.0 still asks the old name `cfnnit/mugimido-wsa`, which
  GitHub redirects) plus `WSA-Next.exe check` (the `Update` line and the
  components marked `download`). The results appear in a dialog. A "릴리스 페이지 열기" button
  appears when a newer launcher exists. Nothing is downloaded or installed.
- a thin animated bar and one status line while an operation runs (all buttons disabled)
- bottom-left: Discord icon (feedback), bottom-right: **고급 설정**, top-right: launcher version

The process check repeats every 3 s, so the WSA state follows changes made outside the launcher.

## 고급 설정

The advanced view uses the whole window: a section list on the left,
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
  - 캐시 위치: the cache root (or "기본 (…\AppData\Local\WSA-Next)"), free space on its drive,
    "위치 변경…" (folder picker) and "기본으로". Enabled only while WSA is stopped ("WSA를 끈 뒤 바꿀 수
    있습니다") and when `ANGLE_WSA_CACHE_DIR` is not set. The picked folder must be absolute, storable
    in the ini (no `#` or quotes), outside the WSA install folders, `%LOCALAPPDATA%\Mugimido`, the
    cache subfolders and `angle-trace`, and creatable/writable (a test file is written and deleted).
    The confirmation names the old `angle-blob-cache` / `angle-texture-cache` and their total size:
    "지우고 바꾸기" writes `cache_dir` and then deletes only those two folders (worker thread, logged),
    "그대로 두고 바꾸기" only writes `cache_dir`. Nothing is moved or copied. Picking
    `%LOCALAPPDATA%\WSA-Next` or "기본으로" writes an empty `cache_dir=`.
    The check runs on a worker thread; while it runs the buttons are locked, and if another operation
    started or a dialog is open when it finishes, the change is dropped (logged) and a folder chain
    the check created is removed again while empty. A `cache_dir` value that already means the
    default (relative, `E:`, or the default folder written out) is cleared by "기본으로" directly.
    If the configured folder is missing, the row warns that the DLL will fall back to the default
    location; if caches exist in `%LOCALAPPDATA%\WSA-Next` while the root is elsewhere (DLL fallback
    or old caches), their size and "기본 위치 캐시 지우기" (only the two cache folders) are shown.
    A free-space lookup that finds no drive shows "드라이브를 찾을 수 없음".
  - 비우기 works only while WSA is stopped, after confirmation.
- **그래픽 설정**: `guest_astc`, `astc_decoder` (Oww / WSA-Next) and `astc_threads`. 저장 re-reads the file
  and changes only these keys (comments and unknown keys are kept, UTF-8 without BOM). 다시 읽기 and
  기본값 are here too, and environment variable overrides are listed. The 진단 기록 toggle creates or
  deletes `angle-trace` (asks before deleting files), shows its size, and has a 폴더 열기 button.
- **관리**: Oww DLL folder (text or folder picker). **Oww 설치** uses Oww's DLLs and the custom
  graphics module. **WSA-Next 원본으로 복원** goes back to WSA-Next's original graphics module. Both
  warn when the installed DLLs are neither build, ask for confirmation, stop WSA first, and copy and
  verify the SHA-256 of each file.
- **런처**: UI language (자동 / 한국어 / English, see Language above), background picture (Windows
  file dialog; only the path is stored), resolved paths, version and the disclaimer

## Game start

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

`OverflowWarning.exe --shot <scene> <out.png> [--lang ko|en] [--no-system-fonts]` renders one view with
fake status values and exits. It makes no status calls and writes no settings. `--lang` picks the UI
language (default: auto, as for a new install); `--no-system-fonts` renders with egui's own fonts only,
as on a PC without Malgun Gothic / Segoe UI. Scenes: `main-off`, `main-on`, `main-busy`,
`setup-missing`, `setup-missing-bottom` (scrolled to the last steps), `setup-done`, `setup-wsa-help`
(WSA-Next missing, 설치 방법 open), `adv-start`, `adv-status`, `adv-cache` (WSA running),
`adv-cache-off` (WSA stopped), `adv-cache-bottom` (scrolled to the texture cache), `adv-cache-move`
(the cache-location confirmation), `adv-settings`, `adv-manage`, `adv-launcher` (scrolled to 정보),
`adv-launcher-top` (language choice), `dialog-update` (update-check result), `dialog-confirm` (the
"neither build" DLL confirmation), `dialog-admin` (StopPending command). Write renders to `screens\`
(ignored by git); they may contain your own background picture and user folder names. Check both
languages after changing texts: English is often longer.
