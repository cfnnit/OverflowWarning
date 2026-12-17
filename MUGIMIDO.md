# Mugimido for WSA-Next (unofficial)

A personal, unofficial tuning of [WSA-Next](https://github.com/wesmar/wsa-next) for one game,
"무기미도" (Path to Nowhere), on Windows. Not affiliated with, endorsed by or connected to the
game's developer or publisher, Microsoft, Google or the WSA-Next project. No game files or art
are included or modified.

## What it adds

- **Graphics (ANGLE, `graphics/patches/angle-chromium-8037-mugimido.patch`)**
  - shader/program cache kept on disk across WSA restarts;
  - ASTC textures for the Android guest through gfxstream's CPU decoder (patched in memory);
  - that decoder replaced by a 4-thread AVX2 astcenc decoder, checked against gfxstream's output;
  - decoded large textures cached on disk;
  - optional per-second timing trace.
- **Launcher (`tools/launcher`)**: start the game, stop WSA, cache and settings management,
  install/restore of the graphics DLLs.
- **Installer (`tools/installer/install.ps1`)**.

Measured on an i7-1165G7 / GTX 1650 Ti laptop (see `graphics/BUILD-mugimido.md`): ASTC decode
50.8 s → 13.8 s per ~3,000 images; cached large images read in 13 ms; battle 23.7 → 39.0 fps with
the 4-processor option.

## Requirements

- Windows 11 with WSA-Next installed (WSA package 2407.40000.4.0), the game installed from Google Play.
- A CPU with AVX2.

## Risks

The launcher's "4 cores" and "audio priority" options use `adb root` to change how Android reports
the CPU and how it schedules the game's audio threads. The game's files, memory and network
traffic are not touched, but the game's terms of service forbid adding programs to the app, and
the publisher could still consider any non-standard setup a reason to act on an account. Use at
your own risk.

## Install

Download the release zip, unpack it, run `powershell -ExecutionPolicy Bypass -File install.ps1`.
Uninstall: `install.ps1 -Uninstall`.
