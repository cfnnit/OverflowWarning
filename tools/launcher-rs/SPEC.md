# 무기미도 런처 — shared contract (launcher ⇄ fork ANGLE DLL)

## Paths (all under `%LOCALAPPDATA%\WSA-Next`, the real path; WsaClient writes there too)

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

## Machine facts

- WSA package folder: `D:\WSA-Next` (graphics DLLs `libGLESv2.dll`, `libEGL.dll`, `gfxstream_backend.dll`).
- Originals: `D:\GameRunner\backup\libGLESv2.dll.orig`, `libEGL.dll.orig`, `gfxstream_backend.dll.orig`.
- Fork DLL build output to install from: `D:\GameRunner\angle\dist` (the launcher's "fork DLL folder"
  setting; currently the newest build is copied there).
- WSA-Next front-end: `C:\Program Files\WSA-Next\WSA-Next.exe` (`launch`, `status`, `developer-mode on`).
- Stop WSA: `%LOCALAPPDATA%\Microsoft\WindowsApps\MicrosoftCorporationII.WindowsSubsystemForAndroid_8wekyb3d8bbwe\WsaClient.exe /shutdown`,
  then wait until no `WsaClient`/`vmmemWSA` process and service `WsaService` is `Stopped`.
  If `WsaService` stays `StopPending` the user must run `taskkill /F /PID <pid>` as administrator.
- adb: `D:\GameRunner\sdk\platform-tools\adb.exe`, device `127.0.0.1:58526` (`adb connect` also starts Android).
- Game: package `com.zy.wqmt.global`, activity `com.zy.wqmt.global/com.papegames.gamelib_unity.BaseUnityImplActivity`.
- Existing PowerShell launcher with the start logic to port: `D:\GameRunner\play.ps1`
  (options: 4-core ARM cpuinfo via adb root + bind mount, `-Stock` to skip it; audio threads `NativeThread`/`AudioTrack` to SCHED_FIFO 2 via adb root + `chrt`).

## Rules added after review (2026-12-17)

- Clear the cache folders only while WSA is stopped (the DLL keeps writing in the background).
- Texture cache entries record which decoder produced them (gfxstream or fork); switching
  `astc_decoder` does not require clearing the cache.
