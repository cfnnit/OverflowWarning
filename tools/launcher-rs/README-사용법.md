Overflow Warning 사용법
======================

무기미도(Path to Nowhere)를 PC의 WSA-Next(Windows용 Android)에서 더 부드럽게 돌리기 위한
비공식 팬 메이드 런처입니다. "Oww"는 이 프로젝트가 만든 그래픽 모듈(DLL)을 뜻하고,
"WSA-Next 원본"은 WSA-Next에 원래 들어 있던 파일을 뜻합니다.


1. 필요한 것
------------
- Windows 11 64비트, 버전 21H2 이상
  (WSA-Next에는 Windows 10용 구버전 빌드와 ARM PC(Snapdragon X)용 미리보기판도 있지만,
  Overflow Warning은 Windows 11 x64에서만 시험했습니다. ARM PC에서는 Oww를 쓸 수 없습니다.)
- BIOS/UEFI에서 CPU 가상화(Intel VT-x / AMD SVM)가 켜져 있어야 합니다 (가상 머신 플랫폼에 필요).
- AVX2를 지원하는 CPU (대부분의 최근 CPU. 일부 저가형 Pentium/Celeron은 제외). 없으면 Oww는 못 쓰고 WSA-Next 원본으로만 실행됩니다.
- 디스크 여유 공간 (무엇이 어디에 쌓이는지):
    - Android 데이터 (게임 포함)   항상 C: (%LOCALAPPDATA%\Packages 아래)        약 15 GB 이상
    - Oww 텍스처 캐시              기본 C:, 옮길 수 있음                        기본 최대 8 GB (끔/4/8/12/32 GB)
    - 셰이더 캐시                  기본 C:, 옮길 수 있음                        수백 MB
    - WSA-Next 이미지              WSA-Next를 설치한 드라이브 (기본 C:)          3~4 GB
  전부 C:에 두면 C:에 약 30 GB가 필요합니다. 두 캐시가 쌓일 곳은 고급 설정 › 캐시 › 캐시 위치에서
  D: 같은 다른 드라이브로 바꿀 수 있습니다 (아래 4번).
- Google 계정 (Play 스토어에서 게임을 받기 위해)


2. 설치 순서
------------
(1) WSA-Next 설치
    ① 받기: https://github.com/wesmar/wsa-next/releases/latest 에서 받습니다.
       - WSA-Next.msi (설치 프로그램): 보통은 이것을 받으세요. 나중에 WSA-Next 창의
         「Update app」으로 WSA-Next 새 버전을 몇 초 만에 받을 수 있습니다.
       - WSA-Next.zip (설치 없이 쓰는 휴대용 판): 압축을 풀고 WSA-Next.exe 를 실행합니다.
         이 판에서는 업데이트 버튼이 릴리스 페이지만 열어 줍니다.
    ② WSA-Next.msi 를 실행합니다. WSA-Next가 C:\Program Files\WSA-Next 에 설치됩니다.
    ③ WSA-Next를 열고 「Install」을 누릅니다. 관리자 권한을 묻는 창이 뜨면 「예」.
       WSA-Next가 Android 15 이미지를 직접 내려받고 검사한 뒤 설치합니다.
    ④ "개발자 모드"와 "가상 머신 플랫폼(Virtual Machine Platform)"을 켜겠냐고 물으면 허락하세요.
       이때 Windows가 한 번 다시 시작합니다.
       (이건 Windows 설정의 개발자 모드입니다. 아래 (4)의 「개발자 모드 (adb)」는 WSA 안의
       다른 설정이고, 새로 설치한 WSA에서는 꺼져 있습니다.)
    ⑤ 첫 시작은 몇 분 걸립니다. 정상이에요.
       Android가 새 휴대폰처럼 기본 앱과 데이터를 처음 준비하기 때문에 팬이 한동안 돌 수 있습니다.
       WSA 설정의 앱 목록은 Android가 다 켜질 때까지 "0 apps found"로 보이다가 앱이 하나씩 나타납니다
       (YouTube가 가장 마지막). 다음부터는 몇 초면 켜집니다.
    ⑥ 잘 됐는지 확인: Android 앱이 보통 Windows 창처럼 열리고, 시작 메뉴에 Android 앱과
       "Android Settings", "Android Files"가 보이면 성공입니다. 시계 옆 알림 영역에 WSA-Next
       아이콘도 생깁니다.
    알아 두면 좋은 것:
    - 설치 위치: 기본 C:\Program Files\WSA-Next. Android 데이터(앱, 게임, 계정)는 설치 위치와
      상관없이 C:의 %LOCALAPPDATA%\Packages 아래에 저장됩니다.
    - Microsoft Store판 WSA가 이미 있으면 WSA-Next로 바뀌고, Android 앱과 데이터는 그대로 남습니다.
    - 다운로드가 중간에 끊겨도 다음에 이어서 받습니다. 설치가 끝나기 전에는 이전 상태가 그대로 유지됩니다.
    - ARM PC에서 x64용 WSA-Next를 실행하면 WSA-Next가 WSA-Next-arm64.msi 를 쓰라고 알려 줍니다.
      Oww는 x64 전용이라 ARM PC에서는 쓸 수 없습니다. ARM PC에서는 런처의 「Oww 설치」를 누르지 마세요.
    - 그 밖의 WSA-Next 문제는 WSA-Next 쪽 이슈 페이지에 물어보세요:
      https://github.com/wesmar/wsa-next/issues

(2) Overflow Warning 압축 풀고 실행
    https://github.com/cfnnit/OverflowWarning/releases 에서 OverflowWarning-v<버전>.zip 을 받아
    아무 폴더에 풀고 OverflowWarning.exe 를 실행합니다.
    (dll 폴더는 exe 옆에 그대로 두세요.)

(3) "이 PC에 설치"
    첫 화면의 체크리스트 맨 위 버튼입니다. 런처가 %LOCALAPPDATA%\Mugimido 로 복사되고,
    바탕 화면과 시작 메뉴에 "Overflow Warning" 바로가기가 생긴 뒤 다시 시작합니다.
    이후에는 바로가기로 실행하세요. 압축을 푼 폴더는 지워도 됩니다.

(4) 첫 실행 체크리스트를 위에서부터 차례로
    - 개발자 모드 (adb): 「켜기」
    - adb 도구: 「받기」 (Google 공식 도구, 약 15 MB)
    - Google Play 기기 등록:
      Google 입장에서 새로 설치한 WSA-Next는 "인증되지 않은 새 기기"입니다. 한 번 등록해야
      Play 스토어가 제대로 동작합니다.
      ① 「등록 시작」을 누릅니다. 기기 ID가 클립보드에 복사되고, Google 등록 페이지
         (https://www.google.com/android/uncertified)가 브라우저에 열립니다.
         (WSA-Next의 Windows 알림 "Register this PC with Google Play"를 눌러도 똑같습니다.)
      ② Google 계정으로 로그인 → 기기 ID 붙여넣기 (Ctrl+V) → 「Register」
      ③ 몇 분 기다린 뒤 Play 스토어를 열어 로그인합니다.
         Chrome, WebView, Play 스토어는 그다음에 알아서 최신 버전으로 업데이트됩니다.
      ④ 런처에서 「완료했어요」 체크
      막힐 때:
      · 등록 전에 로그인하면 거절될 수 있고, Google이 "새 Android 기기에서 로그인" 보안 메일을
        보낼 수도 있습니다. 둘 다 새 기기에 대한 Google의 평소 반응입니다. 먼저 등록하고 다시 로그인하세요.
      · 등록했는데도 "인증되지 않은 기기" 화면이 계속 나오면: WSA-Next 창 메뉴
        Android › Google Play › Refresh Google Play check 를 누른 뒤 Play 스토어를 다시 여세요.
        (이걸 안 하면 Play 서비스가 Google에 다시 확인할 때까지 며칠 걸릴 수 있습니다.)
        방금 등록했다면 Google 쪽에서 아직 처리 중일 수 있으니, 두 번 등록하기 전에 잠시 뒤 다시 눌러 보세요.
      · Play 스토어에 "Updating Google Play for you … Couldn't finish the update"가 떠도 등록하면 해결됩니다.
      · WSA-Next를 업데이트하면 등록이 유지되지만, 지우고 새로 설치하면 새 기기라서 다시 등록해야 합니다.
    - 무기미도 설치: 「WSA 켜고 확인」 → 「Play 스토어에서 설치」 → 설치가 끝나면 「다시 확인」
    - Oww 그래픽 모듈: 「Oww 설치」 (WSA가 켜져 있으면 끄고, 관리자 권한 확인 창이 뜨면 「예」)

(5) 게임 실행
    모든 항목에 초록색 체크가 뜨면 메인 화면에서 「게임 실행」을 누르면 됩니다.


3. 메인 화면
------------
- 게임 실행: Android를 켜고(꺼져 있으면) 게임을 시작합니다. 처음엔 1~3분 걸릴 수 있습니다.
- WSA 켜기 / WSA 끄기: Android만 켜거나 끕니다. 게임을 다 하면 「WSA 끄기」로 메모리를 돌려받으세요.
- 업데이트 확인: 런처 새 버전과 WSA-Next / Android 새 버전이 있는지 알려 줍니다 (자동으로 받지는 않음).
- 왼쪽 아래 Discord 아이콘: 피드백 서버로 갑니다.
- 오른쪽 아래 고급 설정: 아래 4번.


4. 고급 설정
------------
- 시작 옵션: 「4코어로 인식」(전투 프레임이 크게 오름), 「소리 스레드 우선순위」(소리 끊김 줄임). 기본으로 켜져 있습니다.
- 상태: WSA, 그래픽 모듈(Oww / WSA-Next 원본), WSA-Next 버전 등.
- 캐시: 셰이더 캐시 켜기/끄기, 텍스처 캐시 크기(끔 / 4GB / 8GB / 12GB / 32GB, 기본 8GB),
  사용량 막대, 비우기 (WSA가 꺼져 있을 때만).
  캐시 위치: 두 캐시(셰이더, 텍스처)가 쌓일 폴더를 D: 같은 다른 드라이브로 바꿉니다.
  WSA를 끈 상태에서 「위치 변경…」으로 폴더를 고르세요 (「기본으로」는 원래 위치로 되돌립니다).
  캐시 파일은 옮기지 않습니다. 새 위치에서는 캐시가 비어 있는 상태로 시작해 게임을 하면서 다시 쌓이므로,
  처음 몇 번은 로딩이 조금 느릴 수 있습니다. 예전 위치의 캐시(기본: %LOCALAPPDATA%\WSA-Next 안의
  angle-blob-cache, angle-texture-cache)는 「지우고 바꾸기」로 지우거나 「그대로 두고 바꾸기」로 남길 수 있습니다.
  다음에 WSA가 켜질 때부터 새 위치를 씁니다.
- 그래픽 설정: ASTC 관련 세부 옵션. 잘 모르면 그대로 두세요.
- 관리: Oww 설치 / WSA-Next 원본으로 복원.
- 런처: 배경 그림 바꾸기 (원하는 그림 파일을 직접 고르세요. 그림은 복사하지 않고 경로만 기억합니다),
  처음 설정 다시 확인, 버전과 안내문.
  언어: 자동 / 한국어 / English (자동은 Windows 표시 언어를 따름, 바로 적용).

설정은 다음에 WSA가 켜질 때 적용됩니다.


5. 문제 해결
------------
- WSA가 안 꺼질 때: 런처가 "관리자 명령 프롬프트에서 실행할 명령"(taskkill /F /PID 숫자)을 보여 줍니다.
  시작 메뉴에서 "cmd" 검색 → 관리자 권한으로 실행 → 그 명령을 붙여넣고 Enter.
- 소리가 끊길 때: 브라우저, 녹화 프로그램 등 무거운 프로그램을 닫아 보세요.
  「소리 스레드 우선순위」가 켜져 있는지도 확인하세요.
- C: 용량이 부족할 때: 고급 설정 › 캐시에서 텍스처 캐시 크기를 줄이거나(4GB 또는 끔),
  「캐시 위치」를 D: 같은 다른 드라이브로 바꾸세요. 크기만 줄이거나 끄면 이미 쌓인 캐시는 그대로 남으니,
  WSA를 끈 상태에서 텍스처 캐시(필요하면 셰이더 캐시도)의 「비우기」를 눌러야 바로 공간이 생깁니다.
  캐시 위치를 바꿀 때는 「지우고 바꾸기」를 골라야 C:의 예전 캐시가 지워집니다.
  Android 데이터(게임 포함)는 항상 C:에 남습니다.
- WSA-Next를 업데이트하거나 다시 설치한 뒤: 그래픽이 WSA-Next 원본으로 돌아갑니다.
  고급 설정 › 관리에서 「Oww 설치」를 다시 누르세요.
- 화면이 이상하거나 게임이 안 켜질 때: 고급 설정 › 관리 › 「WSA-Next 원본으로 복원」으로 원래대로
  돌린 뒤 비교해 보고, 아래 Discord로 알려 주세요.
- WSA-Next를 지우고 싶을 때: WSA-Next 창의 File › Uninstall. Android 데이터를 남기는 쪽(Keep Android data)을
  고르면 앱과 게임 데이터가 남아 다음 설치 때 그대로 쓰이고, 전부 지우는 쪽(Remove everything)을 고르면 함께 지워집니다.
  단, Oww의 캐시(캐시 위치 안의 angle-blob-cache, angle-texture-cache), 설정 파일
  (%LOCALAPPDATA%\WSA-Next\mugimido.ini), 런처 폴더(%LOCALAPPDATA%\Mugimido)는 WSA-Next가 지우지 않습니다.
  먼저 런처에서 두 캐시를 「비우기」로 비우거나, 이 폴더들을 직접 지우세요.


6. 피드백
---------
Discord: https://discord.gg/H3dVYcMAyx


7. 위험 안내
------------
- 「4코어로 인식」과 「소리 스레드 우선순위」는 Android의 adb root 기능을 잠깐 사용합니다.
- 게임 파일은 건드리지 않지만, 비공식 도구이므로 계정 관련 위험이 0이라고 말할 수는 없습니다.
  사용은 본인 판단과 책임입니다.


* 모든 게임 이미지 및 리소스의 저작권은 AISNO Games에 있습니다.
* 본 프로그램은 비영리 목적의 팬 메이드 도구이며, 공식 서비스와 무관합니다.
