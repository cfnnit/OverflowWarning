# Building the fork's ANGLE (libEGL.dll, libGLESv2.dll)

Built on 2026-12-17 on the user's PC; the result runs in WSA 2407 with gfxstream and was checked to
boot Android, report OpenGL ES 3.1 and ASTC, and run the game.

## Source

- depot_tools and ANGLE in `D:\GameRunner\angle` (`sync.ps1`): ANGLE branch `chromium/8037`,
  commit `b52e7ee002` (the same commit as WSA-Next's shipped DLLs), `gclient sync -D --no-history`.
- Patches, in this order, from `graphics/patches`:
  1. `angle-chromium-8037-context-switch-rebind.patch`
  2. `angle-chromium-8037-vulkan-d3d11-interop.patch`
  3. `angle-chromium-8037-context-init-errors.patch`
  4. `angle-chromium-8037-egl-trace.patch`
  5. `angle-chromium-8037-mugimido.patch` (this fork: disk blob cache, guest ASTC, multithreaded
     ASTC decode, perf trace; AVX2 hosts only)

## Toolchain adjustments (local, not patches)

The machine has Visual Studio 18 Build Tools and Windows SDK 10.0.26100 only:

- `vs2026_install=C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools`,
  `DEPOT_TOOLS_WIN_TOOLCHAIN=0`.
- `build/vs_toolchain.py`, `build/toolchain/win/setup_toolchain.py`: `SDK_VERSION = '10.0.26100.0'`
  (upstream expects 10.0.28000.0).
- `build/config/win/BUILD.gn`: `NTDDI_VERSION=NTDDI_WIN11_GE` (upstream `NTDDI_WIN11_BR`, unknown
  to SDK 26100's headers).
- `build/vs_toolchain.py`: `dbghelp.dll` optional (Debugging Tools for Windows not installed; not
  needed by the DLLs).

## gn args (`gen.ps1`, `out\WSA`)

```
is_debug=false is_component_build=false target_cpu="x64" is_clang=true symbol_level=1
angle_force_context_check_every_call=true angle_build_tests=false angle_enable_wgpu=false
```

`angle_enable_wgpu=false`: the WebGPU back end pulls in DXC, which needs ATL (not installed).

## Build and deploy

`build.ps1` runs `autoninja -C out\WSA libEGL libGLESv2` at below-normal priority (first build about
1 hour on an i7-1165G7). Stop WSA (WsaClient `/shutdown`; wait until `WsaService` is Stopped), copy
the two DLLs over `D:\WSA-Next`, start WSA. Originals: `D:\GameRunner\backup\*.orig`.

A WSA-Next update overwrites these DLLs.

## Switches

Settings live in `%LOCALAPPDATA%\WSA-Next\mugimido.ini` (written by the launcher in
`tools/launcher-rs`, contract in `tools/launcher-rs/SPEC.md`); the environment variables below
override it. They take effect at the next WSA start.

- `ANGLE_WSA_DISK_CACHE=0`: no disk blob cache. `ANGLE_WSA_DISK_CACHE_DIR`: other directory.
- `ANGLE_WSA_GUEST_ASTC=0`: do not patch gfxstream's ASTC gate in memory.
- `ANGLE_WSA_ASTC_DECODER=gfxstream`: decode ASTC with gfxstream's own 2-thread decoder.
- `ANGLE_WSA_ASTC_THREADS=<n>`: threads for the fork's decoder (default 4).
- `texture_cache` / `ANGLE_WSA_TEXTURE_CACHE`: decoded ASTC images of at least
  `texture_cache_min_pixels` (default 1024x1024) kept in `angle-texture-cache\v1`, up to
  `texture_cache_max_mb` (default 8192, 0 = off), least recently used deleted first.
- Directory `%LOCALAPPDATA%\WSA-Next\angle-trace` present at WSA start: per-second timing CSVs there.

## Measured (2026-12-17, same game, normal play)

| | gfxstream decoder (2 threads) | fork decoder (4 threads) |
|---|---|---|
| ASTC images decoded | 3,103 | 2,963 |
| total decode time | 50.8 s | 13.8 s |
| average per image | 16.4 ms | 4.6 ms |
| decodes of 50 ms or more | 197, median 150 ms | 49, median 62 ms |

The fork decoder's output matched gfxstream's within 1/255 on every checked image (12 of 12).

Texture cache, same session after a game restart: 88 large images read back from the cache in
13 ms on average; the same sizes decoded in 52-237 ms (median by size). About 16 MB per cached
image; 2.2 GB after two short sessions.

Battle, same stage, with the ARM cpuinfo reporting 4 processors (launcher option, default on)
against the stock 2: 39.0 against 23.7 frames per second on average outside loading.
