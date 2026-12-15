#![cfg_attr(windows, windows_subsystem = "windows")]
//! Pocket Native's kit in a window: games dropped on it or picked, found in
//! folders, built into a folder of your choice with their progress shown,
//! every game rebuilt, and the kit updated.

mod games;
mod jobs;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

use eframe::egui;
use games::Game;
use jobs::{BuildOptions, Engine, GameBuild, Job, Kind};

const LOGO: &[u8] = include_bytes!("../../assets/logo/colour.rgba");

/// the colour logo's width, height and RGBA.
fn logo() -> ([usize; 2], &'static [u8]) {
    ([u16::from_le_bytes([LOGO[0], LOGO[1]]) as usize, u16::from_le_bytes([LOGO[2], LOGO[3]]) as usize], &LOGO[4..])
}

fn main() -> eframe::Result {
    let (kit, problem) = match jobs::kit_root() {
        Ok(kit) => (kit, None),
        Err(problem) => (PathBuf::new(), Some(problem)),
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_title("Pocket Native").with_inner_size([900.0, 640.0]).with_min_inner_size([640.0, 420.0]).with_drag_and_drop(true).with_icon(egui::IconData { rgba: logo().1.to_vec(), width: logo().0[0] as u32, height: logo().0[1] as u32 }),
        ..Default::default()
    };
    // winit takes no dropped files on Wayland: X11 where there is one
    #[cfg(target_os = "linux")]
    let options = match std::env::var_os("DISPLAY").filter(|display| !display.is_empty()) {
        Some(_) => eframe::NativeOptions { event_loop_builder: Some(Box::new(|builder| _ = winit::platform::x11::EventLoopBuilderExtX11::with_x11(builder))), ..options },
        None => options,
    };
    eframe::run_native("Pocket Native", options, Box::new(move |cc| Ok(Box::new(App::new(cc, kit, problem)))))
}

/// what the kit remembers between runs, beside it in kit.txt.
struct Saved {
    out: PathBuf,
    keys: Option<PathBuf>,
    /// the console's shared font, shared_font.bin, the open one has no
    /// Hangul: a Korean console's for Korean games and patches.
    font: Option<PathBuf>,
    precache: bool,
    game_only: bool,
    /// APKs for Android, one a game, in place of the card's folder.
    apk: bool,
    /// the names given to games' APKs, by title id, beside the kit in
    /// names.txt.
    names: std::collections::BTreeMap<u64, String>,
    /// a game's own shared font, by title id, over the one for every game,
    /// beside the kit in fonts.txt: a patch made for a font of its own.
    fonts: std::collections::BTreeMap<u64, PathBuf>,
}

/// whether the file is a shared font: a dump (shared_font.bin), the font
/// itself (.bcfnt), its system archive (.cia, .romfs), or a .zip of one.
fn is_font(file: &Path) -> bool {
    // the font's .cia or RomFS too, the build taking the font out of it
    std::fs::read(file).is_ok_and(|data| {
        data.starts_with(b"CFNT") || (data.len() > 0x84 && matches!(&data[0x80..0x84], b"CFNT" | b"CFNU")) || data.starts_with(&0x2020u32.to_le_bytes()) || data.starts_with(&0x28u32.to_le_bytes()) || data.starts_with(b"PK\x03\x04")
    })
}

impl Saved {
    fn load(kit: &Path) -> Saved {
        let text = std::fs::read_to_string(kit.join("kit.txt")).unwrap_or_default();
        let value = |key: &str| text.lines().find_map(|line| line.strip_prefix(key)).map(PathBuf::from);
        Saved {
            out: value("out=").unwrap_or_else(|| kit.join("build")),
            keys: value("keys=").or_else(|| Some(kit.join("aes_keys.txt")).filter(|keys| keys.is_file())),
            // one put beside the kit, as aes_keys.txt, is found by itself
            font: value("font=").filter(|font| font.is_file()).or_else(|| Some(kit.join("shared_font.bin")).filter(|font| font.is_file())),
            precache: text.lines().any(|line| line == "precache=1"),
            game_only: text.lines().any(|line| line == "game_only=1"),
            apk: !text.lines().any(|line| line == "apk=0"),
            names: std::fs::read_to_string(kit.join("names.txt"))
                .unwrap_or_default()
                .lines()
                .filter_map(|line| {
                    let (id, name) = line.split_once('\t')?;
                    Some((u64::from_str_radix(id, 16).ok()?, name.to_owned()))
                })
                .collect(),
            fonts: std::fs::read_to_string(kit.join("fonts.txt"))
                .unwrap_or_default()
                .lines()
                .filter_map(|line| {
                    let (id, path) = line.split_once('\t')?;
                    Some((u64::from_str_radix(id, 16).ok()?, PathBuf::from(path)))
                })
                .collect(),
        }
    }

    fn store(&self, kit: &Path) {
        let mut text = format!("out={}\n", self.out.display());
        if let Some(keys) = &self.keys {
            text += &format!("keys={}\n", keys.display());
        }
        if let Some(font) = &self.font {
            text += &format!("font={}\n", font.display());
        }
        if self.precache {
            text += "precache=1\n";
        }
        if self.game_only {
            text += "game_only=1\n";
        }
        if !self.apk {
            text += "apk=0\n";
        }
        let _ = std::fs::write(kit.join("kit.txt"), text);
        let names: String = self.names.iter().filter(|(_, name)| !name.trim().is_empty()).map(|(id, name)| format!("{id:016X}\t{}\n", name.replace(['\t', '\n'], " "))).collect();
        let _ = std::fs::write(kit.join("names.txt"), names);
        let fonts: String = self.fonts.iter().map(|(id, path)| format!("{id:016X}\t{}\n", path.display())).collect();
        let _ = std::fs::write(kit.join("fonts.txt"), fonts);
    }
}

const NOT_A_FONT: &str = "공용 폰트 파일이 아닙니다: .bcfnt, shared_font.bin, 폰트 .cia나 .romfs, 그것을 담은 .zip을 골라 주세요. / Not a shared font (.bcfnt, shared_font.bin, the font .cia or .romfs, or a .zip of one).";

/// what a file dialog was opened for, and what it gave.
enum Picked {
    Out(PathBuf),
    Keys(PathBuf),
    Font(PathBuf),
    Games(Vec<PathBuf>),
    /// a game's DLC, by its place in the list.
    Dlc(usize, Vec<PathBuf>),
    Played(usize, PathBuf),
    /// a game's own shared font, by its title id.
    GameFont(u64, PathBuf),
}

struct App {
    kit: PathBuf,
    saved: Saved,
    list: Vec<(String, String)>,
    games: Vec<Game>,
    icons: Vec<Option<egui::TextureHandle>>,
    logo: egui::TextureHandle,
    /// games still being read, off the window's thread.
    detecting: Option<Receiver<Game>>,
    job: Option<Job>,
    show_log: bool,
    engine: Option<Engine>,
    checking_engine: Option<Receiver<Engine>>,
    newer: Option<Receiver<Result<Option<String>, ()>>>,
    update: Option<Result<Option<String>, ()>>,
    message: Option<String>,
    /// the file dialog open, on a thread of its own: the window goes on
    /// reading its events meanwhile, as Wayland drops a window that stops
    picking: Option<Receiver<Option<Picked>>>,
}

impl App {
    fn new(cc: &eframe::CreationContext, kit: PathBuf, problem: Option<String>) -> App {
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        korean_font(&cc.egui_ctx);
        let (send, newer) = channel();
        let checking = kit.clone();
        std::thread::spawn(move || drop(send.send(jobs::newer_version(&checking))));
        let checking_engine = check_engine(&kit);
        let mut app = App {
            saved: Saved::load(&kit),
            list: games::compatibility(&kit),
            kit,
            games: Vec::new(),
            icons: Vec::new(),
            logo: cc.egui_ctx.load_texture("logo", egui::ColorImage::from_rgba_unmultiplied(logo().0, logo().1), egui::TextureOptions::LINEAR),
            detecting: None,
            job: None,
            show_log: false,
            engine: None,
            checking_engine: Some(checking_engine),
            newer: Some(newer),
            update: None,
            message: problem,
            picking: None,
        };
        if app.message.is_none() {
            if let Err(problem) = jobs::set_up_places(&app.kit) {
                app.message = Some(problem);
            }
        }
        if app.message.is_none() && !app.kit.join("scripts").join("build.sh").is_file() {
            app.message = Some("No Pocket Native kit around this program: put it in the kit's folder, beside its scripts folder.".into());
        }
        // games dropped on the program itself come as its arguments
        let given: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
        if !given.is_empty() {
            app.add(given);
        }
        app
    }

    /// reads the files given, each once, on a thread of its own.
    fn add(&mut self, paths: Vec<PathBuf>) {
        let paths: Vec<PathBuf> = paths
            .into_iter()
            .flat_map(|path| if path.is_dir() { games::scan(&path) } else { vec![path] })
            .filter(|path| games::is_game(path) && !self.games.iter().any(|game| &game.path == path))
            .collect();
        if paths.is_empty() {
            self.message = Some("No 3DS games there: the build takes .3ds, .cci, .cia, .zcci and .zcia files.".into());
            return;
        }
        self.message = None;
        let (send, receive) = channel();
        let (kit, list) = (self.kit.clone(), self.list.clone());
        std::thread::spawn(move || {
            for path in paths {
                if send.send(games::detect(&path, &kit, &list)).is_err() {
                    return;
                }
            }
        });
        self.detecting = Some(receive);
    }

    fn start(&mut self, kind: Kind) {
        let roms: Vec<PathBuf> = self.games.iter().filter(|game| game.selected).map(|game| game.path.clone()).collect();
        // the kit's own programs build each game here, with its DLC and APK
        if kind == Kind::Build && self.engine == Some(Engine::Native) {
            if !self.saved.apk && !jobs::has_handheld_engine(&self.kit) {
                self.message = Some("This kit makes APKs only: use the Android build. / 이 키트는 APK만 만듭니다: '안드로이드 빌드'를 눌러 주세요.".into());
                return;
            }
            let games: Vec<GameBuild> = self
                .games
                .iter()
                .filter(|game| game.selected)
                .map(|game| GameBuild { rom: game.path.clone(), dlc: game.dlc.clone(), played: game.played.clone(), font: game.id.and_then(|id| self.saved.fonts.get(&id).cloned()), name: game.id.and_then(|id| self.saved.names.get(&id).cloned()) })
                .collect();
            let options = BuildOptions { out: &self.saved.out, keys: self.saved.keys.as_deref(), font: self.saved.font.as_deref(), precache: self.saved.precache, game_only: self.saved.game_only, apk: self.saved.apk };
            match Job::start_native(&self.kit, &options, &games) {
                Ok(job) => {
                    self.job = Some(job);
                    self.message = None;
                }
                Err(error) => self.message = Some(format!("Could not start the build: {error}")),
            }
            return;
        }
        if kind == Kind::Build && (self.saved.apk || self.games.iter().any(|game| game.selected && !game.dlc.is_empty())) {
            self.message = Some("APKs and DLC need the kit's own programs, in its bin folder: a container build has neither.".into());
            return;
        }
        match Job::start(&self.kit, kind, &self.saved.out, self.saved.keys.as_deref(), self.saved.precache, self.saved.game_only, &roms) {
            Ok(job) => {
                self.job = Some(job);
                self.message = None;
            }
            Err(error) => self.message = Some(format!("Could not start the kit's script: {error}")),
        }
    }

    fn pick(&mut self, ctx: &egui::Context, dialog: impl FnOnce() -> Option<Picked> + Send + 'static) {
        let (send, picking) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = send.send(dialog());
            ctx.request_repaint();
        });
        self.picking = Some(picking);
    }

    fn running(&self) -> bool {
        self.job.as_ref().is_some_and(|job| job.finished.is_none())
    }
}

impl eframe::App for App {
    /// a build still going stops with the window, and what it left goes.
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Some(job) = &mut self.job {
            if job.finished.is_none() {
                job.cancel();
            }
        }
        jobs::clean_up(&self.kit);
        let _ = std::fs::remove_dir_all(self.kit.join("temp"));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let dropped: Vec<PathBuf> = ctx.input(|input| input.raw.dropped_files.iter().map(|file| file.path().to_path_buf()).collect());
        if !dropped.is_empty() {
            self.add(dropped);
        }
        if let Some(detecting) = &self.detecting {
            while let Ok(game) = detecting.try_recv() {
                let icon = game.icon.as_ref().map(|pixels| ctx.load_texture(game.path.display().to_string(), egui::ColorImage::from_rgba_unmultiplied([48, 48], pixels), egui::TextureOptions::LINEAR));
                self.icons.push(icon);
                self.games.push(game);
            }
        }
        let picked = match self.picking.as_ref().map(Receiver::try_recv) {
            Some(Ok(picked)) => Some(picked),
            Some(Err(TryRecvError::Disconnected)) => Some(None),
            _ => None,
        };
        if let Some(picked) = picked {
            self.picking = None;
            match picked {
                Some(Picked::Out(folder)) => {
                    self.saved.out = folder;
                    self.saved.store(&self.kit);
                }
                Some(Picked::Font(file)) => {
                    if is_font(&file) {
                        self.saved.font = Some(file);
                        self.saved.store(&self.kit);
                    } else {
                        self.message = Some(NOT_A_FONT.into());
                    }
                }
                Some(Picked::GameFont(id, file)) => {
                    if is_font(&file) {
                        self.saved.fonts.insert(id, file);
                        self.saved.store(&self.kit);
                    } else {
                        self.message = Some(NOT_A_FONT.into());
                    }
                }
                Some(Picked::Keys(file)) => {
                    self.saved.keys = Some(file);
                    self.saved.store(&self.kit);
                }
                Some(Picked::Games(paths)) => self.add(paths),
                Some(Picked::Played(index, file)) => {
                    if let Some(game) = self.games.get_mut(index) {
                        game.played = Some(file);
                    }
                }
                Some(Picked::Dlc(index, files)) => {
                    if let Some(game) = self.games.get_mut(index) {
                        for file in files {
                            if !game.dlc.contains(&file) {
                                game.dlc.push(file);
                            }
                        }
                    }
                }
                None => {}
            }
        }
        let idle = !self.running() && self.picking.is_none();
        if let Some(newer) = &self.newer {
            if let Ok(found) = newer.try_recv() {
                self.update = Some(found);
                self.newer = None;
            }
        }
        if let Some(checking) = &self.checking_engine {
            if let Ok(engine) = checking.try_recv() {
                self.engine = Some(engine);
                self.checking_engine = None;
            }
        }
        if let Some(job) = &mut self.job {
            let was_running = job.finished.is_none();
            job.poll();
            if was_running && job.finished.is_some() {
                jobs::clean_up(&self.kit);
            }
            if job.finished == Some(true) && job.kind == Kind::Update {
                self.update = Some(Ok(None));
            }
        }
        if self.running() || self.detecting.is_some() || self.newer.is_some() || self.checking_engine.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
        }

        egui::Panel::top("top").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let [width, height] = logo().0.map(|side| side as f32);
                ui.image((self.logo.id(), egui::vec2(36.0 * width / height, 36.0)));
                ui.heading("Pocket Native");
                ui.label(egui::RichText::new(env!("CARGO_PKG_VERSION")).weak());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let version = match &self.update {
                        Some(Ok(Some(version))) => Some(version.clone()),
                        _ => None,
                    };
                    match (&self.update, version) {
                        (_, Some(version)) => {
                            if ui.add_enabled(!self.running(), egui::Button::new(format!("Update to {version}"))).on_hover_text("Downloads the new version into this kit and builds every game in the build folder again").clicked() {
                                self.start(Kind::Update);
                            }
                        }
                        (None, _) => {
                            ui.label(egui::RichText::new("checking for updates").weak());
                        }
                        (Some(Ok(_)), _) => {
                            ui.label(egui::RichText::new("up to date").weak());
                        }
                        (Some(Err(())), _) => {}
                    }
                    let warning = egui::Color32::from_rgb(230, 150, 60);
                    let mut check_again = false;
                    match self.engine {
                        None => {
                            ui.label(egui::RichText::new("looking for Docker").weak());
                        }
                        Some(Engine::Running(engine)) => {
                            ui.label(egui::RichText::new(format!("builds with {engine}")).weak());
                        }
                        Some(Engine::Native) => {
                            ui.label(egui::RichText::new("builds on this PC").weak());
                        }
                        Some(Engine::Stopped(engine)) => {
                            check_again = ui.button("Check again").clicked();
                            let name = if engine == "docker" { "Docker Desktop" } else { "Podman" };
                            ui.colored_label(warning, format!("{name} isn't running: start it to build"));
                        }
                        Some(Engine::Missing) => {
                            check_again = ui.button("Check again").clicked();
                            if cfg!(windows) {
                                if ui.button("Install Docker Desktop").clicked() {
                                    if let Err(error) = jobs::install_docker() {
                                        self.message = Some(format!("Could not start winget: {error}"));
                                    }
                                }
                                ui.colored_label(warning, "The build needs Docker Desktop");
                            } else {
                                ui.colored_label(warning, "The build needs podman or Docker: install one with your package manager");
                            }
                        }
                    }
                    if check_again {
                        self.engine = None;
                        self.checking_engine = Some(check_engine(&self.kit));
                    }
                });
            });
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let hint = "모든 게임에 쓰는 3DS 시스템 공용 폰트입니다. 게임 줄에서 '게임 폰트'를 고른 게임은 그 폰트를 먼저 씁니다. 기본 공용 폰트에는 한글이 없어서 한국판 게임이나 한글패치 게임의 글자가 ????로 나올 수 있습니다. 한글이 든 공용 폰트(.bcfnt, shared_font.bin, 폰트 .cia나 .romfs, 또는 그것을 담은 .zip)를 고르세요. 여러 폰트가 들어 있으면 한국어 폰트를 씁니다.\nThe 3DS shared font for every game; a game given its own font on its row uses that one first. The built-in shared font has no Hangul: pick a shared_font.bin dumped from a Korean 3DS, or from Citra/Azahar's sysdata, for Korean games and patches.";
                ui.label("시스템 폰트 선택(옵션) / System font (optional)").on_hover_text(hint);
                let mut clear = false;
                match &self.saved.font {
                    Some(font) => {
                        ui.monospace(font.display().to_string());
                        clear = ui.add_enabled(idle, egui::Button::new("×").small()).on_hover_text("기본 폰트로 / back to the built-in one").clicked();
                    }
                    None => {
                        ui.label(egui::RichText::new("기본(한글 없음) / built-in, no Hangul").weak()).on_hover_text(hint);
                    }
                };
                if ui.add_enabled(idle, egui::Button::new("Choose…")).on_hover_text(hint).clicked() {
                    self.pick(&ctx, || rfd::FileDialog::new().add_filter("shared font (.bcfnt, .bin, .cia, .romfs, .zip)", &["bcfnt", "bin", "cia", "romfs", "zip"]).pick_file().map(Picked::Font));
                }
                if clear {
                    self.saved.font = None;
                    self.saved.store(&self.kit);
                }
            });
            ui.add_space(6.0);
        });

        egui::Panel::bottom("bottom").show(ui, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label("Build into");
                ui.monospace(self.saved.out.display().to_string());
                if ui.add_enabled(idle, egui::Button::new("Change…")).clicked() {
                    let out = self.saved.out.clone();
                    self.pick(&ctx, move || rfd::FileDialog::new().set_directory(out).pick_folder().map(Picked::Out));
                }
            });
            ui.horizontal(|ui| {
                ui.label("Console keys");
                match &self.saved.keys {
                    Some(keys) => ui.monospace(keys.display().to_string()),
                    None => ui.label(egui::RichText::new("none, needed only for encrypted games and .cia files").weak()),
                };
                if ui.add_enabled(idle, egui::Button::new("Choose…")).clicked() {
                    self.pick(&ctx, || rfd::FileDialog::new().add_filter("aes_keys.txt", &["txt"]).pick_file().map(Picked::Keys));
                }
            });
            ui.horizontal(|ui| {
                let precache = egui::Checkbox::new(&mut self.saved.precache, "Precache shaders");
                let hint = "Works out the shaders a game's 3D models need from its files, for the handheld to build the first time the game starts instead of while you play. That first start takes longer. Shaders it can't work out are built as the game needs them, as before. On a low-end device, turn this on.";
                if ui.add_enabled(idle, precache).on_hover_text(hint).changed() {
                    self.saved.store(&self.kit);
                }
                ui.label(egui::RichText::new("셰이더 목록이 있는 게임만 효과가 있습니다. 없는 게임은 한 번 플레이한 뒤 게임 줄의 '셰이더 기록…'으로 기록을 넣으세요.").weak());
            });
            let game_only = egui::Checkbox::new(&mut self.saved.game_only, "리눅스 빌드: 게임만 / Linux build: games only");
            let hint = "For a handheld or the Android app that already has Pocket Native: the build has just the games, without Pocket Native itself. Copy the \"Pocket Native\" folder it makes over the one you have; the games go in beside the ones there. An APK always has both.";
            if ui.add_enabled(idle, game_only).on_hover_text(hint).changed() {
                self.saved.store(&self.kit);
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let selected = self.games.iter().filter(|game| game.selected).count();
                let can = !self.running() && matches!(self.engine, Some(Engine::Running(_) | Engine::Native));
                // which the build makes, an APK a game or the handheld's
                // folder, chosen by the button rather than a setting
                let android = egui::Button::new(egui::RichText::new(format!("안드로이드 빌드 ({selected})")).size(18.0)).min_size(egui::vec2(160.0, 36.0));
                let android_hint = "Each game becomes an APK of its own, in the build folder, to install on a phone or an Android handheld: its icon starts the game straight away. Signed with your own key, made the first time in the kit's signing folder: keep it, an APK signed with another key won't install over the game, saves and all. The APK holds your game: for your own devices only, don't share it.";
                let linux = egui::Button::new(egui::RichText::new(format!("리눅스 빌드 ({selected})")).size(18.0)).min_size(egui::vec2(160.0, 36.0));
                let linux_hint = "The games in a Pocket Native folder for a Linux handheld (R36S, Anbernic and the like), to copy onto its card.";
                for (button, hint, apk) in [(android, android_hint, true), (linux, linux_hint, false)] {
                    if ui.add_enabled(can && selected > 0, button).on_hover_text(hint).clicked() {
                        self.saved.apk = apk;
                        self.saved.store(&self.kit);
                        self.start(Kind::Build);
                    }
                }
                if ui.add_enabled(can, egui::Button::new("리눅스 전체 다시 빌드").min_size(egui::vec2(0.0, 36.0))).on_hover_text("Builds every game in the build folder again, with the hints your handheld wrote down").clicked() {
                    self.start(Kind::Rebuild);
                }
                if self.running() && ui.button("Cancel").clicked() {
                    if let Some(job) = &mut self.job {
                        job.cancel();
                    }
                }
                if self.job.as_ref().is_some_and(|job| job.finished == Some(true) && job.kind != Kind::Update) && ui.button("Open the build folder").clicked() {
                    open(&self.saved.out);
                }
            });
            if let Some(message) = &self.message {
                ui.colored_label(egui::Color32::from_rgb(230, 150, 60), message);
            }
            ui.add_space(6.0);
        });

        egui::CentralPanel::default().show(ui, |ui| {
            if let Some(job) = &self.job {
                progress(ui, job, &mut self.show_log);
                ui.separator();
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(idle, egui::Button::new("Add games…")).clicked() {
                    self.pick(&ctx, || rfd::FileDialog::new().add_filter("3DS games", &games::EXTENSIONS).pick_files().map(Picked::Games));
                }
                if ui.add_enabled(idle, egui::Button::new("Find games in a folder…")).clicked() {
                    self.pick(&ctx, || rfd::FileDialog::new().pick_folder().map(|folder| Picked::Games(vec![folder])));
                }
                if !self.games.is_empty() && ui.add_enabled(!self.running(), egui::Button::new("Clear")).clicked() {
                    self.games.clear();
                    self.icons.clear();
                }
            });
            ui.add_space(4.0);
            if self.games.is_empty() {
                ui.centered_and_justified(|ui| {
                    ui.label(egui::RichText::new("Drop your 3DS games here\n.3ds, .cci, .cia, .zcci or .zcia").size(18.0).weak());
                });
                return;
            }
            let running = self.running();
            let (apk, mut names_changed, mut dlc_for, mut played_for, mut font_for) = (true, false, None, None, None);
            egui::ScrollArea::vertical().auto_shrink([false; 2]).show(ui, |ui| {
                egui::Grid::new("games").num_columns(5).spacing([12.0, 6.0]).striped(true).show(ui, |ui| {
                    for (index, (game, icon)) in self.games.iter_mut().zip(&self.icons).enumerate() {
                        ui.add_enabled(!running, egui::Checkbox::without_text(&mut game.selected));
                        match icon {
                            Some(icon) => ui.image((icon.id(), egui::vec2(32.0, 32.0))),
                            None => ui.allocate_response(egui::vec2(32.0, 32.0), egui::Sense::hover()),
                        };
                        ui.vertical(|ui| {
                            ui.set_min_width((ui.available_width() - 140.0).max(320.0));
                            ui.strong(&game.name).on_hover_text(game.path.display().to_string());
                            let mut detail = game.id.map_or_else(|| "title id unknown".to_owned(), |id| format!("{id:016X}"));
                            detail += &format!(" · {}", games::size_text(game.size));
                            if game.encrypted {
                                detail += " · encrypted, needs your console's keys";
                            }
                            ui.label(egui::RichText::new(detail).weak().small());
                            if apk {
                                if let Some(id) = game.id {
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("App name").small());
                                        let name = self.saved.names.entry(id).or_default();
                                        let edit = egui::TextEdit::singleline(name).hint_text("the game's own, as on the 3DS").desired_width(260.0);
                                        names_changed |= ui.add_enabled(!running, edit).on_hover_text("The name under the APK's icon. Empty: the game's own name from its home-menu data, Korean first.").changed();
                                        if !name.is_empty() && ui.add_enabled(!running, egui::Button::new("↺").small()).on_hover_text("Back to the game's own name").clicked() {
                                            name.clear();
                                            names_changed = true;
                                        }
                                    });
                                }
                            }
                            ui.horizontal(|ui| {
                                if ui.add_enabled(!running, egui::Button::new(format!("DLC… ({})", game.dlc.len())).small()).on_hover_text("Add the game's DLC, .cia files: the build unpacks them for the game to find").clicked() {
                                    dlc_for = Some(index);
                                }
                                if !game.dlc.is_empty() {
                                    let names: Vec<String> = game.dlc.iter().map(|path| path.file_name().unwrap_or_default().to_string_lossy().into_owned()).collect();
                                    ui.label(egui::RichText::new(names.join(", ")).weak().small());
                                    if ui.add_enabled(!running, egui::Button::new("×").small()).on_hover_text("No DLC for this game").clicked() {
                                        game.dlc.clear();
                                    }
                                }
                            });
                            ui.horizontal(|ui| {
                                let hint = "셰이더 기록: 기기에서 한 번 플레이한 뒤 Android/data/<앱>/files 폴더를 PC로 복사하고 그 안의 shaders.txt를 고르세요. 다음 빌드부터 그 셰이더를 첫 실행 때 미리 만들어 게임 중 끊김이 줄어듭니다.\nShaders a run recorded: after playing once, copy the device's Android/data/<app>/files folder to the PC and pick its shaders.txt. The build then has them made before the game starts.";
                                let label = if game.played.is_some() { "셰이더 기록 ✓" } else { "셰이더 기록… / Played shaders…" };
                                if ui.add_enabled(!running, egui::Button::new(label).small()).on_hover_text(hint).clicked() {
                                    played_for = Some(index);
                                }
                                if let Some(played) = &game.played {
                                    ui.label(egui::RichText::new(played.display().to_string()).weak().small());
                                    if ui.add_enabled(!running, egui::Button::new("×").small()).clicked() {
                                        game.played = None;
                                    }
                                }
                            });
                            if let Some(id) = game.id {
                                ui.horizontal(|ui| {
                                    let hint = "이 게임만 다른 공용 폰트를 씁니다(예: 전용 폰트가 필요한 한글패치). 고르면 위의 '시스템 폰트'보다 먼저 쓰고, 비워 두면 '시스템 폰트'를 따릅니다.\nA shared font for this game only, as a patch made for its own font needs, over the system font above. Empty: the system font.";
                                    let own = self.saved.fonts.get(&id).cloned();
                                    let label = if own.is_some() { "게임 폰트 ✓" } else { "게임 폰트… / Game font…" };
                                    if ui.add_enabled(!running, egui::Button::new(label).small()).on_hover_text(hint).clicked() {
                                        font_for = Some(id);
                                    }
                                    if let Some(own) = own {
                                        ui.label(egui::RichText::new(own.file_name().unwrap_or_default().to_string_lossy()).weak().small());
                                        if ui.add_enabled(!running, egui::Button::new("×").small()).clicked() {
                                            self.saved.fonts.remove(&id);
                                            names_changed = true;
                                        }
                                    }
                                });
                            }
                        });
                        match &game.status {
                            Some(status) => ui.colored_label(status_color(status), status).on_hover_text("From the compatibility list"),
                            None => ui.label(egui::RichText::new("not tried yet").weak()),
                        };
                        ui.end_row();
                    }
                });
            });
            if names_changed {
                self.saved.store(&self.kit);
            }
            if let Some(id) = font_for {
                self.pick(&ctx, move || rfd::FileDialog::new().add_filter("shared font (.bcfnt, .bin, .cia, .romfs, .zip)", &["bcfnt", "bin", "cia", "romfs", "zip"]).pick_file().map(|file| Picked::GameFont(id, file)));
            }
            if let Some(index) = played_for {
                self.pick(&ctx, move || rfd::FileDialog::new().add_filter("shaders.txt", &["txt"]).pick_file().map(|file| Picked::Played(index, file)));
            }
            if let Some(index) = dlc_for {
                self.pick(&ctx, move || rfd::FileDialog::new().add_filter("DLC (.cia)", &["cia"]).pick_files().map(|files| Picked::Dlc(index, files)));
            }
        });
    }
}

/// the container engine looked for off the window's thread, as docker info
/// can take a moment.
fn check_engine(kit: &Path) -> Receiver<Engine> {
    let (send, receive) = channel();
    let kit = kit.to_owned();
    std::thread::spawn(move || {
        let _ = send.send(jobs::engine(&kit));
    });
    receive
}

/// the job's overall bar, a bar a game, and its log behind a button.
fn progress(ui: &mut egui::Ui, job: &Job, show_log: &mut bool) {
    let what = match job.kind {
        Kind::Build => "Building",
        Kind::Rebuild => "Rebuilding every game",
        Kind::Update => "Updating Pocket Native",
    };
    let state = match job.finished {
        None => what.to_owned(),
        Some(true) => match job.kind {
            Kind::Update => "Updated. Copy the Pocket Native folder onto your card again.".into(),
            _ if job.made_apks() => "Done. The APKs are in the build folder: copy one to the phone or handheld and open it to install.".into(),
            _ => "Done. Copy the Pocket Native folder onto your handheld's card.".into(),
        },
        Some(false) => "Stopped with an error, the log below says where.".into(),
    };
    ui.strong(state);
    ui.add(egui::ProgressBar::new(job.fraction()).show_percentage().animate(job.finished.is_none()));
    for game in &job.games {
        ui.horizontal(|ui| {
            ui.add_sized([280.0, 18.0], egui::Label::new(if game.name.is_empty() { &game.id } else { &game.name }).truncate());
            ui.add(egui::ProgressBar::new(jobs::stage_fraction(&game.stage)).desired_width(220.0).text(jobs::stage_text(&game.stage)));
        });
    }
    ui.toggle_value(show_log, "Show the log");
    if *show_log {
        egui::ScrollArea::vertical().id_salt("log").max_height(180.0).stick_to_bottom(true).show(ui, |ui| {
            for line in &job.log {
                ui.monospace(line);
            }
        });
    }
}

fn status_color(status: &str) -> egui::Color32 {
    match status {
        "Plays well" => egui::Color32::from_rgb(110, 200, 110),
        "Playable" => egui::Color32::from_rgb(170, 210, 90),
        "Slow" | "Starts" => egui::Color32::from_rgb(230, 190, 70),
        _ => egui::Color32::from_rgb(220, 90, 80),
    }
}

/// shows a folder in the system's file manager.
fn open(folder: &Path) {
    let _ = std::fs::create_dir_all(folder);
    let opener = if cfg!(windows) { "explorer" } else { "xdg-open" };
    let _ = std::process::Command::new(opener).arg(folder).spawn();
}

/// a font with Hangul after egui's own, the system's, for Korean names of
/// games and folders: Malgun Gothic on Windows, Noto Sans CJK, Nanum or
/// another on Linux. Nothing is kept or copied, the file is only read.
fn korean_font(ctx: &egui::Context) {
    let candidates: &[&str] = if cfg!(windows) {
        &["C:\\Windows\\Fonts\\malgun.ttf", "C:\\Windows\\Fonts\\gulim.ttc"]
    } else {
        &[
            "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc",
            "/usr/share/fonts/truetype/nanum/NanumGothic.ttf",
            "/usr/share/fonts/nanum/NanumGothic.ttf",
            "/usr/share/fonts/truetype/unfonts-core/UnDotum.ttf",
            "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        ]
    };
    let windows_fonts = std::env::var_os("WINDIR").map(|dir| PathBuf::from(dir).join("Fonts").join("malgun.ttf"));
    let Some(bytes) = windows_fonts.into_iter().chain(candidates.iter().map(PathBuf::from)).find_map(|path| std::fs::read(path).ok()) else { return };
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert("korean".into(), std::sync::Arc::new(egui::FontData::from_owned(bytes)));
    for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
        fonts.families.entry(family).or_default().push("korean".into());
    }
    ctx.set_fonts(fonts);
}
