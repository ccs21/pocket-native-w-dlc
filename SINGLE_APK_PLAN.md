# 단일 게임 APK 계획

## 목표
게임 하나 = APK 하나. 설치하고 아이콘을 누르면 Pocket Native 런처를 거치지 않고
바로 그 게임이 실행된다. (바로가기 방식은 쓰지 않는다.)
DLC 지원(`DLC_PLAN.md`)과 함께 동작해야 한다.

> 결과 APK에는 게임 ROM이 들어간다. 본인 기기 전용이며 배포하지 않는다.

## 지금 구조 (분석 결과)
- APK 만드는 스크립트: `scripts/android/make_apk.sh`, `build.sh`, `Containerfile`.
  `AndroidManifest.xml`의 `@PACKAGE@`, `@LABEL@`, `@VERSION@`을 이 스크립트가 채운다.
  → 패키지 이름과 앱 이름을 게임마다 바꾸기 쉽다.
- 액티비티 구성 (`scripts/android/java/io/github/pocketnative/`):
  - `Launcher.java`: 게임 목록, 설정, 빌드 화면, 업데이트. 현재 MAIN/LAUNCHER 진입점.
  - `Game.java`: NativeActivity. `"game"` extra(게임 폴더 경로)를 받아 `:game` 프로세스에서
    `libpocketnative.so`를 실행한다.
  - `Builder.java`: 폰에서 빌드하는 서비스.
- 네이티브 쪽 (`android/src/lib.rs`): 게임 폴더의 `game.3ds`, `sysdata/`, `data/`와,
  앱 전용 저장소의 `code/<title id>.so`를 읽는다.

## 해야 할 일
1. **단일 게임용 매니페스트 변형**
   - MAIN/LAUNCHER를 작은 `SingleGame` 진입 액티비티(또는 `Game`을 직접)로 바꾼다.
   - `Builder` 서비스, 업데이트 관련 권한(INSTALL_PACKAGES 등)은 뺀다.
   - 패키지: `io.github.pocketnative.game.<titleid>` 같은 식으로 게임마다 다르게 → 여러 게임 동시 설치.
   - 앱 이름/아이콘: 게임의 SMDH(제목, 48x48 아이콘)에서 뽑는다.
2. **APK 안에 넣을 것**
   - 게임 코드 `.so` → `lib/arm64-v8a/`(압축 없이, `extractNativeLibs=false`) 또는 첫 실행 때 복사.
   - `game.3ds`, `sysdata/`, DLC 파일 → `assets/`(압축 없이 저장). 첫 실행 때 앱 저장소로 꺼내거나,
     가능하면 APK 안에서 바로 읽는다(용량 두 배 방지).
   - 큰 게임은 수 GB이므로 zip64 및 Android의 APK 크기 처리 확인 필요.
3. **첫 실행 처리**
   - 꺼낼 파일이 있으면 진행 표시 후 꺼내고, 끝나면 `Game`을 `"game"` extra와 함께 바로 시작.
   - 세이브(`data/`)는 앱 업데이트/재설치에도 남는 위치에 둔다.
4. **설정 화면**
   - 런처가 없으므로 화면 배치, 조작 설정 등은 게임 중 메뉴로 열 수 있어야 한다(있는지 확인).
5. **PC 빌드 도구(`kit/`)에 옵션 추가**
   - 예: `--single-apk` → 빌드한 게임마다 서명된 APK를 출력.
   - 서명용 키는 사용자 PC에 한 번 만들어 재사용(같은 키여야 업데이트 설치 가능).

## 테스트
- 안드로이드 11 이상 64비트 기기, 게임 ROM, `aes_keys.txt`, (있으면) DLC CIA.
- 설치 → 아이콘 → 바로 게임 실행, 세이브 유지, 두 게임 APK 동시 설치 확인.
