## 무엇을 받으면 되나요?

**아래 파일 중 하나만 받으면 됩니다.** 나머지는 받지 않아도 됩니다.

| 내 PC | 받을 파일 |
|---|---|
| **Windows 10/11** | **`pocket-native-kit.exe`** |
| 리눅스 (64비트) | `pocket-native-kit` |

나머지 파일(`pocket-native-bin-…`, `single-game.apk`, `README.md`)은 빌드 도구가 업데이트할 때
쓰거나 참고용으로 올려 둔 것입니다. **`single-game.apk`는 폰에 설치하는 파일이 아닙니다.**
(게임이 들어 있지 않은 빈 틀입니다.)

## 이게 뭔가요?

본인이 가진 3DS 게임을 PC에서 빌드해서 **게임마다 안드로이드 앱(APK) 하나**로 만들어 주는
도구입니다. 만든 APK를 폰이나 안드로이드 게임기(레트로이드 등)에 설치하면 아이콘을 눌러 바로
게임이 켜집니다. 에뮬레이터가 아니라 게임 코드를 미리 기기용으로 바꿔 두는 방식입니다.
DLC도 함께 넣을 수 있습니다.

**게임 파일은 들어 있지 않습니다.** 본인 3DS에서 직접 뽑은 게임만 쓰세요.

## 준비물
- Windows 10/11 또는 64비트 리눅스 PC
- 본인 3DS에서 뽑은 게임 파일(`.3ds` `.cci` `.cia`)과, 있으면 DLC `.cia`
- 암호화된 게임이나 `.cia`라면 본인 3DS에서 뽑은 `aes_keys.txt`
- 설치할 기기: 안드로이드 11 이상, 64비트

## 사용법 (Windows)
1. `pocket-native-kit.exe`를 받습니다.
2. 따로 폴더를 하나 만들어(예: `D:\3DS빌드\`) 그 안에 넣습니다.
   **Program Files 안에서는 실행하지 마세요.**
3. 더블클릭해서 실행합니다.
   - "Windows의 PC 보호" 창이 뜨면 **추가 정보 → 실행**을 누릅니다. 코드 서명을 하지 않은
     프로그램이라 뜨는 창입니다.
   - 처음 실행하면 옆에 `Pocket Native kit` 폴더가 생깁니다. **지우지 마세요.**
4. 창에서:
   - **Add games…**로 게임 파일을 고릅니다.
   - DLC가 있으면 그 게임 줄의 **DLC…** 버튼으로 DLC `.cia`를 넣습니다.
   - 암호화된 게임이면 **Console keys → Choose…**로 `aes_keys.txt`를 고릅니다.
   - **Make APKs for Android(안드로이드용 APK로 만들기)**가 켜져 있는지 확인합니다.
   - 앱 이름을 바꾸고 싶으면 게임 줄의 **App name** 칸을 고칩니다. 기본값은 3DS 홈 메뉴 제목입니다.
   - 저사양 기기나 무거운 게임이라면 **Precache shaders**도 켭니다. 첫 실행 때 한 번 몇 분
     기다리는 대신, 게임 중 끊김이 줄어듭니다.
5. **Build**를 누릅니다. 첫 빌드 때 컴파일러를 한 번 내려받고, 게임 하나에 수 분에서
   수십 분이 걸립니다.
6. 끝나면 `Pocket Native kit\build` 폴더에 `게임이름.apk`가 생깁니다.
7. APK를 기기로 옮겨 설치합니다. "출처를 알 수 없는 앱 설치"를 허용해야 할 수 있습니다.
8. 첫 실행 때 게임 데이터를 푸느라 잠시 기다립니다. 그다음부터는 바로 켜집니다.

리눅스에서는 `chmod +x pocket-native-kit`로 실행 권한을 준 뒤 실행합니다. 사용법은 같습니다.

## 꼭 알아 두세요
- **세이브는 앱 안에 저장됩니다. 앱을 삭제하면 세이브도 함께 지워집니다.**
  새로 빌드한 APK를 기존 앱 위에 설치(업데이트)하면 세이브는 유지됩니다.
- **`Pocket Native kit\signing` 폴더를 백업해 두세요.** 첫 빌드 때 만들어지는 본인 전용
  서명 키입니다. 이 폴더가 없으면 새로 빌드한 APK를 기존 앱 위에 설치할 수 없습니다.
- **만든 APK 안에는 게임이 통째로 들어 있습니다.** 본인 기기에서만 쓰고, 다른 사람에게 주거나
  인터넷에 올리지 마세요.
- 4 GB가 넘는 게임은 APK로 만들 수 없습니다.
- 빌드 도구는 `Pocket Native kit` 폴더 안에만 파일을 씁니다(AppData, TEMP, 레지스트리 사용 안 함).
  빌드 중 임시 파일(`temp`)은 빌드가 끝나거나 프로그램을 닫을 때 지워집니다.

자세한 안내: [README](https://github.com/ccs21/pocket-native-w-dlc#한국어-안내) ·
문제 신고: [Issues](https://github.com/ccs21/pocket-native-w-dlc/issues)

---

## English

**Download just one file:** `pocket-native-kit.exe` on Windows 10/11, or
`pocket-native-kit` on 64-bit Linux. The other files are for the kit's
updater or for reference; `single-game.apk` is an empty template, not
something to install.

It builds your own 3DS games into **one Android APK per game** (DLC
included) that you install on a phone or Android handheld (Android 11+,
64-bit) and start from its icon. No games are included.

1. Put the kit in a folder of its own (not Program Files) and run it. On
   Windows, if SmartScreen appears, choose **More info → Run anyway**. It
   makes a `Pocket Native kit` folder beside itself: keep it.
2. **Add games…**, each game's **DLC…** for its DLC, **Console keys** for
   your `aes_keys.txt` if the games are encrypted.
3. Keep **Make APKs for Android** on; turn on **Precache shaders** for
   low-end devices.
4. **Build**, then install `Pocket Native kit/build/<game>.apk` on your device.

Saves live inside the app and are deleted when you uninstall it. Back up
`Pocket Native kit/signing`, your own signing key: without it a rebuilt APK
won't install over the old one. The APKs contain your games: keep them for
your own devices and don't share them.

Unofficial fork of [whovian64/pocket-native](https://github.com/whovian64/pocket-native).
