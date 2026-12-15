<p align="center"><img src="assets/logo/logo.png" alt="" width="160"></p>

# Pocket Native: DLC & APK fork

3DS 게임을 에뮬레이션 대신 안드로이드용으로 미리 다시 컴파일해서, **게임마다 설치용 APK 하나**로
만들어 주는 PC 빌드 도구입니다. DLC도 함께 넣을 수 있습니다.

A PC build tool that recompiles your 3DS games ahead of time and turns each
into **its own Android APK**, DLC included.

**[내려받기 / Download](https://github.com/ccs21/pocket-native-w-dlc/releases/latest)** ·
[한국어 안내](#한국어-안내) · [English](#english) ·
[어떤 게임이 되나 / Which games work](docs/compatibility.md) ·
원본 / upstream: [whovian64/pocket-native](https://github.com/whovian64/pocket-native)

> 이 저장소는 whovian64의 Pocket Native를 포크한 것으로, 원본 프로젝트와는 별개입니다.
> 이 포크의 문제는 원본 저장소가 아니라 [이 저장소의 이슈](https://github.com/ccs21/pocket-native-w-dlc/issues)에 올려 주세요.
>
> This is an unofficial fork of whovian64's Pocket Native. Please report
> problems with it [here](https://github.com/ccs21/pocket-native-w-dlc/issues),
> not upstream.

## 한국어 안내

### 무엇이 다른가
- **DLC:** 게임마다 DLC `.cia` 파일을 넣으면 게임이 3DS에서처럼 DLC를 찾습니다.
  특정 게임 전용이 아니라 어떤 게임이든 같은 방식으로 동작합니다.
- **게임별 APK:** 게임 하나가 앱 하나가 됩니다. 폰이나 안드로이드 게임기에 설치하고
  아이콘을 누르면 바로 게임이 켜집니다. 따로 런처를 켤 필요가 없습니다.
- **이름과 아이콘:** 앱 이름과 아이콘은 3DS 홈 메뉴의 제목(한국어판이면 한국어)과 아이콘을
  그대로 씁니다. 이름은 빌드 전에 바꿀 수 있습니다.
- **듀얼 스크린 기기:** AYN Thor 같은 두 화면 기기에서는 아래 화면이 자동으로 두 번째 화면에
  나옵니다(원본에서 확인됨). 레트로이드 포켓 듀오 계열은 실기 테스트 중입니다.
- **한글 경로:** 폴더와 파일 이름에 한글이 있어도 됩니다.

### 필요한 것
- Windows 10/11 또는 리눅스 64비트 PC
- 본인이 가진 3DS 게임 파일(`.3ds`, `.cci`, `.cia`)과 DLC `.cia`
- 암호화된 게임이나 `.cia`라면 본인 기기에서 뽑은 `aes_keys.txt`
- 설치할 기기: 안드로이드 11 이상, 64비트(arm64)

### 사용법
1. [릴리스](https://github.com/ccs21/pocket-native-w-dlc/releases/latest)에서
   `pocket-native-kit.exe`(Windows) 또는 `pocket-native-kit`(리눅스)를 받습니다.
2. 쓰기 가능한 폴더(예: `D:\3DS\`)에 두고 실행합니다. Program Files 안에서는 실행하지 마세요.
   처음 실행하면 옆에 `Pocket Native kit` 폴더가 생깁니다.
3. **Add games…**로 게임을 넣습니다. 게임마다 있는 **DLC…** 버튼으로 DLC `.cia`를 넣습니다.
4. 암호화된 게임이면 **Console keys → Choose…**로 `aes_keys.txt`를 고릅니다.
5. 필요하면 게임 줄의 **App name**에서 앱 이름을 바꿉니다.
6. **Precache shaders**는 셰이더 목록이 있는 게임에서만 효과가 있습니다. 아래 "게임 중 끊김
   줄이기"를 보세요.
7. **안드로이드 빌드**를 누릅니다. 리눅스 게임기(R36S 등)용이면 **리눅스 빌드**를 누릅니다.
   첫 빌드 때는 C 컴파일러(zig, 수십 MB)를 한 번 내려받습니다.
   게임 하나에 수 분에서 수십 분이 걸립니다.
8. 빌드 폴더에 `<게임 이름>.apk`가 생깁니다. 기기로 옮겨 설치합니다. "출처를 알 수 없는 앱"
   설치를 허용해야 할 수 있습니다.
9. 첫 실행 때 게임 데이터를 푸느라 잠시 기다립니다. 그다음부터는 바로 켜집니다.

### 한글 글자가 ????로 나올 때 (공용 폰트)
빌드 도구에 들어 있는 기본 공용 폰트는 오픈소스 대체품이라 **한글이 없습니다**. 한국판 게임이나
한글패치 게임에서 글자가 `????`로 나오면, 갖고 계신 한글 공용 폰트 파일을 넣어 주세요.
`.bcfnt`, `shared_font.bin`, 폰트 설치용 `.cia`, Citra/Azahar의 시스템 폰트 `.romfs`, 그리고 이것들을 담은
`.zip`도 됩니다. 폰트가 여러 개 들어 있으면 한국어 폰트를 씁니다.
- 빌드 도구 위쪽의 **시스템 폰트 선택(옵션) → Choose…**로 고르면 모든 게임에 쓰입니다.
  `shared_font.bin`을 `Pocket Native kit` 폴더에 넣어 두어도 알아서 씁니다.
- 전용 폰트가 필요한 한글패치(예: 슈퍼로봇대전 UX)는 그 게임 줄의 **게임 폰트…**로 따로 고릅니다.
  그 게임에는 시스템 폰트보다 이 폰트가 먼저 쓰입니다. DLC로 배포되는 한글패치는 **DLC…** 버튼으로 넣습니다.

바꾼 뒤에는 게임을 다시 빌드해 설치하세요. 닌텐도 폰트라서
빌드 도구에는 넣을 수 없습니다.

### 게임 중 메뉴
기기 언어가 한국어면 게임 중 메뉴가 한국어로 나오고, 처음 실행하는 게임은 본체 언어가 한국어로
정해집니다. 한국판 게임은 지역도 한국으로 정해집니다. 메뉴의 **고급 설정 → 언어/지역**에서 바꿀 수 있습니다.

### 게임 중 끊김 줄이기 (셰이더 기록)
3DS 그래픽 효과(셰이더)는 기기의 GPU가 직접 만들어야 해서, 새 장면이나 효과가 **처음** 나올 때
잠깐 끊깁니다. 한 번 만든 것은 저장되므로 같은 장면은 두 번째부터 끊기지 않습니다.

**Precache shaders**는 "이 게임이 쓸 셰이더 목록"이 있어야 효과가 있습니다. 목록은 원본 프로젝트에
일부 게임 것만 들어 있어서, 목록이 없는 게임(예: 프리티 리듬)은 켜도 거의 차이가 없습니다.
목록이 없는 게임은 직접 만들 수 있습니다.

1. APK를 설치하고 게임을 한동안 플레이합니다. 여러 장면을 거칠수록 좋습니다. 게임이 쓴 셰이더가
   기록됩니다.
2. 기기를 PC에 USB로 연결하고 `내장 저장소\Android\data\io.github.pocketnative.g…\files`
   폴더를 **통째로** PC에 복사합니다. 안에 `shaders.txt`와 `shaders.txt.vertex` 폴더가 있습니다.
3. 빌드 도구에서 그 게임 줄의 **셰이더 기록…** 버튼으로 복사한 `shaders.txt`를 고릅니다.
   Precache shaders는 자동으로 켜집니다.
4. 다시 빌드해서 기존 앱 위에 설치합니다(세이브 유지). 이제 첫 실행 때 그 셰이더들을 미리
   만들어 두므로, 플레이했던 장면은 처음부터 끊기지 않습니다.

게임 로그는 기본으로 남기지 않습니다. 문제를 신고할 때만 PC에서
`adb shell mkdir /sdcard/Android/data/<패키지>/files/logs`로 `logs` 폴더를 만들면
그다음 실행부터 그 안에 `log.txt`가 남습니다(직전 것 하나만 `log.prev.txt`로 남고, 지우면 다시 꺼집니다).

### 꼭 알아 둘 것
- **세이브는 앱 안에 저장됩니다. 앱을 삭제하면 세이브도 지워집니다.** 새로 빌드한 APK를
  기존 앱 위에 설치(업데이트)하면 세이브는 유지됩니다.
- APK는 첫 빌드 때 `Pocket Native kit\signing` 폴더에 만들어지는 **본인 키**로 서명됩니다.
  **이 폴더를 지우거나 잃어버리지 마세요.** 없으면 다시 빌드한 APK를 기존 앱 위에 설치할 수 없어,
  앱을 지우고(세이브도 함께 지워짐) 새로 설치해야 합니다. 백업해 두기를 권합니다.
- APK 안에는 게임이 통째로 들어 있습니다. **본인이 가진 게임만 빌드하고, 만든 APK는 본인
  기기에서만 쓰세요. 다른 사람에게 주거나 올리지 마세요.**
- 4 GB가 넘는 게임은 APK로 만들 수 없습니다(APK 형식의 한계).
- 게임 중 메뉴는 원본과 같습니다. 안드로이드에서는 화면의 Menu 버튼으로 엽니다.

### 빌드 도구가 파일을 쓰는 곳
빌드 도구는 `Pocket Native kit` 폴더 안에만 씁니다. AppData, TEMP, 레지스트리에는 아무것도
쓰지 않습니다.

| 폴더/파일 | 내용 | 지우는 때 |
|---|---|---|
| `temp` | 빌드 중 임시 파일 | 빌드가 끝날 때, 프로그램을 닫을 때, 다음 실행 때 |
| `cache` | 내려받은 파일, 빌드 캐시 | 남겨 둠(지워도 다시 받음) |
| `toolchain` | C 컴파일러(zig) | 남겨 둠 |
| `signing` | 본인 서명 키 | **지우지 마세요** |
| `kit.txt`, `names.txt` | 설정, 게임별 앱 이름 | 남겨 둠 |
| `build` | 만든 APK(기본 위치, 바꿀 수 있음) | 직접 지우세요 |

폰에서는 앱 전용 저장소만 씁니다. 앱을 삭제하면 함께 지워집니다.

## English

### What this fork adds
- **DLC:** add a game's DLC `.cia` files with its **DLC…** button, and the
  game finds them as it would on a 3DS. It works the same way for any game.
- **One APK a game:** each game becomes an app of its own. Install it on a
  phone or an Android handheld, tap its icon, and the game starts: no
  launcher.
- **Name and icon:** taken from the game's 3DS home-menu title and icon.
  The name can be changed before building.
- **Two-screen devices** such as the AYN Thor show the bottom screen on the
  second display by themselves (as upstream); the Retroid Pocket Duo is
  being tested.
- Paths and file names in any language, Korean included.

### You need
- A Windows 10/11 or 64-bit Linux PC
- Your own 3DS games (`.3ds`, `.cci`, `.cia`) and DLC `.cia` files
- `aes_keys.txt` from your own console, for encrypted games and `.cia` files
- An Android 11 or newer, 64-bit (arm64) device to install on

### How to
1. Get `pocket-native-kit.exe` (Windows) or `pocket-native-kit` (Linux)
   from the [releases](https://github.com/ccs21/pocket-native-w-dlc/releases/latest).
2. Put it in a folder you can write to and run it, not in Program Files.
   It makes a `Pocket Native kit` folder beside itself.
3. **Add games…**, then each game's **DLC…** for its DLC.
4. For encrypted games, **Console keys → Choose…** your `aes_keys.txt`.
5. Change a game's **App name** if you like.
6. **Precache shaders** helps only games with a shader list: see "Less
   stutter" below.
7. **안드로이드 빌드** (Android build), or **리눅스 빌드** (Linux build) for a
   Linux handheld. The first build downloads the C compiler (zig, some tens of MB)
   once. A game takes from minutes to tens of minutes.
8. `<game name>.apk` appears in the build folder: copy it to the device and
   install it (you may need to allow apps from unknown sources).
9. The first start unpacks the game's data for a moment; later starts are
   quick.

### Less stutter (played shaders)
A device's GPU has to build each 3DS shader itself, so a scene or effect
stutters the **first** time it appears; built ones are kept, so it doesn't
the second time. **Precache shaders** needs a list of the game's shaders,
which upstream has for some games only. For any other game: play it a
while, copy the device's `Android/data/io.github.pocketnative.g…/files`
folder to the PC whole, pick its `shaders.txt` with the game's **Played
shaders…** button, and build again. The new APK builds those shaders before
the game starts. A log is kept only once a `logs` folder is made there
(`adb shell mkdir`): `logs/log.txt` is then the game's log, for
reports.

### Good to know
- **Saves are kept inside the app: uninstalling it deletes them.**
  Installing a newer APK over it keeps them.
- APKs are signed with **your own key**, made in `Pocket Native kit/signing`
  on the first build. **Keep that folder, and back it up:** without it a
  rebuilt APK won't install over the old one.
- An APK holds the whole game. **Build only games you own, and keep the
  APKs for your own devices: don't share or upload them.**
- Games over 4 GB can't be made into an APK (a limit of the format).
- The kit writes only in its `Pocket Native kit` folder: `temp` (emptied
  when a build ends, when the kit closes and on its next start), `cache`,
  `toolchain`, `signing`, `kit.txt`, `names.txt` and the `build` folder.
  Nothing goes in AppData, TEMP or the registry.

## About Pocket Native (upstream)

Everything below is the original project's documentation. It still
describes the engine, the in-game menu and the Linux handhelds, which this
fork keeps as they are.

### How it works

An emulator translates a game's code while you play, and a $40 handheld
doesn't have the power to spare for that on top of a 3DS game. Pocket
Native does the translating once, ahead of time: the kit on your PC, or the
Android app on your phone, recompiles each game's code into a native
program for the handheld's CPU, mostly straight to ARM64. What runs on the
handheld is that program, plus the parts of an emulator the game still
needs: the 3DS's system services, its GPU redone in OpenGL ES, sound, and a
frontend made for handhelds.

That's enough even for an R36S, a quad Cortex-A35 with a Mali-G31 and
1 GB of RAM.

You bring your own games: **no game data is included**, and Pocket
Native only works with games dumped from your own console. **No
precompiled shaders are included either**, so each game builds its own
the first time it runs.

Pocket Native is a fork of [Zakuro](https://github.com/fearkov/zakuro),
a 3DS emulator built to run recompiled code, and
[3dsrecomp](https://github.com/fearkov/3dsrecomp), its recompiler, both
by fearkov. On top of them it adds:

- an OpenGL ES 3.1 renderer, tuned for Mali GPUs
- a recompiler that writes most of a game's code as ARM64 itself, with C
  for the rest
- a frontend for handhelds with no desktop: KMS or the framebuffer for
  the screens, evdev for the buttons, ALSA for sound
- an in-game menu for layouts, frame cap, power, controls and per-game
  settings
- per-game profiles in `titles/`, and a probe mode for trying games
- a kit with a window that builds your games on Windows or Linux with no
  container, works out their shaders ahead of time
- an Android app that plays the games and can build them on the phone
- a lot of performance work for low-powered handhelds and Android

### Games

Pokémon Omega Ruby and Alpha Sapphire are the showcase and play well.
Pokémon X and Y, Sun and Moon, Animal Crossing: New Leaf, Mario Kart 7,
Smash, A Link Between Worlds, both Project X Zones and Minecraft: New
Nintendo 3DS Edition are playable, and plenty more get somewhere. It's
still early days: a game nobody has tried may not boot at all, or it might
run at 60 fps, we won't know till you try it.

The [compatibility list](docs/compatibility.md) has what's known for
each game, and the kit's window shows it next to each game you add. Tried
one that isn't on it? Please
[open an issue](https://github.com/ccs21/pocket-native-w-dlc/issues),
working or not, with the game's `log.txt`.

### Handhelds

| Handheld | Chip | Systems | State |
|---|---|---|---|
| R36S and its clones | RK3326, Mali-G31 | ArkOS, dArkOS, dArkOSRE, ArkOS and dArkOS for clones, ROCKNIX | The main target, developed and tested on an R36S with ArkOS |
| Powkiddy RX6H | RK3326, Mali-G31 | dArkOS for clones | Played by testers. No FN button: L3 does its job. Its Mali driver crashes while building some games' shaders: the game notes the shader and gets past it on its next start |
| Anbernic RG351P and RG351M | RK3326, Mali-G31 | ArkOS, ROCKNIX | The OSH PB board's buttons and sticks are mapped, under ROCKNIX too |
| Anbernic H700 handhelds: RG35XX and RG40XX families, RG CubeXX | H700, Mali-G31 | Knulli, muOS | Played by testers: Super Mario 3D Land, A Link Between Worlds, Smash, Project X Zone 1 and 2, Shantae and the Pirate's Curse, Dragon Ball Z: Extreme Butoden, Kingdom Hearts 3D, Pokémon Omega Ruby, Donkey Kong Country Returns 3D, Bravely Default |
| Anbernic RG353 and RG503 | RK3566, Mali-G52 | ArkOS, ROCKNIX | Buttons mapped, no tester report yet |
| Miyoo Flip | RK3566, Mali-G52 | spruceOS 4.2 | Played: Ocarina of Time 3D, Majora's Mask 3D, Pokémon Omega Ruby/Sun/Y, Metroid: Samus Returns, Mario Kart 7, NSMB2, SM3DL, ALBW. Pad `MIYOO Player1`; spruce leaves two cores offline, `run.sh` wakes them |
| Anbernic RG52 Mini | RK3562 | dArkOS | Played by testers |
| Anbernic RG DS and RG DS Plus | RK3568, Mali-G52, two screens | ROCKNIX, BananaOS, Android | Both screens and both touch screens. Played under ROCKNIX: Pokémon Alpha Sapphire at full speed. Anbernic's own Linux not yet: one screen only, buttons not found |
| TrimUI handhelds | PowerVR | TrimUI's own firmware | Draws on the PowerVR GPU since 0.6.0 ([#70](https://github.com/whovian64/pocket-native/pull/70), AleWiccan) |
| MagicX Zero 40 | | | Its portrait panel is handled, both screens using the whole of it ([#88](https://github.com/whovian64/pocket-native/issues/88)) |
| One-stick handhelds (Dgame, Miniloong Pocket 1 ...) | | | **Controls > Left stick > Touch cursor** puts the touch cursor on the only stick |
| AYN Thor | Snapdragon 8 Gen 2, two screens | Android | Works, both screens |
| Android phones | | Android | Works, with touch controls or a gamepad |

Screens other than the R36S's 640x480 work: the layouts follow the
panel's shape (16:9, square, portrait, 720x480, 1024x768), and **Display >
Rotation** turns the picture for a panel mounted sideways.

### Systems

| System | State |
|---|---|
| ArkOS | The main target. Its EmulationStation lists the `Pocket Native` folder under Ports only with **Scan Ports folder on boot** on (Start > UI Settings) |
| dArkOS, dArkOSRE, ArkOS and dArkOS for clones | Played by testers on R36S clones, the RX6H and the RG52 Mini |
| Knulli | Played by testers on H700 handhelds. Ports run as root, with no sudo. **Power**'s Balanced and Performance hold the H700's GPU at its top speed, and the game's log says what it got |
| muOS | Played by testers on H700 handhelds. The screens go through `/dev/fb0`, muOS having no `libgbm`, and both of muOS's pads are read: its kernel's `muOS-Keys` and the one muOS makes itself. **Power**'s Balanced and Performance raise the H700's GPU clock as well as the CPU's |
| spruceOS 4.2 | Played on the Miyoo Flip. The TrimUI Smart Pro's pad is found under it too |
| ROCKNIX | Played on the RG DS, with Mali's own driver. The launcher hands sway's panels to the game and back. Pads numbering their buttons the usual way are read (the R36S's `r36s_Gamepad` among them), and the PS5 pad InputPlumber stands in for the RK3566 handhelds' own from ROCKNIX 20261101 |
| BananaOS | Played by testers on the RG DS and the RG DS Plus. Both panels are lit since 0.6.0, the picture stacked as under ROCKNIX |
| TrimUI's own firmware | Draws on the PowerVR GPU since 0.6.0 |
| nuubOS | Its desktop keeps the panel while a port runs, so the screens go to a Wayland window there instead, slowly so far |
| Android 11 or newer, 64-bit | Works on phones, the AYN Thor and the RG DS, with one screen or two. The device's motion sensors stand in for the console's, and the app can build games itself on a phone with 4 GB of memory or more (8 GB for big games) |
| AmberELEC | Not yet |

#### The RG DS under ROCKNIX

The 3DS's top screen goes on the top panel and its bottom screen on the
bottom one, which you can touch. A tap of L2 or FN + L1 swaps them.
**Display > Aspect ratio** shapes the top screen on its panel as it does
on one screen, and **Crop** there fills the top panel with the top
screen's 4:3 middle, its sides cut off. **Display > Stretch** fills a
panel instead of keeping the screen's shape.
Sway, ROCKNIX's desktop, keeps running while you play: the launcher
switches the console away from it, which hands the panels to the game,
and switches back when you quit.

If something comes out wrong, these go in `run.sh` next to the other
`export` lines:

| Setting | Does |
|---|---|
| `ZAKURO_KMS_TOP=DSI-1` | Puts the top screen on the other panel (`DSI-2` by default) |
| `ZAKURO_KMS_SINGLE=1` | Uses one panel only, as on a handheld with one screen |
| `ZAKURO_TOUCH_BOTTOM=...` | Names the bottom panel's touch screen by its place in `/sys` (`fe5e0000.i2c` by default) |
| `ZAKURO_TOUCH_FLIP=x`, `y` or `xy` | Mirrors the touch screens, for touches landing on the wrong side |

The game's log is `log.txt` in its `data` folder: please add it to a
report.

### Controls

| Handheld | 3DS |
|---|---|
| A / B / X / Y | A / B / X / Y |
| L1 / R1 | L / R |
| D-pad | D-pad |
| Left stick | Circle pad, or the D-pad or the touch cursor (**Controls > Left stick**) |
| Right stick | Moves the touch cursor |
| R2 | Touches the bottom screen under the cursor |
| R3 | Switches the right stick to the C-stick, with L2 and R2 as ZL and ZR, and back |
| Touch screen | Touches the bottom screen where it is shown (RG DS under ROCKNIX, Android) |
| L2 held + right stick | Tilts the console, for games that use motion. On Android, tilting the device does too |
| Start / Select | Start / Select |

| Hotkey | Does |
|---|---|
| Tap FN, or L3 + R2 | Opens the menu and pauses |
| FN + Start | Quits |
| Tap L2, or FN + L1 | Swaps the screens |
| FN + R1 | Switches between both screens and one big screen |
| FN + Select | Switches the D-pad between D-pad, circle pad and touch cursor |

On a handheld with no FN button, L3 does what FN does.

**Controls > Button mapping** puts any of your handheld's buttons on each
3DS button, for each game.

On Android, the touch controls cover all of this, with a Menu button in
place of FN, and a C-stick with ZL and ZR for New 3DS games. They hide
while you use a gamepad. **Controls > Edit touch controls** in the menu
moves and resizes them, separately for holding the device upright and
sideways.

### The menu

Every setting has a line of help at the bottom of the menu.

- **Display:** layout (big top, side by side, one screen, original size
  and more), aspect ratio, render resolution, smooth scaling, frame
  interpolation, fps counter, clock and battery, shader and saving popups,
  rotation
- **Performance:** frame cap (20, 30 or 60, kept per game) and power
  (saver, balanced, performance)
- **This game:** options from the game's profile, where it has some
- **Controls:** touch cursor speed, the touch cursor shown or hidden
  (on two screens Auto shows it only while the stick moves it), Nintendo
  or Xbox A/B, the left stick as circle pad, D-pad or touch cursor, the
  D-pad's job, the right stick as touch cursor or C-stick, tilt
  directions, the touch controls on Android, and **Button mapping**
- **Game:** resume, advanced settings, reset, quit

The layout and which screen is on top are kept per game, a game played
for the first time starting with the last one used. Strong devices (PCs,
strong phones) start at 2x resolution and 60 fps.

**Advanced settings** are saved per game. They switch the engine's speed
hacks and its graphics, CPU and loading options for a game that doesn't
run or look right, and set the language and region the game is told,
and **Your name**, which every game is told.
**Most compatible** turns off every speed hack at once: if that fixes a
game, turn them back on one at a time to find the one it trips over.
Settings under a "requires restart" heading need **Restart game**, and
**Reset to defaults** puts a game back to what it starts with.

**Experimental cores.** **Advanced > CPU** has **3DS second core** and
**New 3DS third core**, which run those cores on threads of their own.
They're off by default. They can help on devices with 6 or more cores; on
4-core handhelds like the R36S the second core is about even in my testing
and the third core is a bit slower.

**Aspect ratio > Crop** shows the top screen's 4:3 middle, its sides cut
off, a little bigger than the whole of it would be: on a 4:3 panel the
top screen fills it.

**Frame interpolation** draws an in-between picture for a game running
below the target, up to 30 or 60 fps. It follows motion in 16 pixel
blocks, so slow scenes come out smooth and fast ones can smear thin
details. It's off by default.

**Typing.** A game that asks for a name or other text opens a keyboard
over the bottom screen, the game waiting under it: the d-pad and A type,
or a finger on the bottom screen. On one panel where the bottom screen
is small, it's shown by itself while you type.

**Texture packs.** A Citra or Azahar texture pack goes in a `textures`
folder in the game's `data` folder, next to its `log.txt`: what the pack
puts in `load/textures/<title id>/`, its PNGs and `pack.json`. It needs
the GPU drawing, and its pictures take memory, so a big pack may be too
much for a handheld with 1 GB.

### For developers

| Path | What's in it |
|---|---|
| `engine/` | The Zakuro emulator: CPU, GPU, file systems, system services |
| `engine/gpu/src/raster/gles.rs` | The OpenGL ES renderer: surfaces, textures, draws and transfers |
| `engine/gpu/src/raster/gles/` | Its parts: the GLSL (`sources.rs`), building programs and the compiler threads (`programs.rs`), getting pictures onto the panels (`display.rs`) |
| `recompiler/` | 3dsrecomp, which turns a game's code into ARM64 and C, and the kit's build (`kit.rs`, `compile.rs`) |
| `frontend/` | The `pocket-native` program: panel, input, sound, menu, probe |
| `android/` | The Android app's native side, the build on the phone included |
| `kit/` | The kit's window |
| `titles/<title id>/` | Per-game profiles, shader lists and hand-written code overrides |
| `scripts/` | The kit's build scripts (`build.sh`, `build.ps1`, `container/`), the Android build (`android/`) and what runs on the handheld (`device/`) |
| `tools/` | Build helpers: title IDs, `.cia` and `.3ds` decryption, the system font, licenses |

Pocket Native builds and runs on a Linux PC too, with Mesa's OpenGL ES:

```bash
cargo build --release -p pocket-native
cargo test --workspace --features zakuro-gpu/gles
```

With no panel, `ZAKURO_PANEL_SHOT=file.ppm` draws offscreen and saves
what the panel would show (a `%` in the name saves every frame).
`--probe` runs a game unattended and writes a report.
[docs/games.md](docs/games.md) covers probing a game, writing its
profile and the advanced settings a profile can set.

## Credits and license

See [CREDITS.md](CREDITS.md). Pocket Native is under the MIT license,
like Zakuro, see [LICENSE](LICENSE). The Pocket Native logos are not: they
are only for whovian's releases and forks whovian has approved, see the
end of [LICENSE](LICENSE). This fork leaves them out and uses a logo of its
own, drawn by `tools/make_logo.py`, under the MIT license like the code. The menu font is under the SIL
Open Font License, see [assets/fonts/OFL.txt](assets/fonts/OFL.txt).
Every build also puts `LICENSE`, `CREDITS.md`, `OFL.txt` and
`THIRD_PARTY_LICENSES.txt` in `Pocket Native/pocket-native`.

Pocket Native is not affiliated with or endorsed by Nintendo. Nintendo
3DS and the game names are trademarks of their owners.
