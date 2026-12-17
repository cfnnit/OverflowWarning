# Overflow Warning (Rust launcher)

Windows launcher for Path to Nowhere (무기미도) on WSA-Next. Single exe (Rust, eframe/egui), no .NET
runtime. The project's graphics DLLs are called **Oww** in the UI; WSA-Next's own files are
**WSA-Next 원본**. Internal paths keep their old names (`Mugimido`, `mugimido.ini`) so existing
installs and the DLL contract keep working. The launcher ⇄ DLL contract is in [`SPEC.md`](SPEC.md).
User guides: [`README-사용법.md`](README-사용법.md), [`README-English.md`](README-English.md).

## What it does

- First-run checklist: install to this PC, WSA-Next, developer mode, adb tools, Google Play
  registration, the game, Oww; AVX2 check
- Start the game (boots Android, applies the start options), start/stop WSA
- Start options: report 4 CPU cores, audio thread priority (both via `adb root`)
- Install Oww / restore WSA-Next's originals (backs up, verifies SHA-256, asks for admin only when
  the WSA folder is not writable)
- Cache and graphics settings (`mugimido.ini`), cache location, clearing caches, diagnostic trace
- Update check (GitHub release + `WSA-Next.exe check`; shows results, downloads nothing)

Only the game start, WSA start and setup buttons talk to Android; status checks never run adb.

## Build and test

- `powershell -ExecutionPolicy Bypass -File build-release.ps1` → `dist\OverflowWarning.exe`. Use it
  for anything shipped (it strips local paths from the exe and checks for them); plain `cargo build`
  is for local work.
- `cargo test`: ini editing, parsers, settings, i18n source scan (every `tr!`/`trf!` has Korean and
  English, no loose Korean strings), and a check that labels quoted in `README-English.md` exist in
  the launcher. `cargo test -- --ignored --nocapture live` runs the real update check (read-only).

## Release

`powershell -ExecutionPolicy Bypass -File make-release.ps1 -DllDir <folder with the built DLLs>` (or
set `OWW_DLL_DIR`) → `release\OverflowWarning-v<version>.zip` with the exe, `dll\libGLESv2.dll`,
`dll\libEGL.dll`, `README-사용법.txt`, `README-English.txt` (from the two `.md` guides) and
`LICENSE-NOTICES.txt` (from `docs\`).

## Files

| What | Where |
|---|---|
| Launcher settings | `%LOCALAPPDATA%\WSA-Next\launcher.json` (unknown keys are kept) |
| DLL settings, trace | `%LOCALAPPDATA%\WSA-Next\mugimido.ini`, `angle-trace\` (see SPEC.md) |
| Installed launcher | `%LOCALAPPDATA%\Mugimido\OverflowWarning.exe` |
| Oww DLL folder | `ForkDllFolder` setting, else `%LOCALAPPDATA%\Mugimido\dll`, else `dll\` next to the exe |
| Backups of WSA-Next's DLLs | `%LOCALAPPDATA%\Mugimido\backup\<name>.orig` |
| adb | `%LOCALAPPDATA%\Mugimido\platform-tools\adb.exe` |
| Background picture | `BackgroundImage` setting, else `%LOCALAPPDATA%\Mugimido\background.webp` (none bundled) |

고급 설정 › 런처 lists every resolved path.

## Environment overrides

- `OWW_DEV_ROOT=<folder>`: development only; uses `<folder>\sdk\platform-tools\adb.exe`,
  `<folder>\backup\` and `<folder>\angle\dist\` where the installed copies are missing.
- `OWW_WSA_DIR=<folder>`: WSA package folder, used only when Get-AppxPackage finds no package.
- `OWW_DLL_DIR`: default for `make-release.ps1 -DllDir`.
- The DLL's own `ANGLE_WSA_*` variables are listed in SPEC.md.

## Language

`Language` in launcher.json: `"auto"` (default; Korean if the Windows display language is Korean,
else English), `"ko"` or `"en"`; changeable in 고급 설정 › 런처. All texts go through `tr!`/`trf!`
in `src\i18n.rs`. Fonts come from Windows (Malgun Gothic, Segoe UI for English); none are bundled.

## Review screenshots

`OverflowWarning.exe --shot <scene> <out.png> [--lang ko|en] [--no-system-fonts]` renders one view
with fake status and exits (scene names: `Scene` in `src\app.rs`). Write them to `screens\`
(ignored by git) and check both languages after changing texts.

## Feedback and disclaimer

Discord: <https://discord.gg/H3dVYcMAyx>

- \* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
- \* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.

- \* All game images and resources are the property of AISNO Games.
- \* This program is a non-commercial fan-made tool and is not affiliated with the official service.
