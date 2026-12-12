//! the kit's scripts run from the window: a build, a rebuild of every game,
//! an update, their lines read as they come for the progress they tell.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Build,
    Rebuild,
    Update,
}

/// where a game is in its build.
#[derive(Clone, PartialEq)]
pub enum Stage {
    Waiting,
    Unpacking,
    Tools,
    Recompiling(u32, u32),
    Packing,
    Done,
    Failed,
}

pub struct GameProgress {
    pub id: String,
    pub name: String,
    pub stage: Stage,
}

/// a game for a build on this PC, with what goes with it.
pub struct GameBuild {
    pub rom: PathBuf,
    pub dlc: Vec<PathBuf>,
    /// the shaders a run on the device recorded, its shaders.txt
    pub played: Option<PathBuf>,
    /// the game's own shared font, over the one for every game.
    pub font: Option<PathBuf>,
    /// the APK's name under its icon, the game's own when none.
    pub name: Option<String>,
}

/// how the kit's own build goes: its options, the same for every game.
pub struct BuildOptions<'a> {
    pub out: &'a Path,
    pub keys: Option<&'a Path>,
    /// the user's own shared_font.bin, for Hangul.
    pub font: Option<&'a Path>,
    pub precache: bool,
    pub game_only: bool,
    /// APKs for Android into the build folder, in place of the card's folder.
    pub apk: bool,
}

pub struct Job {
    pub kind: Kind,
    child: Child,
    /// the commands still to run after this one, one a game for a build on
    /// this PC, and whether all so far went through.
    queue: VecDeque<Command>,
    all_ok: bool,
    send: Sender<String>,
    /// the kit and the build folder, for a cancel to put back what the
    /// script moved aside.
    #[cfg(windows)]
    places: (PathBuf, PathBuf),
    lines: Receiver<String>,
    pub log: Vec<String>,
    /// the log as it comes, in the build folder, which a crash of the PC
    /// leaves what was said up to it in.
    file: Option<std::fs::File>,
    pub games: Vec<GameProgress>,
    /// how many games the job was given, when it knows.
    pub expected: usize,
    /// the exit, Some(true) when it went through.
    pub finished: Option<bool>,
}

/// the kit's folder: the one the program sits in, or above it, with the
/// scripts in it. An AppImage runs from a mount of its own, the file it
/// came in sits in the kit. With no kit around, the one the program carries.
pub fn kit_root() -> Result<PathBuf, String> {
    if let Some(dir) = std::env::var_os("POCKET_NATIVE_KIT") {
        return Ok(dir.into());
    }
    let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok());
    let found = exe.as_deref().and_then(Path::parent).and_then(|dir| dir.ancestors().find(|dir| dir.join("scripts").join("build.sh").is_file()).map(Path::to_path_buf));
    match found {
        Some(dir) => Ok(dir),
        None if PACK.is_empty() => Ok(std::env::current_dir().unwrap_or_default()),
        None => unpack().map_err(|error| format!("Could not unpack the kit this program carries: {error}")),
    }
}

/// the kit packed into the program by kit/build-release.sh: each file's
/// path length, path, mode and size, then its bytes.
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/kit.pack"));

/// the kit the program carries, unpacked beside the program, in a folder
/// of its own, again when the program carries another. Nothing goes in the
/// user's data folders: the games go in the kit's build folder.
fn unpack() -> std::io::Result<PathBuf> {
    let exe = std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok()).ok_or_else(|| std::io::Error::other("where the program is isn't known"))?;
    let kit = exe.parent().ok_or_else(|| std::io::Error::other("the program has no folder"))?.join("Pocket Native kit");
    let stamp = {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::hash::DefaultHasher::new();
        PACK.hash(&mut hasher);
        format!("{:016x}", hasher.finish())
    };
    if std::fs::read_to_string(kit.join(".pack")).is_ok_and(|had| had == stamp) {
        return Ok(kit);
    }
    unpack_into(PACK, &kit)?;
    std::fs::write(kit.join(".pack"), stamp)?;
    Ok(kit)
}

/// the kit's own places for what it keeps and what it throws away: cache/
/// and temp/ in its folder, nothing in the user's data folders or the
/// system's temporary one. temp/ starts empty, what a run that stopped short
/// left there going first, and the programs the kit runs are told to use it.
pub fn set_up_places(kit: &Path) -> Result<(), String> {
    let temp = kit.join("temp");
    let _ = std::fs::remove_dir_all(&temp);
    let made = std::fs::create_dir_all(&temp).and_then(|()| std::fs::create_dir_all(kit.join("cache"))).and_then(|()| std::fs::write(temp.join(".writable"), b""));
    if let Err(error) = made {
        return Err(format!("The kit's folder can't be written to ({error}). Move the whole kit folder somewhere you can write, such as your Desktop or D:\\Games, not Program Files, and start it from there."));
    }
    for name in ["TEMP", "TMP", "TMPDIR"] {
        std::env::set_var(name, &temp);
    }
    // PowerShell's cache of the commands it found, which it keeps in
    // AppData otherwise
    std::env::set_var("PSModuleAnalysisCachePath", kit.join("cache").join("powershell").join("ModuleAnalysisCache"));
    Ok(())
}

/// what a build left in its work folder, gone, the downloads it keeps for
/// the next one staying; and temp/ emptied.
pub fn clean_up(kit: &Path) {
    let work = work_dir(kit);
    const KEPT: [&str; 4] = ["shared_font.bin", "mii_parts.dat", "mii_placeholder.dat", "kit"];
    for entry in std::fs::read_dir(&work).into_iter().flatten().flatten() {
        if KEPT.iter().any(|kept| entry.file_name() == *kept) {
            continue;
        }
        let path = entry.path();
        let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
    let temp = kit.join("temp");
    for entry in std::fs::read_dir(&temp).into_iter().flatten().flatten().filter(|entry| entry.file_name() != ".writable") {
        let path = entry.path();
        let _ = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
    }
}

/// where the kit's own build works, in its cache folder.
pub fn work_dir(kit: &Path) -> PathBuf {
    kit.join("cache").join("work")
}

fn unpack_into(mut pack: &[u8], kit: &Path) -> std::io::Result<()> {
    fn take<'a>(pack: &mut &'a [u8], n: usize) -> std::io::Result<&'a [u8]> {
        let (taken, rest) = pack.split_at_checked(n).ok_or_else(|| std::io::Error::other("the pack is cut short"))?;
        *pack = rest;
        Ok(taken)
    }
    while !pack.is_empty() {
        let len = u32::from_le_bytes(take(&mut pack, 4)?.try_into().unwrap()) as usize;
        let name = String::from_utf8_lossy(take(&mut pack, len)?).into_owned();
        let mode = u32::from_le_bytes(take(&mut pack, 4)?.try_into().unwrap());
        let size = u64::from_le_bytes(take(&mut pack, 8)?.try_into().unwrap()) as usize;
        let path = name.split('/').fold(kit.to_path_buf(), |path, part| path.join(part));
        std::fs::create_dir_all(path.parent().unwrap_or(kit))?;
        std::fs::write(&path, take(&mut pack, size)?)?;
        #[cfg(unix)]
        std::fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(mode))?;
        #[cfg(not(unix))]
        let _ = mode;
    }
    Ok(())
}

/// the script for a job on this system, and its arguments.
fn command(kit: &Path, kind: Kind, out: &Path, keys: Option<&Path>, precache: bool, game_only: bool, roms: &[PathBuf]) -> Command {
    let script = match kind {
        Kind::Build => "build",
        Kind::Rebuild => "batch-rebuild",
        Kind::Update => "update",
    };
    let mut command;
    if cfg!(windows) {
        command = Command::new("powershell");
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(kit.join("scripts").join(format!("{script}.ps1"))).arg("-Out").arg(out);
        if let Some(keys) = keys.filter(|_| kind == Kind::Build) {
            command.arg("-Keys").arg(keys);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // no console window over the kit's
            command.creation_flags(0x0800_0000);
        }
    } else {
        command = Command::new("bash");
        command.arg(kit.join("scripts").join(format!("{script}.sh"))).arg("--out").arg(out);
        if let Some(keys) = keys.filter(|_| kind == Kind::Build) {
            command.arg("--keys").arg(keys);
        }
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            // its own group, which a cancel stops whole, the container's
            // client with it
            command.process_group(0);
        }
    }
    if kind == Kind::Build {
        command.args(roms);
    }
    for (variable, on) in [("PN_PRECACHE", precache), ("PN_GAME_ONLY", game_only)] {
        if on {
            command.env(variable, "1");
        } else {
            command.env_remove(variable);
        }
    }
    command.current_dir(kit).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// the C compiler the kit's build uses on this PC, where toolchain.sh or
/// toolchain.ps1 puts it.
fn zig(kit: &Path) -> PathBuf {
    let name = if cfg!(windows) {
        "zig-windows-x86_64-0.13.0"
    } else if cfg!(target_arch = "aarch64") {
        "zig-linux-aarch64-0.13.0"
    } else {
        "zig-linux-x86_64-0.13.0"
    };
    kit.join("toolchain").join(name).join(if cfg!(windows) { "zig.exe" } else { "zig" })
}

/// a command with its output read by the window, and no window of its own.
fn piped(mut command: Command, kit: &Path) -> Command {
    command.current_dir(kit).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    command
}

/// the keys a game takes: the ones chosen, else the aes_keys.txt beside it
/// or in the kit, as build.sh finds them.
fn keys_for(kit: &Path, rom: &Path, keys: Option<&Path>) -> Option<PathBuf> {
    keys.map(Path::to_path_buf).or_else(|| [rom.parent().map(|dir| dir.join("aes_keys.txt")), Some(kit.join("aes_keys.txt"))].into_iter().flatten().find(|keys| keys.is_file()))
}

/// the commands of a build on this PC: the compiler fetched if it isn't
/// there, then 3dsrecomp for each game, with its DLC and its APK.
fn native_commands(kit: &Path, options: &BuildOptions, games: &[GameBuild]) -> VecDeque<Command> {
    let mut commands = VecDeque::new();
    let zig = zig(kit);
    if !zig.is_file() {
        let toolchain = if cfg!(windows) {
            let mut command = Command::new("powershell");
            command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(kit.join("scripts").join("toolchain.ps1"));
            command
        } else {
            let mut command = Command::new("bash");
            command.arg(kit.join("scripts").join("toolchain.sh"));
            command
        };
        commands.push_back(piped(toolchain, kit));
    }
    let recomp = kit.join("bin").join(if cfg!(windows) { "3dsrecomp.exe" } else { "3dsrecomp" });
    for game in games {
        let mut command = Command::new(&recomp);
        command.arg("kit").arg(&game.rom).arg(options.out).arg("--kit").arg(kit).arg("--work").arg(work_dir(kit));
        if let Some(keys) = keys_for(kit, &game.rom, options.keys) {
            command.arg("--keys").arg(keys);
        }
        if options.precache {
            command.arg("--precache");
        }
        if options.game_only && !options.apk {
            command.arg("--game-only");
        }
        if let Some(font) = game.font.as_deref().or(options.font) {
            command.arg("--shared-font").arg(font);
        }
        if let Some(played) = &game.played {
            command.arg("--played").arg(played);
        }
        for dlc in &game.dlc {
            command.arg("--dlc").arg(dlc);
        }
        if options.apk {
            command.arg("--apk").arg(options.out);
            if let Some(name) = game.name.as_deref().filter(|name| !name.trim().is_empty()) {
                command.arg("--apk-name").arg(name);
            }
        }
        command.env("RECOMP_TARGET", "aarch64-linux-gnu").env("CC", &zig).env("RECOMP_A64", "1").env("RECOMP_CFLAGS", "-DRECOMP_FASTMEM");
        commands.push_back(piped(command, kit));
    }
    commands
}

/// a child's output, a line at a time, to send.
fn read_lines(child: &mut Child, send: &Sender<String>) {
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
        let send = send.clone();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stream);
            let mut buffer = Vec::new();
            while reader.read_until(b'\n', &mut buffer).is_ok_and(|n| n > 0) {
                for part in String::from_utf8_lossy(&buffer).split('\r') {
                    let line = part.trim_end().to_owned();
                    if !line.is_empty() && send.send(line).is_err() {
                        return;
                    }
                }
                buffer.clear();
            }
        });
    }
}

impl Job {
    /// a build on this PC, the kit's programs run for each game straight
    /// from the window, with what scripts/build.sh can't give them: each
    /// game's DLC and APK.
    pub fn start_native(kit: &Path, options: &BuildOptions, games: &[GameBuild]) -> std::io::Result<Job> {
        std::fs::create_dir_all(work_dir(kit))?;
        std::fs::create_dir_all(options.out)?;
        let mut queue = native_commands(kit, options, games);
        let mut child = queue.pop_front().ok_or_else(|| std::io::Error::other("no game to build"))?.spawn()?;
        let (send, lines) = channel();
        read_lines(&mut child, &send);
        Ok(Job {
            kind: Kind::Build,
            child,
            queue,
            all_ok: true,
            send,
            #[cfg(windows)]
            places: (kit.to_path_buf(), options.out.to_path_buf()),
            lines,
            log: Vec::new(),
            file: std::fs::File::create(options.out.join("pocket-native-kit-log.txt")).ok(),
            games: Vec::new(),
            expected: games.len(),
            finished: None,
        })
    }

    pub fn start(kit: &Path, kind: Kind, out: &Path, keys: Option<&Path>, precache: bool, game_only: bool, roms: &[PathBuf]) -> std::io::Result<Job> {
        let mut child = command(kit, kind, out, keys, precache, game_only, roms).spawn()?;
        let (send, lines) = channel();
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn std::io::Read + Send>)].into_iter().flatten() {
            let send = send.clone();
            std::thread::spawn(move || {
                // progress lines end in a carriage return to be redrawn in
                // place, each one is a line here
                let mut reader = BufReader::new(stream);
                let mut buffer = Vec::new();
                while reader.read_until(b'\n', &mut buffer).is_ok_and(|n| n > 0) {
                    for part in String::from_utf8_lossy(&buffer).split('\r') {
                        let line = part.trim_end().to_owned();
                        if !line.is_empty() && send.send(line).is_err() {
                            return;
                        }
                    }
                    buffer.clear();
                }
            });
        }
        Ok(Job {
            kind,
            child,
            queue: VecDeque::new(),
            all_ok: true,
            send,
            #[cfg(windows)]
            places: (kit.to_path_buf(), out.to_path_buf()),
            lines,
            log: Vec::new(),
            file: std::fs::File::create(out.join("pocket-native-kit-log.txt")).ok(),
            games: Vec::new(),
            expected: if kind == Kind::Build { roms.len() } else { 0 },
            finished: None,
        })
    }

    /// takes in what the script said since, true when something changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Ok(line) = self.lines.try_recv() {
            self.read(&line);
            if let Some(file) = &mut self.file {
                let _ = writeln!(file, "{line}");
            }
            self.log.push(line);
            changed = true;
        }
        if self.log.len() > 4000 {
            self.log.drain(..self.log.len() - 4000);
        }
        if self.finished.is_none() {
            if let Ok(Some(status)) = self.child.try_wait() {
                if !status.success() {
                    self.all_ok = false;
                    if let Some(game) = self.games.last_mut() {
                        game.stage = Stage::Failed;
                    }
                }
                // the next game, the others going on past one that failed
                let next = self.queue.pop_front().map(|mut command| command.spawn());
                match next {
                    Some(Ok(mut child)) => {
                        read_lines(&mut child, &self.send);
                        self.child = child;
                    }
                    Some(Err(error)) => {
                        self.log.push(format!("could not start the next game's build, {error}"));
                        self.queue.clear();
                        self.finished = Some(false);
                    }
                    None => {
                        self.finished = Some(self.all_ok);
                        for game in self.games.iter_mut().filter(|game| game.stage != Stage::Failed) {
                            if self.all_ok || game.stage != Stage::Waiting {
                                game.stage = Stage::Done;
                            }
                        }
                    }
                }
                changed = true;
            }
        }
        changed
    }

    fn read(&mut self, line: &str) {
        if let Some(rest) = line.strip_prefix("== ") {
            let (first, name) = rest.split_once(' ').unwrap_or((rest, ""));
            if first.len() == 16 && first.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Some(last) = self.games.last_mut() {
                    last.stage = Stage::Done;
                }
                self.games.push(GameProgress { id: first.to_owned(), name: name.to_owned(), stage: Stage::Waiting });
                return;
            }
            let stage = if rest.starts_with("decompressing") || rest.starts_with("decrypting") {
                Some(Stage::Unpacking)
            } else if rest.starts_with("building the recompiler") {
                Some(Stage::Tools)
            } else if rest.starts_with("recompiling") {
                Some(Stage::Recompiling(0, 0))
            } else if rest.starts_with("putting Pocket Native together") || rest.starts_with("finding the game's shaders") || rest.starts_with("making the APK") || rest.starts_with("adding the DLC") {
                Some(Stage::Packing)
            } else if rest.starts_with("done") {
                Some(Stage::Done)
            } else {
                None
            };
            if let (Some(stage), Some(game)) = (stage, self.games.last_mut()) {
                game.stage = stage;
            }
        } else if let Some(rest) = line.strip_prefix("compiled ") {
            let numbers: Vec<u32> = rest.split(" of ").filter_map(|n| n.trim().parse().ok()).collect();
            if let ([done, of], Some(game)) = (numbers.as_slice(), self.games.last_mut()) {
                game.stage = Stage::Recompiling(*done, *of);
            }
        }
    }

    /// whether the build made APKs, which it says in its log.
    pub fn made_apks(&self) -> bool {
        self.log.iter().any(|line| line.starts_with("== APK: "))
    }

    /// how far the whole job is, from 0 to 1.
    pub fn fraction(&self) -> f32 {
        if self.finished == Some(true) {
            return 1.0;
        }
        let total = self.expected.max(self.games.len()).max(1) as f32;
        let done: f32 = self.games.iter().map(|game| stage_fraction(&game.stage)).sum();
        (done / total).min(0.99)
    }

    pub fn cancel(&mut self) {
        self.queue.clear();
        #[cfg(unix)]
        {
            let _ = Command::new("kill").args(["-TERM", &format!("-{}", self.child.id())]).status();
        }
        // PowerShell stopped from outside runs no finally: the whole tree
        // goes, the docker client with it, and the games a rebuild moved
        // aside are put back here, or the next rebuild builds them again
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = Command::new("taskkill").args(["/T", "/F", "/PID", &self.child.id().to_string()]).creation_flags(0x0800_0000).status();
            let _ = self.child.wait();
            restore(&self.places.0, &self.places.1);
        }
    }
}

/// what batch-rebuild's Restore does: each game moved to the kit's
/// .update\games goes back to its folder, or goes where one as big is back.
#[cfg_attr(not(windows), allow(dead_code))]
fn restore(kit: &Path, out: &Path) {
    let games = out.join("Pocket Native").join("pocket-native").join("games");
    let staging = kit.join(".update").join("games");
    let Ok(copies) = std::fs::read_dir(&staging) else { return };
    for copy in copies.flatten().map(|entry| entry.path()).filter(|path| path.extension().is_some_and(|extension| extension == "3ds")) {
        let Some(id) = copy.file_stem() else { continue };
        let game = games.join(id).join("game.3ds");
        let size = |path: &Path| std::fs::metadata(path).map(|meta| meta.len()).ok();
        if size(&game).is_some() && size(&game) == size(&copy) {
            let _ = std::fs::remove_file(&copy);
        } else if std::fs::create_dir_all(games.join(id)).is_ok() {
            let _ = std::fs::rename(&copy, &game);
        }
    }
    let _ = std::fs::remove_dir(&staging).and_then(|()| std::fs::remove_dir(kit.join(".update")));
}

/// how far a game is through its build: the recompiling most of it.
pub fn stage_fraction(stage: &Stage) -> f32 {
    match stage {
        Stage::Waiting => 0.0,
        Stage::Unpacking => 0.03,
        Stage::Tools => 0.05,
        Stage::Recompiling(done, of) if *of > 0 => 0.1 + 0.8 * *done as f32 / *of as f32,
        Stage::Recompiling(..) => 0.1,
        Stage::Packing => 0.92,
        Stage::Done | Stage::Failed => 1.0,
    }
}

pub fn stage_text(stage: &Stage) -> String {
    match stage {
        Stage::Waiting => "starting".into(),
        Stage::Unpacking => "unpacking the game".into(),
        Stage::Tools => "building the recompiler".into(),
        Stage::Recompiling(done, of) if *of > 0 => format!("recompiling, {done} of {of} files"),
        Stage::Recompiling(..) => "recompiling".into(),
        Stage::Packing => "putting it together".into(),
        Stage::Done => "done".into(),
        Stage::Failed => "failed, the log says why".into(),
    }
}

/// a command run quietly, with no console window of its own on Windows.
fn quiet(program: &str) -> Command {
    let mut command = Command::new(program);
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

/// the container engine the build uses, and whether it is running.
#[derive(Clone, Copy, PartialEq)]
pub enum Engine {
    Missing,
    Stopped(&'static str),
    Running(&'static str),
    /// the kit carries its programs and builds on this PC, the compiler
    /// downloaded on the first build.
    Native,
}

pub fn engine(kit: &Path) -> Engine {
    let recomp = kit.join("bin").join(if cfg!(windows) { "3dsrecomp.exe" } else { "3dsrecomp" });
    // the handhelds' engine, or the APK template, or both
    if recomp.is_file() && (has_handheld_engine(kit) || kit.join("bin").join("single-game.apk").is_file()) {
        return Engine::Native;
    }
    let order = if cfg!(windows) { ["docker", "podman"] } else { ["podman", "docker"] };
    let Some(name) = order.into_iter().find(|name| quiet(name).arg("--version").status().is_ok_and(|s| s.success())) else { return Engine::Missing };
    if quiet(name).arg("info").status().is_ok_and(|s| s.success()) {
        Engine::Running(name)
    } else {
        Engine::Stopped(name)
    }
}

/// whether the kit carries the engine the Linux handhelds run the games
/// with, besides the APK template
pub fn has_handheld_engine(kit: &Path) -> bool {
    kit.join("bin").join("aarch64").join("pocket-native").is_file()
}

/// Docker Desktop installed with winget, in a window of its own to follow.
pub fn install_docker() -> std::io::Result<()> {
    Command::new("cmd").args(["/c", "start", "powershell", "-NoExit", "-Command", "winget install -e --id Docker.DockerDesktop; Write-Host 'Start Docker Desktop, then press Check again in Pocket Native.'"]).spawn().map(drop)
}

/// what update's check says: the newer version out, None when this one is
/// the latest, or an error when it could not tell.
pub fn newer_version(kit: &Path) -> Result<Option<String>, ()> {
    let mut command = if cfg!(windows) {
        let mut command = quiet("powershell");
        command.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"]).arg(kit.join("scripts").join("update.ps1")).arg("-Check");
        command
    } else {
        let mut command = quiet("bash");
        command.arg(kit.join("scripts").join("update.sh")).arg("--check");
        command
    };
    let output = command.stdout(Stdio::piped()).current_dir(kit).output().map_err(drop)?;
    if !output.status.success() {
        return Err(());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text.lines().find(|line| line.contains(" is out")).and_then(|line| line.split_whitespace().skip_while(|word| *word != "Native").nth(1).map(str::to_owned)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_rebuild_puts_its_games_back() {
        let root = std::env::temp_dir().join(format!("pn-kit-restore-{}", std::process::id()));
        let (kit, out) = (root.join("kit"), root.join("out"));
        let staging = kit.join(".update").join("games");
        let games = out.join("Pocket Native").join("pocket-native").join("games");
        std::fs::create_dir_all(&staging).unwrap();
        std::fs::create_dir_all(games.join("A")).unwrap();
        // A's build had copied it back already, B's had not started
        std::fs::write(games.join("A").join("game.3ds"), b"aaaa").unwrap();
        std::fs::write(staging.join("A.3ds"), b"aaaa").unwrap();
        std::fs::write(staging.join("B.3ds"), b"bbbb").unwrap();
        restore(&kit, &out);
        assert_eq!(std::fs::read(games.join("A").join("game.3ds")).unwrap(), b"aaaa");
        assert_eq!(std::fs::read(games.join("B").join("game.3ds")).unwrap(), b"bbbb");
        assert!(!kit.join(".update").exists(), "nothing left for the next rebuild to bring back");
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn job_reading(lines: &[&str]) -> Job {
        let child = Command::new("true").spawn().expect("true runs");
        let (_send, receiver) = channel();
        let (send, receiver) = (_send, receiver);
        let mut job = Job { kind: Kind::Build, child, queue: VecDeque::new(), all_ok: true, send, lines: receiver, log: Vec::new(), games: Vec::new(), expected: 2, finished: None, file: None };
        for line in lines {
            job.read(line);
        }
        job
    }

    #[test]
    fn the_build_lines_tell_each_games_progress() {
        let job = job_reading(&[
            "== 0004000000030800 Mario Kart 7",
            "== building the recompiler and Pocket Native",
            "== recompiling the game for the handheld",
            "compiled 36 of 72",
        ]);
        assert_eq!(job.games.len(), 1);
        assert_eq!(job.games[0].name, "Mario Kart 7");
        assert!(job.games[0].stage == Stage::Recompiling(36, 72));
        assert!((job.fraction() - 0.25).abs() < 0.01, "{}", job.fraction());
        let job = job_reading(&["== 0004000000030800 Mario Kart 7", "compiled 72 of 72", "== 00040000000EC300 The Legend of Zelda: A Link Between Worlds"]);
        assert!(job.games[0].stage == Stage::Done && job.games[1].stage == Stage::Waiting);
    }

    #[test]
    fn a_pack_unpacks_into_its_folders() {
        let mut pack = Vec::new();
        for (name, mode, body) in [("scripts/build.sh", 0o755u32, &b"#!/bin/bash\n"[..]), ("README.md", 0o644, b"kit")] {
            pack.extend((name.len() as u32).to_le_bytes());
            pack.extend(name.as_bytes());
            pack.extend(mode.to_le_bytes());
            pack.extend((body.len() as u64).to_le_bytes());
            pack.extend(body);
        }
        let kit = std::env::temp_dir().join(format!("pn-kit-unpack-{}", std::process::id()));
        unpack_into(&pack, &kit).unwrap();
        assert_eq!(std::fs::read(kit.join("scripts").join("build.sh")).unwrap(), b"#!/bin/bash\n");
        assert_eq!(std::fs::read(kit.join("README.md")).unwrap(), b"kit");
        #[cfg(unix)]
        assert_eq!(std::os::unix::fs::PermissionsExt::mode(&std::fs::metadata(kit.join("scripts").join("build.sh")).unwrap().permissions()) & 0o777, 0o755);
        assert!(unpack_into(&pack[..pack.len() - 1], &kit).is_err());
        std::fs::remove_dir_all(&kit).unwrap();
    }
}
