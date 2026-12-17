# Building Oww's ANGLE (libEGL.dll, libGLESv2.dll)

The result runs in WSA 2407 with gfxstream and was checked to boot Android, report OpenGL ES 3.1
and ASTC, and run the game.

## Source

- [depot_tools](https://chromium.googlesource.com/chromium/tools/depot_tools) on `PATH` and an ANGLE
  checkout (`git clone https://chromium.googlesource.com/angle/angle`, `python scripts/bootstrap.py`):
  branch `chromium/8037`, commit `b52e7ee002` (the same commit as WSA-Next's shipped DLLs), then
  `gclient sync -D --no-history`.
- Patches, in this order, from `graphics/patches`:
  1. `angle-chromium-8037-context-switch-rebind.patch`
  2. `angle-chromium-8037-vulkan-d3d11-interop.patch`
  3. `angle-chromium-8037-context-init-errors.patch`
  4. `angle-chromium-8037-egl-trace.patch`
  5. `angle-chromium-8037-mugimido.patch` (Oww: disk blob cache, guest ASTC, multithreaded
     ASTC decode, perf trace; AVX2 hosts only)

  Apply each with `git apply <patch>` in the ANGLE checkout.

## Toolchain adjustments (local, not patches)

Needed when only Visual Studio 18 Build Tools and Windows SDK 10.0.26100 are installed:

- `vs2026_install=C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools`,
  `DEPOT_TOOLS_WIN_TOOLCHAIN=0`.
- `build/vs_toolchain.py`, `build/toolchain/win/setup_toolchain.py`: `SDK_VERSION = '10.0.26100.0'`
  (upstream expects 10.0.28000.0).
- `build/config/win/BUILD.gn`: `NTDDI_VERSION=NTDDI_WIN11_GE` (upstream `NTDDI_WIN11_BR`, unknown
  to SDK 26100's headers).
- `build/vs_toolchain.py`: make `dbghelp.dll` optional (it comes with Debugging Tools for Windows
  and is not needed by the DLLs).

## gn args (`out\WSA`)

`gn gen out\WSA --args="..."` with:

```
is_debug=false is_component_build=false target_cpu="x64" is_clang=true symbol_level=1
angle_force_context_check_every_call=true angle_build_tests=false angle_enable_wgpu=false
```

`angle_enable_wgpu=false`: the WebGPU back end pulls in DXC, which needs ATL (not part of the
Build Tools install above).

## Build and deploy

`autoninja -C out\WSA libEGL libGLESv2` (running it at below-normal priority keeps the PC usable;
the first build takes about 1 hour on a 4-core laptop CPU).

Deploy with the launcher: point 고급 설정 › 관리 › Oww DLL 폴더 at `out\WSA` and press **Oww 설치**.
It stops WSA, keeps WSA-Next's originals in `%LOCALAPPDATA%\Mugimido\backup\<name>.orig`, copies
the two DLLs and checks their SHA-256. By hand: stop WSA (WsaClient `/shutdown`; wait until
`WsaService` is Stopped), copy the two DLLs into the WSA package folder
(`(Get-AppxPackage MicrosoftCorporationII.WindowsSubsystemForAndroid).InstallLocation`, needs
administrator rights), start WSA.

A WSA-Next update overwrites these DLLs.

## Switches

Settings live in `%LOCALAPPDATA%\WSA-Next\mugimido.ini` (written by the launcher in
`tools/launcher-rs`, contract in `tools/launcher-rs/SPEC.md`); the environment variables below
override it. They take effect at the next WSA start.

- `cache_dir` / `ANGLE_WSA_CACHE_DIR`: absolute folder (UTF-8, Korean allowed) that holds both
  caches, `<cache_dir>\angle-blob-cache\v<hash>` and `<cache_dir>\angle-texture-cache\v1`.
  Missing or empty = `%LOCALAPPDATA%\WSA-Next`. If the folder is relative (a bare `D:` too), longer
  than 160 UTF-16 characters (cache files must stay under MAX_PATH), cannot be created or is not a
  folder, the caches use `%LOCALAPPDATA%\WSA-Next` (counted as `cache_dir_fallback` in the trace
  CSV). `mugimido.ini` and `angle-trace` always stay in `%LOCALAPPDATA%\WSA-Next`.
- `ANGLE_WSA_DISK_CACHE=0`: no disk blob cache. `ANGLE_WSA_DISK_CACHE_DIR`: other directory for
  the blob cache only (wins over `cache_dir`). At start the blob cache deletes the folders of
  other ANGLE builds in its directory: only real folders named `v` + hex, never junctions or links.
- `ANGLE_WSA_GUEST_ASTC=0`: do not patch gfxstream's ASTC gate in memory.
- `ANGLE_WSA_ASTC_DECODER=gfxstream`: decode ASTC with gfxstream's own 2-thread decoder.
- `ANGLE_WSA_ASTC_THREADS=<n>`: threads for the fork's decoder (default 4).
- `texture_cache` / `ANGLE_WSA_TEXTURE_CACHE`: decoded ASTC images of at least
  `texture_cache_min_pixels` (default 1024x1024) kept in `angle-texture-cache\v1`, up to
  `texture_cache_max_mb` (default 8192, 0 = off), least recently used deleted first.
- Directory `%LOCALAPPDATA%\WSA-Next\angle-trace` present at WSA start: per-second timing CSVs there.

## Results

The fork decoder's output matched gfxstream's within 1/255 on every checked image (12 of 12).
Timing results are summarized in the [root README](../README.md#oww-기능).
