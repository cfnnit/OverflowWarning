# Overflow Warning

* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.

**Overflow Warning**은 무기미도(Path to Nowhere)를 Windows의
[WSA-Next](https://github.com/wesmar/wsa-next)(Windows용 Android)에서 더 부드럽게 돌리기 위한
비공식 팬 메이드 런처입니다. **Oww**는 이 프로젝트가 만든 그래픽 모듈(ANGLE DLL)을,
**WSA-Next 원본**은 WSA-Next에 원래 들어 있던 파일을 뜻합니다. 게임 파일이나 그림은 들어 있지 않고
수정하지도 않습니다. 게임 개발사·배급사, Microsoft, Google, WSA-Next 프로젝트와 관계없습니다.

## 필요한 것

- Windows 11 64비트 (21H2 이상, x64 PC. ARM PC에서는 Oww를 쓸 수 없습니다)
- BIOS/UEFI에서 CPU 가상화(Intel VT-x / AMD SVM) 켜짐
- AVX2를 지원하는 CPU (없으면 WSA-Next 원본으로만 실행됩니다)
- C: 여유 공간 약 30 GB (캐시는 다른 드라이브로 옮길 수 있습니다)
- Google 계정 (Play 스토어에서 게임을 받기 위해)

## 받기와 설치

1. [Releases](https://github.com/cfnnit/OverflowWarning/releases)에서 `OverflowWarning-v<버전>.zip`
   (현재 1.0.1)을 받아 아무 폴더에 풉니다.
2. `OverflowWarning.exe`를 실행하면 "처음 설정" 체크리스트가 열립니다. 위에서부터 차례로:
   - **이 PC에 설치**: 런처를 `%LOCALAPPDATA%\Mugimido`에 복사하고 바탕 화면·시작 메뉴 바로가기를 만듭니다.
   - **WSA-Next 설치**: 「WSA-Next 받기」로 WSA-Next.msi를 받아 설치합니다 (「설치 방법 보기」에 단계 안내).
   - **개발자 모드 (adb)** 켜기, **adb 도구** 받기 (Google 공식 platform-tools)
   - **Google Play 기기 등록**
   - **무기미도 설치** (Play 스토어)
   - **Oww 그래픽 모듈** 설치 (WSA 폴더에 쓰는 순간에만 관리자 권한을 묻습니다)
3. 이후에는 바로가기로 실행하고 「게임 실행」을 누릅니다.

런처 화면은 한국어와 영어로 볼 수 있습니다. 기본(자동)은 Windows 표시 언어를 따르고, 고급 설정 › 런처 › 언어에서 바로 바꿀 수 있습니다.

자세한 설명, 문제 해결, 제거 방법은 [사용법 (한국어)](tools/launcher-rs/README-사용법.md)에 있습니다.

## Oww 기능

- 셰이더/프로그램 캐시를 디스크에 저장해 WSA를 다시 켜도 유지
- Android 쪽에 ASTC 텍스처를 그대로 넘기고, 디코드는 4스레드 AVX2 astcenc 디코더로 처리
  (gfxstream 디코더와 결과를 비교해 검증)
- 디코드한 큰 텍스처를 디스크에 캐시 (기본 최대 8 GB, 위치 변경 가능)
- 「4코어로 인식」(Android가 CPU를 4개로 보게 함)과 「소리 스레드 우선순위」 시작 옵션
- 런처: WSA 켜기/끄기, 업데이트 확인, 캐시·그래픽 설정, Oww 설치 / WSA-Next 원본으로 복원
- 선택 사항: 초 단위 성능 기록(진단 기록)

측정 예 (4코어 AVX2 노트북): ASTC 디코드 약 3,000장 50.8초 → 13.8초, 캐시된 큰 텍스처 읽기 평균 13 ms
(디코드 52~237 ms), 전투 평균 23.7 → 39.0 fps (4코어로 인식 켬).

## 위험 고지

「4코어로 인식」과 「소리 스레드 우선순위」는 `adb root`로 Android가 CPU를 알리는 방식과 게임 소리
스레드의 스케줄링을 바꿉니다. 게임의 파일, 메모리, 네트워크는 건드리지 않지만, 게임 이용 약관은 앱에
프로그램을 덧붙이는 것을 금지하고 있고 배급사가 표준이 아닌 환경을 계정 조치의 이유로 볼 수도 있습니다.
사용에 따른 책임은 본인에게 있습니다.

## 피드백

Discord: https://discord.gg/H3dVYcMAyx

## English

### What it is

**Overflow Warning** is an unofficial, non-commercial fan-made launcher that runs Path to Nowhere
(무기미도) more smoothly on [WSA-Next](https://github.com/wesmar/wsa-next) (Android for Windows).
**Oww** is this project's graphics module (ANGLE DLLs), and **WSA-Next original** means the files
that originally came with WSA-Next. The launcher contains no game files or pictures and does not
modify them. It is not affiliated with the game's developer or publisher, Microsoft, Google or the
WSA-Next project.

The launcher UI is available in Korean and English. By default (Auto) it follows your Windows
display language, and you can change it in Advanced › Launcher › Language (applies immediately).

### Requirements

- Windows 11 64-bit (21H2 or later, x64 PC; Oww cannot be used on ARM PCs)
- CPU virtualization (Intel VT-x / AMD SVM) enabled in BIOS/UEFI
- A CPU with AVX2 (without it, the game runs with the WSA-Next original files only)
- About 30 GB free on C: (the caches can be moved to another drive)
- A Google account (to get the game from the Play Store)

### Download and install

1. Download `OverflowWarning-v<version>.zip` (currently 1.0.1) from
   [Releases](https://github.com/cfnnit/OverflowWarning/releases) and extract it to any folder.
2. Run `OverflowWarning.exe`. The "Setup" checklist opens. Go through it from top to
   bottom:
   - **Install on this PC** ("Install"): copies the launcher to `%LOCALAPPDATA%\Mugimido` and creates desktop and
     Start menu shortcuts.
   - **Install WSA-Next**: "Get WSA-Next" gets WSA-Next.msi; install it ("Show install steps" shows
     the steps).
   - Turn on **Developer mode (adb)**, and download the **adb tools** (Google's official
     platform-tools).
   - **Google Play device registration**
   - **Install Path to Nowhere** (Play Store)
   - Install the **Oww graphics module** (administrator permission is asked only at the moment it
     writes to the WSA folder)
3. From then on, start the launcher from the shortcut and click "Start game".

Full instructions, troubleshooting and uninstall steps:
[User guide (English)](tools/launcher-rs/README-English.md) ·
[사용법 (한국어)](tools/launcher-rs/README-사용법.md).

### Oww features

- Shader/program cache saved to disk, so it survives WSA restarts
- ASTC textures are passed through to Android as is and decoded by a 4-thread AVX2 astcenc decoder
  (verified by comparing its output with the gfxstream decoder)
- Large decoded textures are cached on disk (up to 8 GB by default, location can be changed)
- Start options "Report 4 CPU cores" (Android sees 4 CPUs) and "Audio thread priority"
- Launcher: start/stop WSA, "Check updates", cache and graphics settings, Install Oww / Restore
  WSA-Next original
- Optional: per-second performance log (diagnostic log)

Example measurements (4-core AVX2 laptop): ASTC decoding of about 3,000 textures 50.8 s → 13.8 s;
reading a cached large texture 13 ms on average (decoding 52-237 ms); battle average 23.7 → 39.0 fps
("Report 4 CPU cores" on).

### Risk notice

"Report 4 CPU cores" and "Audio thread priority" use `adb root` to change how Android reports the CPU
and how the game's sound threads are scheduled. They do not touch the game's files, memory or
network traffic, but the game's terms of use forbid attaching programs to the app, and the
publisher may treat a non-standard environment as a reason for action against an account.
Use at your own risk.

### Disclaimer

* All game images and resources are the property of AISNO Games.
* This program is a non-commercial fan-made tool and is not affiliated with the official service.

### Feedback

Discord: https://discord.gg/H3dVYcMAyx

## For contributors

- Launcher (Rust): [tools/launcher-rs/README.md](tools/launcher-rs/README.md); the launcher ⇄ DLL
  contract: [tools/launcher-rs/SPEC.md](tools/launcher-rs/SPEC.md)
- Building Oww's ANGLE DLLs: [graphics/BUILD-mugimido.md](graphics/BUILD-mugimido.md), patch
  [graphics/patches/angle-chromium-8037-mugimido.patch](graphics/patches/angle-chromium-8037-mugimido.patch)
- Changes to WSA-Next itself (`src/`, behind `Config::kFork` in `src/support/Config.h`): the app
  never updates itself from upstream and does not check for updates automatically, stopping with the
  last Android window is on by default, and "Launch Android" opens the game when it is installed.
  `WN_FORK_BUILD` (set in `WSA-Next.vcxproj`) also turns on the features upstream reserves for its
  signed official builds (Bluetooth and Windows Hello for Android, `src/support/Signature.h`).
  Release users install upstream's WSA-Next.msi; these changes matter only when building WSA-Next.exe
  from this tree.

## Credits and licenses

- [WSA-Next](https://github.com/wesmar/wsa-next) by wesmar, MIT License ([LICENSE.md](LICENSE.md)).
  The original WSA-Next README is in [README-WSA-Next.md](README-WSA-Next.md).
- [ANGLE](https://chromium.googlesource.com/angle/angle) (BSD-3-Clause),
  [astc-encoder](https://github.com/ARM-software/astc-encoder) (Apache-2.0),
  [xxHash](https://github.com/Cyan4973/xxHash) (BSD-2-Clause). Full notices ship in the release zip as
  `LICENSE-NOTICES.txt` ([tools/launcher-rs/docs/LICENSE-NOTICES.txt](tools/launcher-rs/docs/LICENSE-NOTICES.txt)).
