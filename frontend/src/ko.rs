//! the menu and the screens over the game in Korean, when the system's
//! language is (POCKET_NATIVE_LANG, which the Android app sets from the
//! device's, else LANG): each English text the menu draws looked up whole,
//! a few with numbers in them by their shape. tools/bake_font.py bakes the
//! Hangul these use into the menu font.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::OnceLock;

/// whether the menu speaks Korean.
pub fn korean() -> bool {
    static KOREAN: OnceLock<bool> = OnceLock::new();
    *KOREAN.get_or_init(|| {
        ["POCKET_NATIVE_LANG", "LC_ALL", "LANG"]
            .iter()
            .find_map(|name| std::env::var(name).ok().filter(|value| !value.is_empty()))
            .is_some_and(|value| value.to_ascii_lowercase().starts_with("ko"))
    })
}

fn table() -> &'static HashMap<&'static str, &'static str> {
    static TABLE: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    TABLE.get_or_init(|| KO.iter().copied().collect())
}

/// text in the menu's language.
pub fn tr(text: &str) -> Cow<'_, str> {
    if !korean() {
        return Cow::Borrowed(text);
    }
    translate(text)
}

pub(crate) fn translate(text: &str) -> Cow<'_, str> {
    if let Some(&korean) = table().get(text) {
        return Cow::Borrowed(korean);
    }
    // the selected layout, between arrows
    if let Some(inner) = text.strip_prefix("<  ").and_then(|rest| rest.strip_suffix("  >")) {
        return Cow::Owned(format!("<  {}  >", translate(inner)));
    }
    if let Some(layout) = text.strip_suffix(", swapped") {
        return Cow::Owned(format!("{}, 위아래 바꿈", translate(layout)));
    }
    if let Some(rest) = text.strip_prefix("Up to ") {
        return Cow::Owned(match rest.strip_suffix(" fps") {
            Some(fps) => format!("최대 {fps} fps"),
            None => format!("최대 {rest}"),
        });
    }
    if let Some(count) = text.strip_suffix(" characters at most") {
        return Cow::Owned(format!("최대 {count}글자"));
    }
    if let Some(count) = text.strip_prefix("Building shaders (").and_then(|rest| rest.strip_suffix(')')) {
        return Cow::Owned(format!("셰이더 만드는 중 ({count})"));
    }
    if let Some(rest) = text.strip_prefix("First-run graphics ") {
        if let Some((done, building)) = rest.split_once(", shaders (") {
            return Cow::Owned(format!("첫 실행 그래픽 {done}, 셰이더 ({}", building));
        }
    }
    // "3 of 10, about 2 min left"
    if let Some((done, rest)) = text.split_once(" of ") {
        if done.chars().all(|c| c.is_ascii_digit()) && !done.is_empty() {
            let (total, left) = rest.split_once(", about ").unwrap_or((rest, ""));
            let left = if let Some(minutes) = left.strip_suffix(" min left") {
                format!(", 약 {minutes}분 남음")
            } else if let Some(seconds) = left.strip_suffix(" s left") {
                format!(", 약 {seconds}초 남음")
            } else {
                String::new()
            };
            return Cow::Owned(format!("{done} / {total}{left}"));
        }
    }
    Cow::Borrowed(text)
}

/// every text, English and Korean. Help lines are kept to about 50
/// characters, two lines of the menu.
pub(crate) const KO: &[(&str, &str)] = &[
    ("Off", "끔"),
    ("On", "켬"),
    ("Auto", "자동"),
    ("Default", "기본"),
    // advanced switches
    ("Bottom screen skipping", "아래 화면 건너뛰기"),
    ("Draws the bottom screen less often while it stands still. Try Off if it flickers, lags or goes black.", "멈춰 있는 아래 화면을 덜 그립니다. 깜빡이거나 느리거나 까매지면 끄세요."),
    ("Speed hacks", "속도 핵"),
    ("Turns the ten speed hacks below on or off together. Off is the first thing to try when a game looks wrong.", "아래 속도 핵 10개를 한꺼번에 켜고 끕니다. 화면이 이상하면 먼저 꺼 보세요."),
    ("Quick surface checks", "빠른 화면 검사"),
    ("Checks pictures against memory at a few spots only. Try Off if old pictures or garbage stay after a scene change.", "그림을 몇 군데만 검사합니다. 장면이 바뀐 뒤 옛 그림이나 쓰레기가 남으면 끄세요."),
    ("Half-precision color", "반정밀도 색"),
    ("Faster color math on the GPU. Try Off for banding, wrong colors or speckles.", "GPU 색 계산을 빠르게 합니다. 줄무늬, 틀린 색, 점이 보이면 끄세요."),
    ("Fast vertex math", "빠른 정점 계산"),
    ("Faster shape math. Try Off if shapes are missing, stretch into spikes or turn black.", "도형 계산을 빠르게 합니다. 도형이 없거나 가시처럼 늘어나거나 까매지면 끄세요."),
    ("Depth tiles on the GPU", "GPU 깊이 타일"),
    ("Moves depth between buffers on the GPU. Try Off if shadows, fog or outlines go wrong.", "깊이 정보를 GPU에서 옮깁니다. 그림자, 안개, 외곽선이 이상하면 끄세요."),
    ("Clears on the GPU", "GPU에서 지우기"),
    ("Clears whole buffers on the GPU alone. Try Off for leftover pictures or black screens.", "버퍼 전체를 GPU만으로 지웁니다. 그림이 남거나 화면이 까매지면 끄세요."),
    ("Vertex arrays on the GPU", "GPU 정점 배열"),
    ("Keeps shapes in GPU memory. Try Off if shapes flicker or break apart.", "도형을 GPU 메모리에 둡니다. 도형이 깜빡이거나 깨지면 끄세요."),
    ("Trust cached meshes", "저장된 도형 믿기"),
    ("Reuses shapes for a few pictures without reading them again. Try Off if things flicker, lag or menus glitch.", "도형을 다시 읽지 않고 잠시 재사용합니다. 깜빡임, 지연, 메뉴 깨짐이 있으면 끄세요."),
    ("Trust cached textures", "저장된 텍스처 믿기"),
    ("Reuses textures for a few pictures without reading them again. Try Off if a texture is late to change.", "텍스처를 다시 읽지 않고 잠시 재사용합니다. 텍스처가 늦게 바뀌면 끄세요."),
    ("Small texture cache", "작은 텍스처 캐시"),
    ("Keeps a quarter of the textures, to save memory. Try Off if busy scenes stutter.", "메모리를 아끼려고 텍스처를 4분의 1만 둡니다. 복잡한 장면이 끊기면 끄세요."),
    ("Hide scenery out of view", "안 보이는 배경 숨기기"),
    ("Skips big shapes that were not on screen a moment ago. Try Off if things pop in or flicker at the edges.", "방금 화면 밖이던 큰 도형을 건너뜁니다. 갑자기 나타나거나 가장자리가 깜빡이면 끄세요."),
    ("Renderer", "렌더러"),
    ("Software", "소프트웨어"),
    ("GPU", "GPU"),
    ("Software is far too slow to play, for telling apart whether a glitch is the GPU's.", "소프트웨어는 너무 느려 플레이용이 아닙니다. 깨짐이 GPU 탓인지 가릴 때 씁니다."),
    ("Vertex shading", "정점 셰이딩"),
    ("CPU", "CPU"),
    ("Where shapes are shaded. Try CPU if shapes are wrong, it is slower.", "도형을 어디서 계산할지 정합니다. 도형이 이상하면 CPU로(더 느림)."),
    ("Display transfers", "화면 전송"),
    ("How pictures reach the screens. Try CPU for garbage, wrong colors or the wrong picture on a screen.", "그림이 화면에 가는 방식입니다. 쓰레기, 틀린 색, 엉뚱한 그림이 보이면 CPU로."),
    ("Drawn texture copies", "그린 텍스처 복사"),
    ("Memory", "메모리"),
    ("Pictures a game draws and reuses as textures. Try Memory if it crashes or freezes, or for wrong reflections.", "게임이 그려서 텍스처로 쓰는 그림입니다. 튕기거나 멈추거나 반사가 이상하면 메모리로."),
    ("Drawn textures in place", "그린 텍스처 바로 읽기"),
    ("Reads those pictures without copying them. Try Off for upside-down or shifted effects.", "그 그림을 복사 없이 읽습니다. 효과가 뒤집히거나 밀리면 끄세요."),
    ("Textures past a drawing", "그림 밖 텍스처 채우기"),
    ("Fills a texture bigger than its picture with the picture's edge. Try Off for streaks or missing glow.", "그림보다 큰 텍스처를 가장자리로 채웁니다. 줄이 생기거나 빛이 없으면 끄세요."),
    ("Compressed textures", "압축 텍스처"),
    ("Leaves compressed textures to the GPU. Try Off for blocky or wrongly colored textures.", "압축 텍스처를 GPU에 맡깁니다. 텍스처가 깍두기거나 색이 틀리면 끄세요."),
    ("Generic shaders", "공용 셰이더"),
    ("One program for every draw rather than one each. Slower to draw, but nothing new to build. Try On for hitches.", "모든 그리기에 프로그램 하나를 씁니다. 느리지만 새로 만들 게 없습니다. 끊기면 켜세요."),
    ("Generic lighting", "공용 조명"),
    ("The same for lit draws only, very slow on the R36S. Try On only for hitches when lights change.", "조명 있는 그리기만 그렇게 합니다. 조명이 바뀔 때 끊길 때만 켜세요."),
    ("Vertex ranges", "정점 범위"),
    ("Reads only the vertices a draw uses. Try Off if shapes are missing or broken.", "그리기에 쓰는 정점만 읽습니다. 도형이 없거나 깨지면 끄세요."),
    ("GPU thread", "GPU 스레드"),
    ("Draws on a core of its own. Try Off for crashes or glitches that come and go, it is slower.", "그리기를 별도 코어에서 합니다. 튕기거나 가끔 깨지면 끄세요(더 느림)."),
    ("Real-time GPU", "실시간 GPU"),
    ("Time goes on while the GPU draws, as on the console. Try On if the game runs too fast or its timing is off.", "실기처럼 GPU가 그리는 동안 시간이 흐릅니다. 너무 빠르거나 타이밍이 틀리면 켜세요."),
    ("Game code", "게임 코드 실행"),
    ("Interpreter", "인터프리터"),
    ("Recompiled", "재컴파일"),
    ("The interpreter is far too slow to play, for telling apart a crash of the recompiled code.", "인터프리터는 너무 느려 플레이용이 아닙니다. 재컴파일 코드 탓인지 가릴 때 씁니다."),
    ("Exact event timing", "정확한 이벤트 타이밍"),
    ("Runs the game's code up to each event's exact time. Try On for freezes or sound that stutters, it is a little slower.", "이벤트 시각을 정확히 맞춥니다. 멈추거나 소리가 끊기면 켜세요(조금 느림)."),
    ("Shader prewarm", "셰이더 미리 준비"),
    ("Builds the shaders this game used before while it starts. Try Off if it will not start.", "전에 쓴 셰이더를 시작할 때 만듭니다. 게임이 안 켜지면 끄세요."),
    ("ROM read-ahead", "ROM 미리 읽기"),
    ("Reads the parts of the game it loaded last time ahead. Try Off if loading stalls.", "지난번 읽은 부분을 미리 읽습니다. 로딩이 멈추면 끄세요."),
    ("Shader compiling", "셰이더 컴파일"),
    ("When needed", "필요할 때"),
    ("Background", "백그라운드"),
    ("Background builds new shaders with no pause, a stand-in drawn meanwhile. Try When needed for brief glitches.", "새 셰이더를 멈춤 없이 뒤에서 만듭니다. 잠깐 깨지면 '필요할 때'로 바꾸세요."),
    ("Skip the right eye", "오른쪽 눈 건너뛰기"),
    ("Leaves out the right eye's picture, which 2D never shows. Try Off if the top screen flickers or is wrong.", "2D에서 안 보이는 오른쪽 눈 그림을 뺍니다. 위 화면이 깜빡이거나 이상하면 끄세요."),
    ("Draw only shown frames", "보이는 프레임만 그리기"),
    ("Leaves out the frames the frame cap never shows, easing the GPU. Try Off if it stutters.", "프레임 제한으로 안 보일 프레임은 그리지 않습니다. 끊기면 끄세요."),
    ("Compressed alpha textures", "압축 투명 텍스처"),
    ("Keeps see-through compressed textures compressed too. Try Off if a game runs slower than on 0.4.0.", "투명 압축 텍스처도 압축한 채 둡니다. 예전보다 느려졌다면 끄세요."),
    ("New 3DS mode", "New 3DS 모드"),
    ("Runs a game that has a New 3DS mode in it, with its extra memory and effects. Slower on most handhelds.", "New 3DS 모드가 있는 게임을 그 모드로 돌립니다. 대부분 기기에서 더 느립니다."),
    ("While shaders build", "셰이더 만드는 동안"),
    ("Leave out", "빼기"),
    ("Stand-in", "대신 그리기"),
    ("Stand-in draws new things plainly at once while their shaders build, no pop-in. Leave out keeps frames faster.", "셰이더가 만들어지는 동안 단순하게 그려 둡니다. '빼기'가 더 빠릅니다."),
    ("New 3DS third core", "New 3DS 세 번째 코어"),
    ("A New 3DS game's third core on a core of its own. Helps with 6 or more cores, a bit slower on 4: try both.", "세 번째 코어를 따로 돌립니다. 6코어 이상이면 도움, 4코어면 조금 느림."),
    ("3DS second core", "3DS 두 번째 코어"),
    ("A game's second core on a core of its own. About even for most games in tests, a few may gain: try it on a slow one.", "두 번째 코어를 따로 돌립니다. 대개 비슷하고 일부 게임만 빨라집니다."),
    ("Low-latency sound", "저지연 사운드"),
    ("Android's faster sound path, heard a little sooner. Try Off if there is no sound.", "안드로이드의 빠른 소리 경로로, 조금 더 빨리 들립니다. 소리가 안 나면 끄세요."),
    ("Newest picture", "최신 화면만 표시"),
    ("Sound sync", "소리 타이밍"),
    ("Minus plays the sound sooner, for a picture ahead of its music. Too far minus and it may cut out.", "마이너스면 소리가 더 빨리 나옵니다. 화면이 소리보다 빠를 때 쓰세요. 너무 낮추면 소리가 끊길 수 있습니다."),
    ("Shows the newest picture at each refresh, so a late one never holds up the game and its sound. For rhythm games.", "화면이 늦어도 게임과 소리가 멈추지 않게 가장 새 화면만 보입니다. 판정이 중요한 게임용."),
    // layouts
    ("Big top", "큰 위 화면"),
    ("Swapped", "위아래 바꿈"),
    ("Top only", "위 화면만"),
    ("Bottom only", "아래 화면만"),
    ("Side by side", "나란히"),
    ("Big top, small beside", "큰 위 화면, 옆에 작게"),
    ("Original size", "원래 크기"),
    // languages and regions
    ("Japanese", "일본어"),
    ("English", "영어"),
    ("French", "프랑스어"),
    ("German", "독일어"),
    ("Italian", "이탈리아어"),
    ("Spanish", "스페인어"),
    ("Chinese (simplified)", "중국어(간체)"),
    ("Korean", "한국어"),
    ("Dutch", "네덜란드어"),
    ("Portuguese", "포르투갈어"),
    ("Russian", "러시아어"),
    ("Chinese (traditional)", "중국어(번체)"),
    ("Japan", "일본"),
    ("USA", "미국"),
    ("Europe", "유럽"),
    ("Australia", "호주"),
    ("China", "중국"),
    ("Korea", "한국"),
    ("Taiwan", "대만"),
    // sections
    ("Display", "화면"),
    ("Performance", "성능"),
    ("This game", "이 게임"),
    ("Controls", "조작"),
    ("Game", "게임"),
    ("Applies at once", "바로 적용"),
    ("Speed hacks - requires restart", "속도 핵 - 재시작 필요"),
    ("Graphics - requires restart", "그래픽 - 재시작 필요"),
    ("CPU - requires restart", "CPU - 재시작 필요"),
    ("Loading - requires restart", "로딩 - 재시작 필요"),
    ("System - requires restart", "시스템 - 재시작 필요"),
    ("The handheld's button for each 3DS one", "3DS 버튼마다 누를 기기 버튼"),
    // fields and values
    ("Layout", "화면 배치"),
    ("Aspect ratio", "화면 비율"),
    ("Original", "원본"),
    ("Integer scale", "정수배"),
    ("Stretch", "늘리기"),
    ("Crop", "자르기"),
    ("Resolution", "해상도"),
    ("Native", "원본"),
    ("Smooth scaling", "부드럽게 확대"),
    ("Fill the display", "화면 가득 채우기"),
    ("Top screen", "위 화면"),
    ("Bottom screen", "아래 화면"),
    ("Both", "둘 다"),
    ("Frame interpolation", "프레임 보간"),
    ("Show fps", "fps 표시"),
    ("Clock and battery", "시계와 배터리"),
    ("Shader popup", "셰이더 알림"),
    ("Saving popup", "저장 알림"),
    ("Clockwise", "시계 방향"),
    ("Counter clockwise", "반시계 방향"),
    ("Rotation", "화면 회전"),
    ("Frame cap", "프레임 제한"),
    ("Power", "전원"),
    ("Saver", "절약"),
    ("Balanced", "균형"),
    ("Touch cursor speed", "터치 커서 속도"),
    ("Slow", "느리게"),
    ("Normal", "보통"),
    ("Fast", "빠르게"),
    ("Touch cursor", "터치 커서"),
    ("Shown", "보이기"),
    ("Hidden", "숨기기"),
    ("A/B layout", "A/B 배치"),
    ("Nintendo", "닌텐도"),
    ("Xbox", "Xbox"),
    ("Left stick", "왼쪽 스틱"),
    ("Circle pad", "슬라이드 패드"),
    ("D-pad", "십자 키"),
    ("Right stick", "오른쪽 스틱"),
    ("C-stick", "C 스틱"),
    ("Reverse tilt X", "기울기 좌우 반전"),
    ("Reverse tilt Y", "기울기 상하 반전"),
    ("Touch controls", "터치 버튼"),
    ("Edit touch controls", "터치 버튼 편집"),
    ("Resume", "계속하기"),
    ("Advanced settings", "고급 설정"),
    ("Reset", "리셋"),
    ("Quit", "끝내기"),
    ("Frame skip", "프레임 스킵"),
    ("Language", "언어"),
    ("Region", "지역"),
    ("Your name", "내 이름"),
    ("Restart game", "게임 다시 시작"),
    ("Most compatible", "최대 호환"),
    ("Reset to defaults", "기본값으로"),
    ("Back", "뒤로"),
    ("Button mapping", "버튼 설정"),
    ("Changed →", "바뀜 →"),
    ("Every button as it was", "모든 버튼 원래대로"),
    // help
    ("Where the screens go. A tap of L2 swaps them, FN or L3 with R1 switch to one big screen.", "화면 배치입니다. L2로 위아래를 바꾸고, FN이나 L3+R1로 큰 화면 하나로 바꿉니다."),
    ("The screens' shape: as on the 3DS, by whole pixels, 4:3, 16:10, 16:9, stretched, or the top one's sides cropped.", "화면 모양: 3DS 그대로, 정수배, 4:3, 16:10, 16:9, 늘리기, 위 화면 양옆 자르기."),
    ("How sharp the 3D is drawn, times the 3DS's own. Higher takes more GPU. Restart the game for it.", "3D를 3DS의 몇 배로 그릴지입니다. 높을수록 GPU를 더 씁니다. 다시 시작해야 적용."),
    ("Smooths the picture as it is scaled up. Off is sharper, with uneven pixels.", "확대할 때 그림을 부드럽게 합니다. 끄면 선명하지만 픽셀 크기가 고르지 않습니다."),
    ("With a screen on each display, the screens stretched over theirs: no bars, but out of shape.", "화면마다 디스플레이가 따로 있을 때 꽉 채웁니다. 검은 띠는 없지만 비율이 틀어집니다."),
    ("Fills in pictures halfway between a game's, up to 30 or 60 a second.", "게임 프레임 사이에 중간 그림을 넣어 초당 30이나 60까지 채웁니다."),
    ("Displays fps and temps.", "fps와 온도를 표시합니다."),
    ("The battery and a 12-hour clock, in the bottom left corner.", "왼쪽 아래에 배터리와 12시간제 시계를 표시합니다."),
    ("The box in the top left corner while new shaders build. Off hides it, they still build.", "새 셰이더를 만드는 동안 왼쪽 위에 뜨는 상자입니다. 꺼도 셰이더는 만들어집니다."),
    ("The word in the top right corner while the game saves, to leave the power on. Off hides it.", "게임이 저장하는 동안 오른쪽 위에 뜨는 글자입니다. 그동안 전원을 끄지 마세요."),
    ("Turns the picture for a screen that shows it the wrong way round. Takes effect when the game starts again.", "화면이 돌아가 보이는 기기용으로 그림을 돌립니다. 게임을 다시 시작하면 적용됩니다."),
    ("The most pictures shown a second. Lower lasts longer and runs cooler.", "초당 최대 프레임 수입니다. 낮을수록 배터리가 오래가고 덜 뜨겁습니다."),
    ("How fast the CPU and GPU run. Performance is fastest and warmest, Saver lasts longest.", "CPU와 GPU 속도입니다. 성능은 가장 빠르고 뜨겁고, 절약은 가장 오래갑니다."),
    ("How fast the right stick moves the touch cursor. R2 or R3 touches.", "오른쪽 스틱으로 터치 커서가 움직이는 속도입니다. R2나 R3로 터치합니다."),
    ("The cursor over the bottom screen. Auto hides it on two screens but while the stick moves it.", "아래 화면의 커서입니다. 자동이면 두 화면일 때 스틱을 움직일 때만 보입니다."),
    ("Which face buttons are A and B: where Nintendo puts them, or where Xbox does.", "A와 B 버튼 위치: 닌텐도식 또는 Xbox식."),
    ("The left stick as the circle pad, the d-pad, or the touch cursor, for handhelds with one stick.", "왼쪽 스틱을 슬라이드 패드, 십자 키, 터치 커서 중 무엇으로 쓸지 정합니다."),
    ("The d-pad as itself, the circle pad or the touch cursor. FN or L3 with Select switches it in game.", "십자 키를 십자 키, 슬라이드 패드, 터치 커서로 씁니다. 게임 중 FN+Select로 바꿉니다."),
    ("The touch cursor, or the C-stick with L2 and R2 as ZL and ZR for New 3DS games. R3 switches it in game.", "터치 커서 또는 C 스틱(L2/R2가 ZL/ZR)입니다. 게임 중 R3로 바꿉니다."),
    ("Holding L2, the right stick tilts the console. On tilts it the other way left and right.", "L2를 누른 채 오른쪽 스틱으로 기울입니다. 켜면 좌우가 반대가 됩니다."),
    ("Holding L2, the right stick tilts the console. On tilts it the other way up and down.", "L2를 누른 채 오른쪽 스틱으로 기울입니다. 켜면 상하가 반대가 됩니다."),
    ("Buttons and a circle pad on the touch screen. They hide while a gamepad is used.", "화면에 버튼과 슬라이드 패드를 띄웁니다. 게임패드를 쓰면 숨겨집니다."),
    ("Move and size the touch controls, for the way the screen is held now. Done or FN to finish.", "지금 화면 방향에서 터치 버튼 위치와 크기를 바꿉니다. 완료나 FN으로 끝냅니다."),
    ("Back to the game. B or FN does the same.", "게임으로 돌아갑니다. B나 FN도 같습니다."),
    ("This game's switches for speed and for games that do not run right.", "이 게임의 속도 설정과 잘 안 돌아가는 게임을 위한 설정입니다."),
    ("Starts the game again from the beginning.", "게임을 처음부터 다시 시작합니다."),
    ("Back to the game list.", "게임 목록으로 돌아갑니다."),
    ("Back to EmulationStation.", "EmulationStation으로 돌아갑니다."),
    ("The most pictures left out in a row while the game is behind. Off is smoother and slower.", "느릴 때 연속으로 건너뛸 최대 프레임 수입니다. 끄면 부드럽지만 느려집니다."),
    ("The console language the game is told. Games without it pick one of their own.", "게임에 알려 줄 본체 언어입니다. 그 언어가 없는 게임은 알아서 고릅니다."),
    ("The console region the game is told. A game from another region may want its own.", "게임에 알려 줄 본체 지역입니다. 다른 지역 게임은 자기 지역이 필요할 수 있습니다."),
    ("The console owner's name every game is told, and their Mii's. A save keeps the name it was made with.", "모든 게임에 알려 줄 본체 사용자와 Mii 이름입니다. 세이브는 처음 이름을 유지합니다."),
    ("Starts the game again, for the settings that require a restart.", "재시작이 필요한 설정을 적용하려고 게임을 다시 시작합니다."),
    ("Turns off every speed hack a game could trip over, then restart. If that helps, turn them back on one at a time.", "문제를 일으킬 수 있는 속도 핵을 모두 끕니다. 나아지면 하나씩 다시 켜 보세요."),
    ("Back to what this game starts with.", "이 게임의 처음 설정으로 되돌립니다."),
    ("Back to the menu.", "메뉴로 돌아갑니다."),
    ("Which of the handheld's buttons press the 3DS's, for this game.", "이 게임에서 기기의 어떤 버튼이 3DS 버튼을 누를지 정합니다."),
    ("The handheld button that presses this 3DS button in this game. Default follows the A/B layout.", "이 3DS 버튼을 누를 기기 버튼입니다. 기본은 A/B 배치를 따릅니다."),
    ("Every button back as the controls set them.", "모든 버튼을 조작 설정대로 되돌립니다."),
    // the menu's frame
    ("Paused", "일시 정지"),
    ("Advanced", "고급"),
    ("Buttons", "버튼"),
    ("Nothing to set for this game", "이 게임에는 설정할 것이 없습니다"),
    ("Quit? Unsaved progress is lost", "끝낼까요? 저장 안 한 진행은 사라집니다"),
    ("Restart? Unsaved progress is lost", "다시 시작할까요? 저장 안 한 진행은 사라집니다"),
    ("Reset? Unsaved progress is lost", "리셋할까요? 저장 안 한 진행은 사라집니다"),
    ("A again", "A 한 번 더"),
    ("A  select    B  back", "A  선택    B  뒤로"),
    ("Left/right  change", "좌/우  바꾸기"),
    // the screens over the game
    ("Loading shaders", "셰이더 불러오는 중"),
    ("Preparing shaders", "셰이더 준비 중"),
    ("The ones built before, a few seconds every start", "전에 만든 셰이더를 불러옵니다. 시작할 때마다 몇 초"),
    ("Press B to skip the rest, which load as you play", "B로 건너뛰면 나머지는 플레이 중에 불러옵니다"),
    ("Only on a first start, or when the game used new ones last time", "첫 실행이나, 지난번 새 셰이더를 썼을 때만 합니다"),
    ("Press B to skip the rest, which build as you play", "B로 건너뛰면 나머지는 플레이 중에 만듭니다"),
    ("Saving", "저장 중"),
    ("D-pad: circle pad", "십자 키: 슬라이드 패드"),
    ("D-pad: touch cursor", "십자 키: 터치 커서"),
    ("D-pad: d-pad", "십자 키: 십자 키"),
    ("Right stick: C-stick", "오른쪽 스틱: C 스틱"),
    ("Right stick: touch cursor", "오른쪽 스틱: 터치 커서"),
    // the keyboard and the touch controls
    ("Type here", "여기에 입력"),
    ("Space", "띄어쓰기"),
    ("Delete", "지우기"),
    ("A  type    B  delete", "A  입력    B  지우기"),
    ("A  type    B  delete    X  keys    Y  space", "A  입력    B  지우기    X  자판    Y  띄어쓰기"),
    ("It needs some text", "내용을 입력해 주세요"),
    ("Smaller", "작게"),
    ("Bigger", "크게"),
    ("Done", "완료"),
    ("Menu", "메뉴"),
];

#[cfg(test)]
mod tests {
    use super::{translate, KO};

    #[test]
    fn every_text_is_there_once_and_the_numbers_keep() {
        let mut seen = std::collections::HashSet::new();
        for (english, _) in KO {
            assert!(seen.insert(english), "{english} twice");
        }
        assert_eq!(translate("Up to 30 fps"), "최대 30 fps");
        assert_eq!(translate("<  Big top  >"), "<  큰 위 화면  >");
        assert_eq!(translate("Big top, swapped"), "큰 위 화면, 위아래 바꿈");
        assert_eq!(translate("3 of 10, about 2 min left"), "3 / 10, 약 2분 남음");
        assert_eq!(translate("Building shaders (4)"), "셰이더 만드는 중 (4)");
        assert_eq!(translate("Pocket Native"), "Pocket Native");
    }
}
