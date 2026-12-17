# Overflow Warning

* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.

**Overflow Warning**은 무기미도(Path to Nowhere)를 Windows의
[WSA-Next](https://github.com/wesmar/wsa-next)(Windows용 Android)에서 더 부드럽게 돌리기 위한
비공식 팬 메이드 런처입니다. **Oww**는 이 프로젝트가 만든 그래픽 모듈(ANGLE DLL)입니다.
게임 파일이나 그림은 들어 있지 않고 수정하지도 않습니다. 게임 개발사·배급사, Microsoft, Google,
WSA-Next 프로젝트와 관계없습니다.

## 필요한 것

- Windows 11 64비트 (21H2 이상, x64 PC. ARM PC에서는 Oww를 쓸 수 없습니다)
- BIOS/UEFI에서 CPU 가상화(Intel VT-x / AMD SVM) 켜짐
- AVX2를 지원하는 CPU (없으면 WSA-Next 원본으로만 실행됩니다)
- C: 여유 공간 약 30 GB (캐시는 다른 드라이브로 옮길 수 있습니다)
- Google 계정 (Play 스토어에서 게임을 받기 위해)

## 받기와 설치

[Releases](https://github.com/cfnnit/OverflowWarning/releases)에서 `OverflowWarning-v<버전>.zip`을
받아 풀고 `OverflowWarning.exe`를 실행하면 "처음 설정" 체크리스트가 나머지를 안내합니다.
자세한 설명, 문제 해결, 제거 방법은 [사용법 (한국어)](tools/launcher-rs/README-사용법.md)에 있습니다.
런처 화면은 한국어와 영어를 지원합니다.

## Oww 기능

- 셰이더/프로그램 캐시를 디스크에 저장해 WSA를 다시 켜도 유지
- ASTC 텍스처를 4스레드 AVX2 디코더로 처리하고, 디코드한 큰 텍스처를 디스크에 캐시 (기본 최대 8 GB)
- 「4코어로 인식」과 「소리 스레드 우선순위」 시작 옵션
- 런처: WSA 켜기/끄기, 업데이트 확인, 캐시·그래픽 설정, Oww 설치 / WSA-Next 원본으로 복원

측정 예 (4코어 AVX2 노트북, 「4코어로 인식」 켬): 전투 평균 23.7 → 39.0 fps.

## 위험 고지

「4코어로 인식」과 「소리 스레드 우선순위」는 `adb root`로 Android가 CPU를 알리는 방식과 게임 소리
스레드의 스케줄링을 바꿉니다. 게임의 파일, 메모리, 네트워크는 건드리지 않지만, 게임 이용 약관은 앱에
프로그램을 덧붙이는 것을 금지하고 있고 배급사가 표준이 아닌 환경을 계정 조치의 이유로 볼 수도 있습니다.
사용에 따른 책임은 본인에게 있습니다.

## 피드백

Discord: https://discord.gg/H3dVYcMAyx

## English

**Overflow Warning** is an unofficial, non-commercial fan-made launcher that runs Path to Nowhere
(무기미도) more smoothly on [WSA-Next](https://github.com/wesmar/wsa-next) (Android for Windows).
**Oww** is this project's graphics module (ANGLE DLLs). It contains no game files or pictures and
does not modify them. It is not affiliated with the game's developer or publisher, Microsoft, Google
or the WSA-Next project.

- **Requirements**: Windows 11 64-bit (21H2+, x64; no Oww on ARM), CPU virtualization enabled, an
  AVX2 CPU (otherwise WSA-Next original files only), about 30 GB free on C:, a Google account.
- **Install**: download `OverflowWarning-v<version>.zip` from
  [Releases](https://github.com/cfnnit/OverflowWarning/releases), extract it and run
  `OverflowWarning.exe`; the "Setup" checklist guides you. Full guide:
  [User guide (English)](tools/launcher-rs/README-English.md). The launcher UI is in Korean and English.
- **Oww features**: disk shader cache, 4-thread AVX2 ASTC decoding with a disk texture cache, the
  start options "Report 4 CPU cores" and "Audio thread priority", and launcher tools for WSA, caches,
  settings and installing / restoring the graphics DLLs.
- **Risk notice**: "Report 4 CPU cores" and "Audio thread priority" use `adb root` to change how
  Android reports the CPU and how the game's sound threads are scheduled. They do not touch the
  game's files, memory or network traffic, but the game's terms of use forbid attaching programs to
  the app, and the publisher may treat a non-standard environment as a reason for action against an
  account. Use at your own risk.
- **Feedback**: Discord https://discord.gg/H3dVYcMAyx

### Disclaimer

* All game images and resources are the property of AISNO Games.
* This program is a non-commercial fan-made tool and is not affiliated with the official service.

## For contributors

- Launcher (Rust): [tools/launcher-rs/README.md](tools/launcher-rs/README.md), launcher ⇄ DLL
  contract: [tools/launcher-rs/SPEC.md](tools/launcher-rs/SPEC.md)
- Oww's ANGLE DLLs: [graphics/BUILD-mugimido.md](graphics/BUILD-mugimido.md)
- WSA-Next itself (`src/`): this tree's changes sit behind `Config::kFork` (`src/support/Config.h`)
  and `WN_FORK_BUILD` (`WSA-Next.vcxproj`, enables upstream's signed-build features in
  `src/support/Signature.h`). They matter only when building WSA-Next.exe from this tree; release
  users install upstream's WSA-Next.msi.

## Credits and licenses

- [WSA-Next](https://github.com/wesmar/wsa-next) by wesmar, MIT License ([LICENSE.md](LICENSE.md)).
  The original WSA-Next README is in [README-WSA-Next.md](README-WSA-Next.md).
- [ANGLE](https://chromium.googlesource.com/angle/angle) (BSD-3-Clause),
  [astc-encoder](https://github.com/ARM-software/astc-encoder) (Apache-2.0),
  [xxHash](https://github.com/Cyan4973/xxHash) (BSD-2-Clause). Full notices ship in the release zip as
  `LICENSE-NOTICES.txt` ([tools/launcher-rs/docs/LICENSE-NOTICES.txt](tools/launcher-rs/docs/LICENSE-NOTICES.txt)).
