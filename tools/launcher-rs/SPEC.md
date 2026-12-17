# Overflow Warning — shared contract (launcher ⇄ Oww graphics DLL)

## Paths (under `%LOCALAPPDATA%\WSA-Next`, the real path; WsaClient writes there too. The two cache folders are under `cache_dir` when it is set, see below)

| Path | Owner | Meaning |
|---|---|---|
| `mugimido.ini` | launcher writes, DLL reads once at WsaClient start | settings below |
| `angle-blob-cache\v<16 hex>\*.bin` | DLL | compiled shader/program cache (only the current `v*` dir is used; others are deleted by the DLL) |
| `angle-texture-cache\v1\*.tex` | DLL | decoded ASTC textures (RGBA8) |
| `angle-trace\` | launcher creates/deletes | present at WSA start = per-second timing CSVs are written into it |

## `mugimido.ini`

UTF-8, one `key=value` per line, `#` starts a comment, unknown keys ignored. Environment
variables of the same meaning (in parentheses) override the file. Changes apply at the next WSA
start.

| key | values | default | env override |
|---|---|---|---|
| `disk_cache` | 1/0 | 1 | `ANGLE_WSA_DISK_CACHE` |
| `guest_astc` | 1/0 | 1 | `ANGLE_WSA_GUEST_ASTC` |
| `astc_decoder` | `fork`/`gfxstream` | fork | `ANGLE_WSA_ASTC_DECODER` |
| `astc_threads` | 1..16 | 4 | `ANGLE_WSA_ASTC_THREADS` |
| `texture_cache` | 1/0 | 1 | `ANGLE_WSA_TEXTURE_CACHE` |
| `texture_cache_max_mb` | integer MB (0 = cache off; else 64..1048576) | 8192 | `ANGLE_WSA_TEXTURE_CACHE_MAX_MB` |
| `texture_cache_min_pixels` | integer | 1048576 (1024x1024) | `ANGLE_WSA_TEXTURE_CACHE_MIN_PIXELS` |
| `cache_dir` | absolute folder path, UTF-8, no quotes | `%LOCALAPPDATA%\WSA-Next` | `ANGLE_WSA_CACHE_DIR` |

### `cache_dir`

- Missing or empty = `%LOCALAPPDATA%\WSA-Next`. Leading/trailing spaces and a trailing `\` or `/`
  are ignored. Drive paths (`D:\...`, including the root `D:\`) and UNC paths
  (`\\server\share\...`) are accepted; a relative path (including a bare `D:`) or invalid UTF-8
  counts as unusable. An `ANGLE_WSA_CACHE_DIR` that is empty or only spaces counts as unset.
- Length limit: at most 160 UTF-16 characters after trimming (the cache files must stay under
  Windows' 260-character path limit). A longer path counts as unusable; the launcher refuses it.
- With `cache_dir` set the caches are `<cache_dir>\angle-blob-cache\v<16 hex>` and
  `<cache_dir>\angle-texture-cache\v1` (same sub-layout, only the parent changes).
  `ANGLE_WSA_DISK_CACHE_DIR`, if set, still wins for the blob cache only.
- `mugimido.ini` and `angle-trace\` always stay in `%LOCALAPPDATA%\WSA-Next`.
- If the folder is unusable (see above), cannot be created or is not a folder, the DLL uses `%LOCALAPPDATA%\WSA-Next`
  instead (cache stays on) and, with tracing on, counts it in the `cache_dir_fallback` columns.
- The path must not contain `#` (it starts a comment in this file); the launcher refuses such a folder.
- Takes effect at the next WSA start. The launcher changes it only while WSA is stopped.
- Nobody (launcher or DLL) deletes anything in `cache_dir` except the two subfolders
  `angle-blob-cache` and `angle-texture-cache`.

## Runtime facts

- WSA package folder: `(Get-AppxPackage MicrosoftCorporationII.WindowsSubsystemForAndroid).InstallLocation`
  (graphics DLLs `libGLESv2.dll`, `libEGL.dll`, `gfxstream_backend.dll`).
- Originals: `%LOCALAPPDATA%\Mugimido\backup\<name>.orig` (made by Oww 설치 before the first copy).
- Oww DLLs to install from: `%LOCALAPPDATA%\Mugimido\dll` (the launcher's "Oww DLL folder" setting can
  point elsewhere).
- WSA-Next front-end: `%ProgramFiles%\WSA-Next\WSA-Next.exe` (`launch`, `status`, `developer-mode on`).
- Stop WSA: `%LOCALAPPDATA%\Microsoft\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe\WsaClient.exe /shutdown`,
  then wait until no `WsaClient`/`vmmemWSA` process and service `WsaService` is `Stopped`.
  If `WsaService` stays `StopPending` the user must run `taskkill /F /PID <pid>` as administrator.
- adb: `%LOCALAPPDATA%\Mugimido\platform-tools\adb.exe`, device `127.0.0.1:58526` (`adb connect` also starts Android).
- Game: package `com.zy.wqmt.global`, activity `com.zy.wqmt.global/com.papegames.gamelib_unity.BaseUnityImplActivity`.
- Start options: 4-core ARM cpuinfo via adb root + bind mount; audio threads `NativeThread`/`AudioTrack`
  to SCHED_FIFO 2 via adb root + `chrt`.

## Rules

- Clear the cache folders only while WSA is stopped (the DLL keeps writing in the background).
- Texture cache entries record which decoder produced them (gfxstream or fork); switching
  `astc_decoder` does not require clearing the cache.
