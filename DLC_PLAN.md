# DLC 지원 계획 (Pocket Native)

## 목표
3DS 게임을 Pocket Native로 빌드할 때 DLC(추가 콘텐츠) CIA도 함께 넣어서,
게임 안에서 DLC가 인식되게 한다. 특정 게임만이 아니라 **모든 게임**에서 동작해야 한다.

## 현재 상태 (분석 결과)
- Pocket Native는 에뮬레이터가 아니라, 게임을 네이티브 ARM64로 미리 변환하는 재컴파일러다.
  게임이 부르는 3DS 시스템 서비스는 `engine/core/src/services/` 에서 흉내 낸다.
- **DLC 지원이 전혀 없다.**
  - `engine/core/src/services/misc.rs` (66행 부근): `am:app` 서비스의
    `GetDLCContentInfoCount`, `FindDLCContentInfos`, `ListDLCContentInfos`,
    `GetDLCTitleInfos`, `GetPatchTitleInfos` 가 모두 "타이틀 없음"을 돌려준다.
  - `engine/core/src/services/fs.rs`: SD 미디어(media type 1)가 구현되어 있지 않다.
    3DS의 DLC는 SD에 따로 설치되는 별도 타이틀(`0004008C xxxxxxxx`)이다.
- 그래서 DLC를 ROM에 합쳐도 소용없다. 게임은 시스템에 "DLC 있어?"라고 직접 묻는데,
  엔진이 항상 "없다"고 답하기 때문이다.
- 참고 구현: Citra/Azahar의 `am` 서비스와 FS 아카이브 코드.

## 해야 할 일
1. **빌드 도구 (`kit/`)**
   - DLC CIA를 입력으로 받는다 (선택 입력, 여러 개 가능).
   - CIA를 복호화(`aes_keys.txt` 사용)해서 TMD와 콘텐츠(.app)들을 꺼낸다.
   - 게임 결과물과 함께 배치한다 (예: `dlc/<titleid>/tmd`, `dlc/<titleid>/<contentid>.app`).
2. **`am:app` 서비스 (`misc.rs`)**
   - 배치된 DLC의 TMD를 읽어 콘텐츠 개수/인덱스/ID/타입/크기를 돌려준다.
   - `GetDLCTitleInfos` 등에 타이틀 ID, 버전, 크기를 채운다.
   - DLC가 없으면 지금처럼 "없음"을 돌려준다 (기존 동작 유지).
3. **파일 시스템 (`fs.rs`)**
   - 게임이 DLC 콘텐츠를 열 때 쓰는 아카이브 경로를 구현한다
     (SaveDataCheck/ExtSaveData 류가 아니라, 타이틀 ID + 콘텐츠 인덱스로 RomFS를 여는 경로).
     정확한 아카이브 ID와 경로 형식은 Citra의 `archive_ncch.cpp` 를 참고.
   - media type 1(SD) + 타이틀 ID `0004008C...` 요청을 배치된 DLC 콘텐츠의 RomFS로 연결한다.
4. **(필요하면) `am:u` / `am:net` 등 다른 AM 계열 명령도 같은 데이터로 응답.**

## 테스트
- 필요한 것: 게임 ROM, 그 게임의 DLC CIA, `aes_keys.txt`, Rust 빌드 환경.
- 확인 방법: DLC가 있는 게임에서 DLC 메뉴/아이템이 보이는지,
  엔진 로그에 `am:app` DLC 명령과 FS 열기 요청이 성공으로 찍히는지.
- 게임 파일은 사용자 PC에만 있으므로 실제 테스트는 PC에서 한다.
