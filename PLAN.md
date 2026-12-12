# 작업 계획: DLC 지원 + PC에서 게임별 APK 출력 (배포용 빌드 도구)

## 목표
배포하는 것은 **빌드 도구**다. 게임은 배포하지 않는다.
사용자는 이 도구를 받아서 **자기 게임 / DLC / 키**를 넣고 빌드한다.
결과물은 게임마다 **설치용 APK 하나**이며, 폰이나 안드로이드 게임기에 바로 설치하고
아이콘을 누르면 런처 없이 그 게임이 실행된다. DLC도 인식된다.

두 작업(DLC, 단일 APK)은 한 번에 같이 진행한다.

## 배포 원칙
1. **배포물에 넣지 않는 것:** 게임 ROM, DLC, `aes_keys.txt`, 닌텐도 시스템 파일, 서명 키.
   모두 사용자가 자기 PC에서 넣거나 도구가 사용자 PC에서 만든다.
2. **라이선스:** 원본은 MIT다. `LICENSE`와 `CREDITS.md`를 그대로 두고, 포크임을 README에 밝힌다.
   함께 넣는 서드파티 바이너리/크레이트의 라이선스를 `THIRD_PARTY.md`에 정리한다.
3. **사용자 PC에 아무것도 설치하지 않아도 되게:** 안드로이드 SDK, Java, Docker 없이
   빌드 도구 하나로 APK까지 나와야 한다.
4. **포터블:** 도구는 AppData, `%TEMP%`, 홈 아래 숨김 폴더, 레지스트리에 아무것도 쓰지 않는다.
   설정, 캐시, 컴파일러 다운로드, 서명 키, 로그는 모두 **실행파일 옆 폴더**에 둔다.
   임시 파일은 실행파일 옆 `temp/`에 만들고 끝나면 지운다. 다음 실행 때 남은 것을 먼저 정리한다.
   실행파일 폴더에 쓸 수 없으면(Program Files 등) 다른 폴더로 옮겨 실행하라고 안내한다.

## 필수 요구사항
### 한글 경로·한글 파일명
- 빌드 도구는 `C:\게임\포켓몬 알파 사파이어.3ds` 같은 한글 경로/파일명을 그대로 읽고 써야 한다.
- 원칙: 경로는 끝까지 `Path`/`OsStr`로 다룬다. `to_str().unwrap()`, `to_string_lossy()`로 바꿔서 다시
  경로로 쓰는 곳을 모두 찾아 고친다. Windows에서는 Rust 표준 라이브러리가 유니코드 API를 쓰므로 기본은 안전하다.
- 위험 지점과 대응:
  - 외부 프로그램(다운로드한 컴파일러/링커 등) 호출 인자: 가능하면 작업 파일은 `temp/` 안의
    ASCII 이름(예: `temp/job-0001/game.3ds`)으로 복사·링크해서 넘긴다. 사용자가 고른 원본 경로는 읽기만 한다.
  - `.bat`/`.ps1` 스크립트: 코드페이지 문제를 피하도록 `chcp 65001`, PowerShell은 UTF-8 지정.
    가능하면 스크립트 대신 실행파일이 직접 처리.
  - 실행파일 자체가 한글 폴더에 있는 경우(`D:\도구\PocketNative\`)도 동작해야 한다.
  - 로그·설정 파일은 UTF-8로 쓴다.
  - APK 안의 파일 이름은 모두 ASCII 고정(`game.3ds`, `dlc/<titleid>/...`)이라 기기 쪽 문제는 없다.
  - 출력 APK 파일 이름은 게임 제목(한글 가능)으로, Windows 금지 문자(`\/:*?"<>|`)만 바꾼다.
- 테스트: 한글 폴더 안의 도구 + 한글 이름 게임/DLC로 Windows와 Linux에서 빌드.

### 앱 아이콘과 이름 = 3DS 홈 메뉴의 것
- 3DS 게임의 아이콘·제목은 ROM 안의 SMDH(ExeFS의 `icon`)에 있다: 48x48 큰 아이콘, 언어 16개의 제목.
- `kit/src/games.rs`에 이미 SMDH 읽기와 48x48 아이콘 디코딩(`decode_icon`)이 있다. 지금은
  **복호화된 게임만** 읽고 영어 제목만 쓴다 → 암호화된 게임과 CIA도 `aes_keys.txt`로 풀어서 읽게 확장.
- 아이콘: 48x48을 안드로이드 크기(mdpi 48 ~ xxxhdpi 192)로 키워 PNG로 넣는다.
  기본은 픽셀이 뭉개지지 않는 정수배 확대 + 약간의 부드러운 보간(선택 가능).
  안드로이드 적응형 아이콘 틀에서 잘리지 않게 여백 처리.
- 앱 이름: SMDH의 한국어 제목(언어 번호 7, 0부터 셈)이 있으면 그것, 없으면 일본어/영어 순.
  기기 언어별로 다르게 보이게 여러 언어 제목을 모두 넣는 것도 가능(선택).
- **사용자가 제목을 정할 수 있다:** 빌드 도구의 게임 목록에서 게임마다 "앱 이름" 칸을 둔다.
  기본값은 위 자동 제목이고, 사용자가 고치면 그 이름이 앱 이름과 출력 APK 파일 이름이 된다.
  한글·특수문자 가능. 고친 이름은 실행파일 옆 설정 파일(UTF-8)에 게임 ID별로 저장해 다음 빌드에도 유지.
  "자동으로 되돌리기" 버튼 제공.
- (선택) 아이콘도 사용자가 PNG로 바꿀 수 있게 "아이콘 바꾸기" 버튼.
- 이름을 바꾼 뒤 다시 빌드한 APK를 덮어 설치하면 세이브는 유지된다(패키지 이름은 게임 ID 기준이라 그대로).

## 배포물 구성
릴리스(`.github/workflows/release.yml`, `v*` 태그를 올리면 자동)에 올라가는 것:
```
pocket-native-kit.exe / pocket-native-kit   PC 빌드 도구. 키트 전체(스크립트, bin/3dsrecomp,
                                            bin/single-game.apk 틀)를 품고 있음
pocket-native-bin-<ver>-windows.zip / -linux.tar.gz   update 스크립트용 bin
README.md
```
실행하면 exe 옆에 `Pocket Native kit/` 폴더를 풀고 그 안에만 쓴다:
```
Pocket Native kit/
  bin/            3dsrecomp, single-game.apk (틀)
  toolchain/      첫 빌드 때 받는 zig (C 컴파일러)
  signing/        첫 빌드 때 만들어지는 사용자 본인 서명 키 (지우면 기존 APK 위로 업데이트 설치 불가)
  cache/          다운로드(work), 빌드 캐시
  temp/           빌드 중 임시 파일 (빌드 끝·종료 때 비움, 시작 때 남은 것 정리)
  kit.txt, names.txt   설정, 게임별 앱 이름
  build/          만들어진 APK (기본값, 바꿀 수 있음)
```

## 구조 분석 요약
- **DLC 없음:** `engine/core/src/services/misc.rs` 66행 부근 `am:app` DLC 명령이 모두
  "타이틀 없음"을 돌려준다. `engine/core/src/services/fs.rs`에 SD 미디어와 DLC 타이틀
  (`0004008C xxxxxxxx`) 열기가 없다. 그래서 ROM에 DLC를 합쳐도 게임이 못 찾는다.
- **APK 빌드:** `scripts/android/make_apk.sh`가 SDK 도구(aapt2, d8, zipalign, apksigner, keytool)로
  만든다. 매니페스트의 `@PACKAGE@`, `@LABEL@`을 채운다. 사용자 PC에는 이 도구들이 없다.
- **안드로이드 앱:** `scripts/android/java/.../Launcher.java`(목록) → `Game.java`(NativeActivity,
  `"game"` extra로 게임 폴더를 받음) → `android/src/lib.rs`가 `game.3ds`, `sysdata/`, `data/`와
  `code/<title id>.so`를 읽는다. 엔진(`engine/`)은 리눅스판과 같다.
- **포터블 위반 지점:** `kit/src/jobs.rs:77`(LOCALAPPDATA / ~/.local/share),
  `recompiler/src/build.rs:227`(LOCALAPPDATA / ~/.cache), 여러 곳의 `std::env::temp_dir()`
  (`kit/src/jobs.rs`, `recompiler/src/kit.rs`, `compile.rs`, `shaders.rs`).

## 작업 단계

### 1단계: DLC를 엔진에서 지원 (리눅스·안드로이드 공통)
- 빌드 도구가 DLC CIA를 복호화해 `dlc/<titleid>/tmd`와 `dlc/<titleid>/<contentid>.app`로 정리한다.
- `misc.rs`: `am:app`의 `GetDLCContentInfoCount`, `FindDLCContentInfos`, `ListDLCContentInfos`,
  `GetDLCTitleInfos`, `GetPatchTitleInfos`가 TMD 정보를 돌려준다. DLC가 없으면 기존 동작.
  필요하면 `am:u`/`am:net`도 같은 데이터로.
- `fs.rs`: 타이틀 ID + 콘텐츠 인덱스로 DLC RomFS를 여는 아카이브 경로 구현
  (Citra/Azahar `archive_ncch.cpp` 참고). media type 1 + `0004008C...`를 배치된 DLC로 연결.
- 업데이트 데이터(`0004000E...`)도 같은 구조로 넣을 수 있게 열어 둔다.

### 2단계: 단일 게임 APK 틀 (CI에서 빌드해 배포물에 포함)
- `AndroidManifest.single.xml`: MAIN/LAUNCHER가 새 `SingleGame` 액티비티. `Launcher`, `Builder`,
  업데이트 권한(INTERNET, REQUEST_INSTALL_PACKAGES) 제외. 패키지/이름은 자리표시값
  (나중에 빌드 도구가 바꿀 수 있도록 충분히 긴 문자열).
- `SingleGame.java`: 첫 실행이면 APK 안의 게임 파일을 앱 저장소로 꺼내고(진행 표시),
  끝나면 `Game`을 `"game"` extra와 함께 바로 시작. 이후 실행은 바로 게임.
- 게임 코드는 APK 안의 `lib/arm64-v8a/libgame.so`를 엔진이 직접 불러오게 `lib.rs`를 고친다
  (지금은 `code/<title id>.so`).
- 설정 화면: 화면 배치(Display > Layout: 상하, 큰 화면 하나, 좌우 등), 화면비, 해상도, 조작, 터치 버튼 편집은
  이미 **게임 중 메뉴**(화면의 Menu 버튼 또는 뒤로 버튼)에 있고 게임별로 저장된다 → 그대로 쓴다.
  런처의 **Device** 화면에만 있는 것(화면 방향, 터치 컨트롤 켜기/끄기, 두 화면 기기(AYN Thor, RG DS)에서
  아래 화면을 두 번째 디스플레이로 보낼지, 로그 복사)은 게임 중 메뉴의 새 "Device" 항목으로 옮긴다.
- 두 화면 기기: `SecondScreen.java`는 기기 이름을 보지 않고 "앱이 뜬 화면이 아닌 다른 디스플레이"를 찾아
  3DS 화면 하나를 보낸다 → 안드로이드가 아래 화면을 별도 디스플레이로 보여 주는 기기면 자동으로 상하단 분리.
  단일 APK에서는 첫 실행부터(설정 없이) 이 동작이 켜져 있어야 한다.
  - Retroid Pocket 듀얼 화면 기기 등 공식 목록에 없는 기기는 실기 테스트 필요.
  - 앱이 아래 화면에서 실행되면 위/아래가 뒤바뀔 수 있다 → 디스플레이 크기/ID로 위 화면을 판단하거나,
    게임 중 메뉴의 "Swapped" 배치로 바로잡고 저장.
  - 디스플레이가 둘 이상이면 첫 번째 다른 디스플레이를 고르므로(HDMI 연결 등), 고르는 방법 보강 검토.
- (선택) 빌드 도구에서 게임별 **기본 화면 배치**를 골라 APK에 넣는다. 첫 실행부터 그 배치로 시작하고,
  이후에는 게임 중 메뉴에서 바꾼 값이 우선.
- (선택) 게임 중 메뉴 한국어화: 메뉴 글꼴에 한글이 있는지 확인 필요.
- 기존 다중 게임 앱(`pocket-native.apk`)은 그대로 둔다.

### 3단계: PC 빌드 도구가 APK를 직접 만든다 (SDK 없이, Rust로)
1. 틀 APK를 연다.
2. 바이너리 매니페스트(AXML)의 문자열 풀에서 패키지 이름을
   `io.github.pocketnative.g<titleid>`로, 앱 이름을 게임 제목으로 바꾼다.
3. 아이콘·이름: 위 "앱 아이콘과 이름" 참고. 틀의 `ic_launcher.png`들을 같은 이름으로 교체.
4. 추가: `lib/arm64-v8a/libgame.so`(압축 없음, 16KB 정렬 — 안드로이드 15 대응),
   `assets/game/`에 `game.3ds`, `sysdata/`, `dlc/`(압축 없음).
5. zip 정렬(zipalign과 같은 처리)과 APK 서명 v2/v3를 Rust로 구현.
6. 서명 키: 처음 한 번 `signing/`에 사용자 본인 키를 만들어 계속 재사용.
7. 4GB 넘는 게임: zip64와 기기 설치 한계를 확인하고, 안 되면 명확한 오류 메시지.
- 빌드 도구 화면: 게임 선택, DLC CIA 추가(게임별 여러 개), 키 위치, "APK로 출력" 체크,
  결과 폴더 열기. 명령줄은 `--apk`, `--dlc <파일>`.

### 4단계: 포터블화
- 위 "포터블 위반 지점"을 모두 실행파일 기준 경로로 바꾼다.
- 시작할 때 `TEMP`/`TMP`를 `temp/`로 돌려서 라이브러리가 몰래 쓰지 못하게 한다.
- 종료 시와 다음 시작 시 `temp/` 정리.

### 5단계: 배포 준비
- GitHub Actions: Windows/Linux 빌드 도구 + 틀 APK를 빌드해 릴리스 zip 하나로 묶는다.
- README(한국어/영어): 준비물(자기 게임, `aes_keys.txt`), 사용법, 설치 방법
  (출처를 알 수 없는 앱 허용), 저작권 안내(본인 소유 게임만, 결과 APK 배포 금지).

## 결정된 것
- 안드로이드 저장 위치: **앱 전용 저장소** (게임 파일, DLC, 세이브, 셰이더 캐시). 앱을 지우면 세이브도 지워진다는 것을 README에 안내.
- 셰이더 미리 만들기(Precache shaders): 기존처럼 첫 실행 때 기기에서 만든다(셰이더는 기기 GPU/드라이버마다 달라 PC에서 미리 만들 수 없음). 빌드 도구에서 켜고 끌 수 있게 유지.
  - 켜면 PC는 셰이더 재료/목록만 APK에 넣고(용량 증가 거의 없음), 기기는 첫 실행 때 한 번 만들어 저장한다.
  - README와 빌드 도구 화면(체크박스 옆 설명)에 안내: **"저사양 기기에서 쓸 거라면 이 옵션을 켜 주세요.
    첫 실행 때 한 번 몇 분 기다리는 대신, 게임 중 끊김이 줄어듭니다."**
- "Build games only": APK 출력에서는 의미가 없으므로, "APK로 출력"을 켜면 꺼지고 비활성화.

## 진행 상황
- 2026-12-11: 계획 확정. 구현은 사용자의 주간 사용량 리셋(2026-12-12) 후 시작.
- 아직 정할 것(선택 기능): 기본 화면 배치, 게임 중 메뉴 한국어화, 아이콘 바꾸기.
- 실기 테스트: 사용자가 Retroid Pocket 듀얼 화면 기기(듀오 라이트) 보유 → 두 화면 테스트 담당.
- 2026-12-12: 1~4단계 구현.
  - 엔진: `services/dlc.rs`, `am:app` DLC 명령, `fs.rs`의 SD + `0004008C` RomFS 열기.
    APK 안의 `game.3ds`를 바로 매핑하는 ROM 창 파일(`zakuro_fs::rom_window`).
  - 3dsrecomp: `--dlc`(CIA 복호화 → `dlc/<TID>/tmd`, `<idx>.romfs`), `--apk`, `--apk-name`,
    `--apk-template`, `--signing`. `apk.rs`가 SDK 없이 zip·정렬·매니페스트·아이콘·v2 서명(ECDSA P-256).
  - 안드로이드: `SingleGame.java`(첫 실행 때 데이터 풀기 → `Game` 실행), `AndroidManifest.single.xml`,
    `make_template.sh`.
  - 키트 창: 한글 글꼴, 게임별 DLC·앱 이름, APK 체크박스, 셰이더 안내 문구, 포터블 경로.
  - CI: `release.yml`이 틀 APK와 키트를 빌드해 릴리스에 올림.
  - 남은 것: 실제 템플릿 빌드 확인(CI 첫 실행), 실기 테스트, 4GB 넘는 ROM 안내.
- 성능 메모(프리티 리듬 시리즈): 레트로이드 에뮬에서 크게 끊기고 **음성이 나올 때 특히** 심함.
  음성은 AAC로 보이며 DSP의 AAC 디코딩(`dsp_aac.rs` 주변)이 의심 지점. 실기에서 이 포트로
  먼저 재 보고, 끊기면 AAC 디코딩을 별도 스레드/미리 디코딩하는 쪽을 검토.

## 테스트
- PC: Windows, Linux에서 빌드 도구 실행 → APK 생성, AppData/TEMP에 아무것도 생기지 않는지 확인.
- 기기: 안드로이드 11 이상 64비트. 설치 → 아이콘 → 바로 실행, DLC 인식, 세이브 유지,
  두 게임 APK 동시 설치, 같은 키로 다시 빌드한 APK 덮어 설치.
- 필요한 것: 게임 ROM, DLC CIA, `aes_keys.txt` (사용자 PC에만 있음).

## Open issues (2026-12-12, tested on a Retroid Pocket Duo Lite, Adreno 610)

- Super Robot Wars BX (0004000000127900, Korean patch, fine on Azahar to
  the end): FIXED by its New 3DS mode, which its profile now turns on.
  Before, entering a battle, thread3 always branches from 0x0011DDFC to
  0xAEBEDF04, other threads with pixel-like garbage after it; the software
  renderer and every GPU switch go black or crash too. The engine's writes
  traced (env.txt RUST_LOG gsp/fs trace) show nothing writing low memory but
  a 2.3 MB romfs table read to 0x397C1C. Next: the user's code.bin, to see
  what 0x0011DDFC loads.
- PriPara / Pretty Rhythm: presses reach the game in 10-25 ms, the sound is
  heard 130-200 ms after it is written on AAudio's usual path, about 90 ms on
  the low-latency one; the player still has to press about half a second
  early. Next: try the low-latency path held (a1865f8), then a judgement
  patch from code.bin if needed.
- Pretty Rhythm: My Deco Rainbow Wedding flickers with the speed hacks on
  (its profile turns them off).
- The interpreter shows no top screen in BX.
