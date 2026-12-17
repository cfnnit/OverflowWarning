# Mugimido launcher

A small Windows launcher (C# WinForms, .NET 8) for Path to Nowhere (무기미도) on WSA-Next with the
fork ANGLE DLLs. The contract between the launcher and the DLL is in `SPEC.md`. The start logic is a
port of `D:\GameRunner\play.ps1`.

- Source: `src\` (`Mugimido.csproj`, no NuGet packages)
- Published exe: `bin\Mugimido.exe` (single file, framework-dependent; needs the .NET 8 Desktop
  Runtime, `Microsoft.WindowsDesktop.App 8.x`, which is installed on this PC)

## Build / publish

```
cd D:\GameRunner\launcher\src
dotnet build -m:2 -c Release
dotnet publish -m:2 -c Release -o ..\bin
```

To make an exe that runs without the .NET runtime installed, add
`-p:SelfContained=true -p:IncludeNativeLibrariesForSelfExtract=true` (the file becomes ~150 MB).

## Files the launcher uses

| Path | Use |
|---|---|
| `%LOCALAPPDATA%\WSA-Next\launcher.json` | launcher settings: fork DLL folder, the two start options |
| `%LOCALAPPDATA%\WSA-Next\mugimido.ini` | DLL settings (see SPEC.md); comments and unknown keys are kept on save |
| `%LOCALAPPDATA%\WSA-Next\angle-blob-cache`, `angle-texture-cache` | sizes shown; contents deleted by "비우기" |
| `%LOCALAPPDATA%\WSA-Next\angle-trace` | created / deleted by the "진단 기록" toggle |
| `D:\WSA-Next\libGLESv2.dll`, `libEGL.dll`, `gfxstream_backend.dll` | the only files written outside `%LOCALAPPDATA%\WSA-Next` |
| `D:\GameRunner\backup\*.orig` | read only |

All external programs (adb, WSA-Next.exe, WsaClient.exe) are started with an argument list (no
shell), with their output captured and a timeout. Long operations run in the background; the log box
at the bottom shows progress. Only one operation runs at a time.

## Tabs and buttons

### 시작 (Start)
- **게임 시작** — `adb connect 127.0.0.1:58526` (this also starts Android); if Android is still not
  up after ~30 s and no WSA VM exists, runs `WSA-Next.exe launch` once. Waits for
  `sys.boot_completed=1` (up to ~3 min), force-stops the game, applies the options, then
  `am start`s `com.zy.wqmt.global/com.papegames.gamelib_unity.BaseUnityImplActivity`. After 12 s it
  logs Unity's `SystemInfo CPU` line.
- **WSA 끄기** — runs `WsaClient.exe /shutdown`, then waits (up to 90 s) until no `WsaClient` /
  `vmmemWSA` process remains and the `WsaService` service is Stopped. If the service is stuck in
  StopPending, a dialog shows the exact `taskkill /F /PID <pid>` command to run as administrator
  (with a copy button).
- **4코어로 인식** (default off) — play.ps1's cpuinfo step: if `/system/etc/cpuinfo.arm64.txt` does
  not already list 4 processors, `adb root`, push `D:\GameRunner\bench\cpuinfo\cpuinfo.arm64.4.txt`
  and bind-mount it over the system file, `adb unroot`. Lasts until WSA stops.
- **소리 스레드 우선순위** (default on) — after the game starts: `adb root`, then every 2 s (max 60 s)
  sets the game's `NativeThread` / `AudioTrack` threads to SCHED_FIFO 2 with `chrt` until
  `NativeThread` exists, `adb unroot`. Lost when the game restarts.

The two options are remembered in `launcher.json`.

### 상태 (Status)
WSA running or not, WsaService state/PID, whether the installed `libGLESv2.dll` / `libEGL.dll` are
the fork build ("포크판" = SHA-256 equals the file in the fork DLL folder), the original ("원본" =
equals the `.orig` backup) or "알 수 없음"; whether `gfxstream_backend.dll` is original or modified;
WSA-Next version (from `WSA-Next.exe status`, falling back to the exe file version). Refreshed at
start-up, after every operation, and with **새로 고침**.

### 캐시 (Cache)
Size and file count of the shader blob cache and the texture cache. **비우기** deletes the folder's
contents (after a confirmation); only enabled while WSA is not running. The texture cache maximum
size (MB) is saved to `texture_cache_max_mb` in `mugimido.ini` with **저장**.

### 설정 (Settings)
Edits the `mugimido.ini` keys from SPEC.md. **저장** re-reads the file and changes only those keys
(comments, blank lines, unknown keys and inline comments are kept; written as UTF-8 without BOM).
**다시 읽기** reloads, **기본값** shows the defaults (press 저장 to write them). Environment
variables that override the file are listed in red. Settings apply at the next WSA start.
**진단 기록** creates / deletes `angle-trace` (asks before deleting existing trace files) and shows its
size; **폴더 열기** opens it in Explorer.

### 관리 (Manage)
- **포크 DLL 폴더** — default `D:\GameRunner\angle\dist`, saved in `launcher.json`.
- **포크 DLL 설치** — asks for confirmation; if WSA is running, stops it first (as WSA 끄기); copies
  `libGLESv2.dll` and `libEGL.dll` from the fork folder into `D:\WSA-Next` and verifies the SHA-256.
- **원본 복원** — same, from `D:\GameRunner\backup\*.orig`; also restores `gfxstream_backend.dll`
  when it differs from its `.orig`.

Both warn first if the installed DLLs are neither the fork build nor the original.
