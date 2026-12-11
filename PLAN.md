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

## 배포물 구성 (릴리스 zip 하나)
```
PocketNative-DLC-Kit/
  pocket-native-kit(.exe)      PC 빌드 도구 (Windows / Linux)
  template/single-game.apk     게임 없는 단일 게임 APK 틀 (CI가 소스에서 빌드, 서명 안 됨)
  LICENSE, CREDITS.md, THIRD_PARTY.md, README.md
  (실행 후 생기는 것)
  keys/            사용자가 넣는 aes_keys.txt
  signing/         첫 빌드 때 만들어지는 사용자 본인 서명 키 (지우면 기존 APK 위로 업데이트 설치 불가)
  cache/           컴파일러 다운로드, 빌드 캐시
  temp/            빌드 중 임시 파일 (끝나면 삭제)
  output/          만들어진 APK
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
- 설정 화면이 런처에만 있으면 게임 중 메뉴에서 열 수 있게 옮긴다.
- 기존 다중 게임 앱(`pocket-native.apk`)은 그대로 둔다.

### 3단계: PC 빌드 도구가 APK를 직접 만든다 (SDK 없이, Rust로)
1. 틀 APK를 연다.
2. 바이너리 매니페스트(AXML)의 문자열 풀에서 패키지 이름을
   `io.github.pocketnative.g<titleid>`로, 앱 이름을 게임 제목으로 바꾼다.
3. 아이콘: 게임 SMDH의 아이콘을 키워 틀의 `res/.../ic_launcher.png`를 같은 이름으로 교체.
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

## 결정해야 할 것
- 안드로이드에서 게임 파일과 세이브를 둘 위치: 앱 전용 저장소(앱 삭제 시 세이브도 삭제)인지,
  사용자가 고르는 폴더(앱을 지워도 세이브 유지)인지.

## 테스트
- PC: Windows, Linux에서 빌드 도구 실행 → APK 생성, AppData/TEMP에 아무것도 생기지 않는지 확인.
- 기기: 안드로이드 11 이상 64비트. 설치 → 아이콘 → 바로 실행, DLC 인식, 세이브 유지,
  두 게임 APK 동시 설치, 같은 키로 다시 빌드한 APK 덮어 설치.
- 필요한 것: 게임 ROM, DLC CIA, `aes_keys.txt` (사용자 PC에만 있음).
