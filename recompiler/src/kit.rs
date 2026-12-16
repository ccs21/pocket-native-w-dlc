//! the kit's build of a game for the handhelds without a container, what
//! scripts/container/inside.sh does: the game unpacked when it is a Z3DS
//! one, recompiled, its shaders found, and Pocket Native put together
//! around it in the output folder from the kit's own files.

use std::path::{Path, PathBuf};

use crate::build::{self, Event};
use crate::decrypt::{self, Keys};

/// where the system font and the Mii placeholder come from, Azahar's
/// open-source archives as C headers.
const FONT_URL: &str = "https://raw.githubusercontent.com/azahar-emu/azahar/c9e1e946a0b5d30a58ae14dee83c1f203a49622d/externals/open_source_archives/include/shared_font.app.romfs.h";
const MII_URL: &str = "https://raw.githubusercontent.com/azahar-emu/azahar/c9e1e946a0b5d30a58ae14dee83c1f203a49622d/externals/open_source_archives/include/mii.app.romfs.h";

/// where a game's APK goes, and what it's made from.
#[cfg(feature = "apk")]
pub struct ApkOut {
    /// the release's single-game template, scripts/android/make_template.sh, bin/single-game.apk in a release
    pub template: PathBuf,
    /// the folder the APK goes in.
    pub folder: PathBuf,
    /// the name under its icon, the game's own when none.
    pub name: Option<String>,
    /// where the user's signing key is kept.
    pub signing: PathBuf,
}

impl Kit<'_> {
    #[cfg(feature = "apk")]
    fn apk(&self) -> Option<&ApkOut> {
        self.apk.as_ref()
    }

    #[cfg(not(feature = "apk"))]
    fn apk(&self) -> Option<&()> {
        None
    }
}

pub struct Kit<'a> {
    pub rom: &'a Path,
    /// the folder the card's "Pocket Native" folder goes in.
    pub out: &'a Path,
    /// the kit's files: titles, scripts/device, the licences, and the
    /// handheld's engine at bin/aarch64/pocket-native.
    pub kit: &'a Path,
    /// where the build keeps what it makes along the way.
    pub work: &'a Path,
    pub precache: bool,
    /// the console's aes_keys.txt, for a game still encrypted and its Mii
    /// parts.
    pub keys: Option<&'a Path>,
    /// only the game's own folder, as the Android app takes it, without
    /// the handheld's engine, scripts and titles around it.
    pub game_only: bool,
    /// the game's add-on content, DLC .cia files, unpacked into the game's
    /// dlc folder for the engine (engine/core/src/services/dlc.rs).
    pub dlc: &'a [PathBuf],
    /// the shaders.txt a run of the game recorded, with its .vertex folder
    /// beside it, as a single-game APK leaves it where a PC reaches it:
    /// learned into the precache list, which it turns on.
    pub played: Option<&'a Path>,
    /// the console's shared font, a dump (shared_font.bin) in place of the
    /// open one, which has no Hangul.
    pub shared_font: Option<&'a Path>,
    /// a single game's APK to make, in place of the card's folder.
    #[cfg(feature = "apk")]
    pub apk: Option<ApkOut>,
    /// how to download a file, where curl isn't there to: an app's or a
    /// page's own way.
    pub fetch: Option<&'a (dyn Fn(&str) -> Result<Vec<u8>, String> + Sync)>,
}

impl Kit<'_> {
    /// the file at url, or a copy put in the work folder beforehand under
    /// its last name, as a web page does, having no curl.
    fn get(&self, url: &str) -> Result<Vec<u8>, String> {
        if let Ok(kept) = std::fs::read(self.work.join(url.rsplit('/').next().unwrap_or_default())) {
            return Ok(kept);
        }
        let download = |url: &str| self.fetch.map_or_else(|| fetch(url), |fetch| fetch(url));
        download(url).or_else(|error| {
            // a network that can't reach GitHub's raw files often reaches
            // jsDelivr's copy of the same commit
            let mut parts = url.strip_prefix("https://raw.githubusercontent.com/").map(|rest| rest.splitn(4, '/'));
            let Some((Some(owner), Some(repo), Some(commit), Some(path))) = parts.as_mut().map(|parts| (parts.next(), parts.next(), parts.next(), parts.next())) else {
                return Err(error);
            };
            download(&format!("https://cdn.jsdelivr.net/gh/{owner}/{repo}@{commit}/{path}")).map_err(|mirror| format!("{error}, and from jsDelivr, {mirror}"))
        })
    }
}

/// the addresses of the probes a game's profile.toml has, the at of each
/// [[probe]] in it, as decimal or 0x hex.
fn probe_addresses(profile: &str) -> Vec<u32> {
    let mut in_probe = false;
    let mut addresses = Vec::new();
    for line in profile.lines().map(str::trim) {
        if line.starts_with('[') {
            in_probe = line == "[[probe]]";
        } else if let Some(value) = line.strip_prefix("at").map(str::trim_start).and_then(|rest| rest.strip_prefix('=')).filter(|_| in_probe) {
            let value = value.split('#').next().unwrap_or("").trim().replace('_', "");
            let parsed = match value.strip_prefix("0x") {
                Some(hex) => u32::from_str_radix(hex, 16).ok(),
                None => value.parse().ok(),
            };
            addresses.extend(parsed);
        }
    }
    addresses
}

/// the build, saying how it goes through events as build::build does.
pub fn run(kit: &Kit, events: &(dyn Fn(Event) + Sync)) -> Result<(), String> {
    crate::compile::check()?;
    let prepared = prepare(kit, events)?;
    let start = std::time::Instant::now();
    events(Event::Note(format!("compiling {} files, {} at a time, the longest part", prepared.sources.len(), crate::compile::jobs())));
    let progress = |done, total| {
        events(Event::Compiled { done, total });
        true
    };
    crate::compile::compile(&prepared.dir, &prepared.sources, &prepared.library, &progress)?;
    let (most, gave_way) = (crate::compile::MOST_AT_ONCE.load(std::sync::atomic::Ordering::Relaxed), crate::compile::GAVE_WAY.load(std::sync::atomic::Ordering::Relaxed));
    events(Event::Note(format!("compiled in {} s, at most {most} at once, {gave_way} gave way for memory", start.elapsed().as_secs())));
    events(Event::Built { library: prepared.library.clone(), took: start.elapsed() });
    finish(kit, &prepared, events)
}

/// what prepare leaves for the compile and finish: the game unpacked, its
/// title id, and its C, in dir, with the library it compiles to.
pub struct Prepared {
    pub game: PathBuf,
    pub id: String,
    pub dir: PathBuf,
    pub sources: Vec<String>,
    pub library: PathBuf,
}

impl Prepared {
    /// kept in the work folder, for a host that compiles between two runs.
    fn path(work: &Path) -> PathBuf {
        work.join("prepared.txt")
    }

    pub fn save(&self, work: &Path) -> Result<(), String> {
        let mut text = format!("game\t{}\nid\t{}\ndir\t{}\nlibrary\t{}\n", self.game.display(), self.id, self.dir.display(), self.library.display());
        self.sources.iter().for_each(|source| text += &format!("source\t{source}\n"));
        std::fs::write(Self::path(work), text).map_err(|e| format!("{}, {e}", Self::path(work).display()))
    }

    pub fn load(work: &Path) -> Result<Prepared, String> {
        let text = std::fs::read_to_string(Self::path(work)).map_err(|e| format!("{}, {e}, the game isn't prepared", Self::path(work).display()))?;
        let mut prepared = Prepared { game: PathBuf::new(), id: String::new(), dir: PathBuf::new(), sources: Vec::new(), library: PathBuf::new() };
        for (key, value) in text.lines().filter_map(|line| line.split_once('\t')) {
            match key {
                "game" => prepared.game = value.into(),
                "id" => prepared.id = value.into(),
                "dir" => prepared.dir = value.into(),
                "library" => prepared.library = value.into(),
                "source" => prepared.sources.push(value.into()),
                _ => {}
            }
        }
        Ok(prepared)
    }
}

/// the game unpacked and recompiled to C, up to its compile.
pub fn prepare(kit: &Kit, events: &(dyn Fn(Event) + Sync)) -> Result<Prepared, String> {
    let at = |path: &Path, error: std::io::Error| format!("{}, {error}", path.display());
    let say = |text: String| events(Event::Note(text));
    std::fs::create_dir_all(kit.work).map_err(|e| at(kit.work, e))?;
    // zig's cache in work, cleared for each game rather than growing
    let cache = kit.work.join("zig-cache");
    let _ = std::fs::remove_dir_all(&cache);
    std::env::set_var("ZIG_GLOBAL_CACHE_DIR", &cache);
    std::env::set_var("ZIG_LOCAL_CACHE_DIR", &cache);
    let keys = kit.keys.map(decrypt::load_keys).transpose()?;
    let game = unpacked(kit.rom, kit.work, keys.as_ref(), &say)?;
    let id = title_id(&game)?;
    let name = std::fs::read_to_string(kit.kit.join("titles").join(&id).join("profile.toml"))
        .ok()
        .and_then(|profile| profile.lines().find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"').map(str::to_owned)));
    say(format!("== {id} {}", name.as_deref().unwrap_or("(no profile yet)")));

    say("== recompiling the game for the handheld".to_owned());
    // the places the handheld ran the interpreter at, for the build to take,
    // and none of this PC's own
    let played = kit.out.join("Pocket Native").join("pocket-native").join("games").join(&id).join("title.hints");
    std::env::set_var("RECOMP_HINTS", &played);
    if std::fs::metadata(&played).is_ok_and(|meta| meta.len() > 0) {
        say("== with the places the handheld interpreted".to_owned());
    }
    let recomp = kit.work.join("recomp").join(&id);
    let overrides = kit.kit.join("titles").join(&id).join("overrides");
    let profile = std::fs::read_to_string(kit.kit.join("titles").join(&id).join("profile.toml")).unwrap_or_default();
    let generated = build::generate(&game, |_| recomp.clone(), overrides.is_dir().then_some(overrides.as_path()), &probe_addresses(&profile), events)?;
    if let Some(parts) = generated.title.mii_parts() {
        std::fs::write(generated.dir.join("CFL_Res.dat"), parts).map_err(|error| format!("could not write the Mii parts, {error}"))?;
        say("the game carries the console's Mii parts, kept for Mii heads (experimental)".to_owned());
    }
    let library = generated.dir.join(recomp_abi::library_name(generated.title.program_id()));
    let prepared = Prepared { game, id, dir: generated.dir, sources: generated.sources, library };
    prepared.save(kit.work)?;
    Ok(prepared)
}

/// what comes after the compile: the shaders, the font, and Pocket Native
/// put together around the game.
pub fn finish(kit: &Kit, prepared: &Prepared, events: &(dyn Fn(Event) + Sync)) -> Result<(), String> {
    let at = |path: &Path, error: std::io::Error| format!("{}, {error}", path.display());
    let say = |text: String| events(Event::Note(text));
    let (game, id) = (&prepared.game, &prepared.id);
    let keys = kit.keys.map(decrypt::load_keys).transpose()?;
    // an APK's game is put together in the work folder, and goes into it
    let top = if kit.apk().is_some() { kit.work.join("apk-stage") } else { kit.out.join("Pocket Native") };
    if kit.apk().is_some() {
        let _ = std::fs::remove_dir_all(&top);
    }
    let pn = top.join("pocket-native");
    let games = pn.join("games").join(id);

    say("== finding the game's shaders".to_owned());
    // the title's own list first, with what the handheld built while it
    // played, then every other title's, whose lines count for the shaders
    // this one shares
    let titles = kit.kit.join("titles");
    let mut lists = Vec::new();
    let precache = kit.precache || kit.played.is_some();
    if precache {
        let mut own = titles.join(&id).join("shaders.txt");
        let played = kit.played.map(Path::to_path_buf).unwrap_or_else(|| pn.join("games").join(&id).join("data").join("shaders.txt"));
        let learned = kit.work.join(format!("played-{id}.txt"));
        let _ = std::fs::remove_file(&learned);
        let learning = played.is_file().then(|| std::panic::catch_unwind(|| crate::precache::learn_into(&game, &played, &learned)));
        if let Some(Ok(Ok(summary))) = learning {
            say(summary);
            copy(&learned, &top.join("shaders to share").join(format!("{id}.txt")))?;
            let text = std::fs::read_to_string(&learned).unwrap_or_default();
            let ours = std::fs::read_to_string(&own).unwrap_or_default();
            let mut lines: Vec<&str> = text.lines().skip(1).chain(ours.lines().skip(1)).collect();
            lines.sort_unstable();
            lines.dedup();
            own = kit.work.join(format!("own-{id}.txt"));
            let header = text.lines().next().unwrap_or_default();
            std::fs::write(&own, std::iter::once(header).chain(lines).map(|line| format!("{line}\n")).collect::<String>()).map_err(|e| at(&own, e))?;
        }
        lists.push(own);
        let others = std::fs::read_dir(&titles).into_iter().flatten().flatten().map(|entry| entry.path().join("shaders.txt"));
        lists.extend(others.filter(|list| list.is_file() && *list != titles.join(&id).join("shaders.txt")));
    }
    let vertex = kit.work.join("vertex");
    let _ = std::fs::remove_dir_all(&vertex);
    let lists: Vec<&Path> = lists.iter().map(PathBuf::as_path).collect();
    let found = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| crate::shaders::extract(&game, Some(&vertex), precache.then_some(lists.as_slice()), &say)));
    if !matches!(found, Ok(Ok(()))) {
        say("== none found, they get built as the game needs them".to_owned());
    }

    let font = kit.work.join("shared_font.bin");
    if !font.is_file() {
        say("== making the system font".to_owned());
        std::fs::write(&font, shared_font(&kit.get(FONT_URL)?)?).map_err(|e| at(&font, e))?;
    }

    say("== putting Pocket Native together".to_owned());
    let sysdata = games.join("sysdata");
    std::fs::create_dir_all(&sysdata).map_err(|e| at(&sysdata, e))?;
    if !kit.game_only && kit.apk().is_none() {
        copy(&kit.kit.join("bin").join("aarch64").join("pocket-native"), &pn.join("pocket-native"))?;
        let titles = pn.join("titles");
        let _ = std::fs::remove_dir_all(&titles);
        copy_tree(&kit.kit.join("titles"), &titles)?;
        for script in ["run.sh", "power.sh", "3ds.sh"] {
            copy(&kit.kit.join("scripts").join("device").join(script), &pn.join(script))?;
        }
        for licence in ["LICENSE", "CREDITS.md", "assets/fonts/OFL.txt", "assets/fonts/OFL-GowunDodum.txt", "bin/aarch64/THIRD_PARTY_LICENSES.txt"] {
            let from = kit.kit.join(licence);
            copy(&from, &pn.join(from.file_name().unwrap_or_default()))?;
        }
    }
    stripped(&prepared.library, &games.join("title.so"))?;
    match kit.shared_font {
        Some(own) => {
            say(format!("== the shared font from {}", own.display()));
            let target = sysdata.join("shared_font.bin");
            let font = own_font(own, kit.work, keys.as_ref())?;
            std::fs::write(&target, font).map_err(|e| at(&target, e))?;
        }
        None => copy(&font, &sysdata.join("shared_font.bin"))?,
    }
    mii_parts_everywhere(kit, keys.as_ref(), &prepared.dir, &pn, &say)?;

    if kit.apk().is_none() {
        // the handheld's ports list shows the game by its launcher beside
        // Pocket Native, named as the game, which FAT cards and Windows take
        let name = std::fs::read_to_string(kit.kit.join("titles").join(id).join("profile.toml"))
            .ok()
            .and_then(|profile| profile.lines().find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"').map(str::to_owned)))
            .unwrap_or_else(|| id.clone());
        let named: String = name.replace(": ", " - ").chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect();
        let launcher = top.join(format!("{named}.sh"));
        std::fs::write(&launcher, format!("#!/bin/bash\nexec \"$(dirname \"$0\")/pocket-native/run.sh\" {id}\n")).map_err(|e| at(&launcher, e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755));
        }
    }

    say("== copying the game".to_owned());
    let size = trimmed_size(&game).map_err(|e| at(&game, e))?;
    let mut from = std::fs::File::open(&game).map_err(|e| at(&game, e))?;
    // beside it first, a build from a built folder's own copy reading it whole
    let target = games.join("game.3ds");
    let part = games.join("game.3ds.part");
    {
        let mut to = std::fs::File::create(&part).map_err(|e| at(&part, e))?;
        std::io::copy(&mut std::io::Read::take(&mut from, size), &mut to).map_err(|e| at(&part, e))?;
    }
    drop(from);
    std::fs::rename(&part, &target).map_err(|e| at(&target, e))?;
    // the unpacked and decrypted copies, up to a card's size each
    for name in ["game.cci", "game.cia", "game.3ds", "game.decrypted.3ds"] {
        let _ = std::fs::remove_file(kit.work.join(name));
    }
    add_dlc(kit, keys.as_ref(), id, &games.join("dlc"), &say)?;
    let kept = games.join("vertex");
    let _ = std::fs::remove_dir_all(&kept);
    if vertex.join("vertex.txt").is_file() {
        for entry in std::fs::read_dir(&vertex).map_err(|e| at(&vertex, e))?.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if name == "vertex.txt" || name == "precache.txt" || name.ends_with(".pica") {
                copy(&entry.path(), &kept.join(&*name))?;
            }
        }
    }
    let _ = std::fs::remove_dir_all(kit.work.join("zig-cache"));
    #[cfg(feature = "apk")]
    if let Some(apk) = &kit.apk {
        let made = make_apk(kit, apk, id, &games, &say);
        let _ = std::fs::remove_dir_all(&top);
        made?;
    }
    Ok(())
}

/// the game put together in folder, made into its APK.
#[cfg(feature = "apk")]
fn make_apk(kit: &Kit, apk: &ApkOut, id: &str, folder: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    use crate::apk::{self, Source};
    say("== making the APK".to_owned());
    let title_id = u64::from_str_radix(id, 16).map_err(|_| format!("{id} is not a title id"))?;
    let smdh = smdh(&folder.join("game.3ds"));
    let label = apk.name.clone().filter(|name| !name.trim().is_empty()).or_else(|| smdh.as_ref().map(|(name, _)| name.clone())).unwrap_or_else(|| id.to_owned());
    let mut files = vec![
        ("lib/arm64-v8a/libgame.so".to_owned(), Source::File(folder.join("title.so"))),
        ("assets/game/game.3ds".to_owned(), Source::File(folder.join("game.3ds"))),
    ];
    for part in ["sysdata", "dlc", "vertex"] {
        add_tree(&folder.join(part), &format!("assets/game/{part}"), &mut files);
    }
    add_tree(&kit.kit.join("titles").join(id), &format!("assets/titles/{id}"), &mut files);
    let out = apk.folder.join(format!("{}.apk", file_name(&label)));
    apk::make(&apk::Apk { template: &apk.template, out: &out, package: apk::package_for(title_id), label: label.clone(), icon: smdh.map(|(_, icon)| icon), files, signing: &apk.signing })?;
    say(format!("== APK: {}", out.display()));
    Ok(())
}

/// every file under dir, as entries under name.
#[cfg(feature = "apk")]
fn add_tree(dir: &Path, name: &str, files: &mut Vec<(String, crate::apk::Source)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let inner = format!("{name}/{}", entry.file_name().to_string_lossy());
        if path.is_dir() {
            add_tree(&path, &inner, files);
        } else {
            files.push((inner, crate::apk::Source::File(path)));
        }
    }
}

/// a name as a file name Windows takes: its forbidden characters gone, and
/// no dot or space at its end.
pub fn file_name(name: &str) -> String {
    let named: String = name.replace(": ", " - ").replace('\n', " ").chars().filter(|c| !"\\/:*?\"<>|".contains(*c) && !c.is_control()).collect();
    let named = named.trim().trim_end_matches('.').trim().to_owned();
    if named.is_empty() { "game".to_owned() } else { named }
}

/// the game's name under its icon on the 3DS's home menu, in Korean, else
/// Japanese, else English, else any, and its 48x48 icon as RGBA, from the
/// icon file in a decrypted card image's first partition.
pub fn smdh(game: &Path) -> Option<(String, Vec<u8>)> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(game).ok()?;
    let mut read = |at: u64, len: usize| -> Option<Vec<u8>> {
        let mut data = vec![0u8; len];
        file.seek(SeekFrom::Start(at)).ok()?;
        file.read_exact(&mut data).ok()?;
        Some(data)
    };
    let header = read(0, 0x200)?;
    let partition = if &header[0x100..0x104] == b"NCSD" { u32::from_le_bytes(header[0x120..0x124].try_into().ok()?) as u64 * 0x200 } else { 0 };
    let ncch = read(partition, 0x200)?;
    if &ncch[0x100..0x104] != b"NCCH" {
        return None;
    }
    let exefs = partition + u32::from_le_bytes(ncch[0x1A0..0x1A4].try_into().ok()?) as u64 * 0x200;
    let table = read(exefs, 0xA0)?;
    let (offset, size) = table.chunks_exact(16).find(|entry| entry.starts_with(b"icon\0"))
        .map(|entry| (u32::from_le_bytes(entry[8..12].try_into().unwrap()), u32::from_le_bytes(entry[12..16].try_into().unwrap())))?;
    if size < 0x36C0 {
        return None;
    }
    let icon = read(exefs + 0x200 + offset as u64, 0x36C0)?;
    if &icon[..4] != b"SMDH" {
        return None;
    }
    let title = |language: usize| {
        let short = &icon[0x8 + language * 0x200..0x8 + language * 0x200 + 0x80];
        let units: Vec<u16> = short.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|&u| u != 0).collect();
        let text = String::from_utf16_lossy(&units).replace('\n', " ");
        Some(text.trim().to_owned()).filter(|text| !text.is_empty())
    };
    // Korean is the eighth of the sixteen, Japanese the first, English the second
    let name = [7, 0, 1].into_iter().chain(0..16).find_map(title)?;
    let mut rgba = vec![0u8; 48 * 48 * 4];
    for (index, color) in icon[0x24C0..0x24C0 + 48 * 48 * 2].chunks_exact(2).enumerate() {
        let color = u16::from_le_bytes([color[0], color[1]]);
        let (tile, inside) = (index / 64, index % 64);
        let x = (tile % 6) * 8 + (inside & 1 | (inside >> 1) & 2 | (inside >> 2) & 4);
        let y = (tile / 6) * 8 + ((inside >> 1) & 1 | (inside >> 2) & 2 | (inside >> 3) & 4);
        let at = (y * 48 + x) * 4;
        let (r, g, b) = ((color >> 11) & 0x1F, (color >> 5) & 0x3F, color & 0x1F);
        rgba[at..at + 4].copy_from_slice(&[(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8, 255]);
    }
    Some((name, rgba))
}

/// the DLC given unpacked into dir, which holds only those afterwards: a
/// build without DLC leaves the game none.
fn add_dlc(kit: &Kit, keys: Option<&Keys>, id: &str, dir: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(dir);
    if kit.dlc.is_empty() {
        return Ok(());
    }
    // a game's DLC shares its unique id, the low word's middle
    let game = u64::from_str_radix(id, 16).unwrap_or_default();
    for file in kit.dlc {
        say(format!("== adding the DLC {}", file.file_name().unwrap_or_default().to_string_lossy()));
        let title = decrypt::unpack_dlc(file, dir, keys)?;
        if (title as u32) >> 8 != (game as u32) >> 8 {
            say(format!("warning: the DLC {title:016X} may be another game's, this game is {id}"));
        }
    }
    Ok(())
}

/// the library without its symbol table, through zig's objcopy or the
/// llvm-strip beside the compiler, which keep the symbols the engine looks up.
fn stripped(from: &Path, to: &Path) -> Result<(), String> {
    let compiler = PathBuf::from(std::env::var_os("CC").unwrap_or_default());
    let llvm = compiler.with_file_name(if cfg!(windows) { "llvm-strip.exe" } else { "llvm-strip" });
    let mut strip = crate::compile::program(&compiler);
    if compiler.file_stem().is_some_and(|stem| stem == "zig") {
        strip.args(["objcopy", "--strip-all"]).args([from, to]);
    } else if llvm.is_file() {
        strip = crate::compile::program(&llvm);
        strip.arg("-o").args([to, from]);
    } else {
        return copy(from, to);
    }
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}, {e}", parent.display()))?;
    }
    if strip.status().is_ok_and(|s| s.success()) { Ok(()) } else { copy(from, to) }
}

/// the game itself, decrypted into work when it is a .cia or still
/// encrypted, and unpacked first when it is a Z3DS one.
fn unpacked(rom: &Path, work: &Path, keys: Option<&Keys>, say: &dyn Fn(String)) -> Result<PathBuf, String> {
    let extension = rom.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let mut game = rom.to_path_buf();
    if extension == "zcci" || extension == "zcia" {
        say(format!("== decompressing the .{extension} (Z3DS)"));
        // read as it goes, a game being up to 4 GiB and a phone or a page
        // not having that to spare
        use std::io::{BufRead, Read, Seek};
        use ruzstd::decoding::errors::{FrameDecoderError, ReadFrameHeaderError};
        let mut data = std::fs::File::open(rom).map_err(|e| format!("{}, {e}", rom.display()))?;
        let mut head = [0u8; 32];
        data.read_exact(&mut head).map_err(|_| "the Z3DS header is cut short")?;
        let skip = u16::from_le_bytes([head[10], head[11]]) as u64 + u32::from_le_bytes(head[12..16].try_into().unwrap()) as u64;
        let size = u64::from_le_bytes(head[24..32].try_into().unwrap());
        data.seek(std::io::SeekFrom::Start(skip)).map_err(|e| format!("{}, {e}", rom.display()))?;
        let mut data = std::io::BufReader::new(data);
        game = work.join(format!("game.{}", &extension[1..]));
        let mut file = std::fs::File::create(&game).map_err(|e| format!("{}, {e}", game.display()))?;
        let failed = |e: std::io::Error| format!("decompressing, {e}");
        // zstd's seekable format: a frame for each piece, the seek table in a frame to skip
        let mut written = 0;
        while !data.fill_buf().map_err(failed)?.is_empty() {
            let skipped = match ruzstd::decoding::StreamingDecoder::new(&mut data) {
                Ok(mut frame) => {
                    written += std::io::copy(&mut frame, &mut file).map_err(failed)?;
                    0
                }
                Err(FrameDecoderError::ReadFrameHeaderError(ReadFrameHeaderError::SkipFrame { length, .. })) => length as u64,
                Err(e) => return Err(format!("the Z3DS data, {e}")),
            };
            std::io::copy(&mut (&mut data).take(skipped), &mut std::io::sink()).map_err(failed)?;
        }
        if size != 0 && written != size {
            return Err(format!("the Z3DS game came out {written} bytes, its header says {size}"));
        }
    }
    if game.extension().is_some_and(|e| e.eq_ignore_ascii_case("cia")) {
        say("== decrypting the .cia".to_owned());
        let out = work.join("game.3ds");
        decrypt::decrypt(&game, &out, keys)?;
        return Ok(out);
    }
    if encrypted(&game)? {
        say("== decrypting the game".to_owned());
        let out = work.join("game.decrypted.3ds");
        decrypt::decrypt(&game, &out, keys)?;
        return Ok(out);
    }
    Ok(game)
}

/// whether a card image's first partition lacks the no-crypto flag, as one
/// encrypted or decrypted by an older tool that left the flag set.
fn encrypted(game: &Path) -> Result<bool, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(game).map_err(|e| format!("{}, {e}", game.display()))?;
    let mut header = [0u8; 0x200];
    if file.read_exact(&mut header).is_err() || &header[0x100..0x104] != b"NCSD" {
        return Ok(false);
    }
    let first = u32::from_le_bytes(header[0x120..0x124].try_into().unwrap()) as u64 * 0x200;
    let mut flags = [0u8];
    file.seek(SeekFrom::Start(first + 0x18F)).and_then(|_| file.read_exact(&mut flags)).map_err(|_| "the image's first partition is cut short")?;
    Ok(flags[0] & 4 == 0)
}

/// the image's title id, refusing one still encrypted.
fn title_id(game: &Path) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(game).map_err(|e| format!("{}, {e}", game.display()))?;
    let mut header = [0u8; 0x200];
    file.read_exact(&mut header).map_err(|_| format!("{} is not a .3ds/.cci image", game.display()))?;
    if &header[0x100..0x104] != b"NCSD" {
        return Err(format!("{} is not a .3ds/.cci image", game.display()));
    }
    let id = u64::from_le_bytes(header[0x108..0x110].try_into().unwrap());
    let first = u32::from_le_bytes(header[0x120..0x124].try_into().unwrap()) as u64 * 0x200;
    let mut ncch = [0u8; 0x200];
    file.seek(SeekFrom::Start(first)).and_then(|_| file.read_exact(&mut ncch)).map_err(|_| "the image's first partition is cut short")?;
    if &ncch[0x100..0x104] != b"NCCH" {
        return Err("the image's first partition is not an NCCH".into());
    }
    if ncch[0x18F] & 4 == 0 {
        return Err("the image is still encrypted after decrypting it".into());
    }
    Ok(format!("{id:016X}"))
}

/// the image without the card's padding: up to the end of its last
/// partition, as the card's table gives them.
fn trimmed_size(game: &Path) -> std::io::Result<u64> {
    use std::io::Read;
    let size = std::fs::metadata(game)?.len();
    let mut header = [0u8; 0x200];
    std::fs::File::open(game)?.read_exact(&mut header)?;
    let unit = 0x200u64 << header[0x18E];
    let end = (0..8)
        .map(|i| {
            let word = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap()) as u64;
            word(0x120 + 8 * i) + word(0x124 + 8 * i)
        })
        .max()
        .unwrap_or(0);
    Ok(if end > 0 && end * unit < size { end * unit } else { size })
}

/// the file at url, through curl, which Windows and Linux both have.
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let output = std::process::Command::new("curl").args(["-sSfL", "--connect-timeout", "30", url]).output().map_err(|e| format!("could not run curl, {e}"))?;
    if !output.status.success() {
        return Err(format!("could not download {url}, {}", String::from_utf8_lossy(&output.stderr).trim()));
    }
    Ok(output.stdout)
}

/// the bytes of an archive written out as a C header.
fn header_bytes(text: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(text);
    text.split("0x").skip(1).filter_map(|hex| u8::from_str_radix(hex.get(..2)?, 16).ok()).collect()
}

/// the files of a level 3 RomFS, by name.
fn romfs_files(data: &[u8]) -> Vec<(String, &[u8])> {
    let word = |at: usize| data.get(at..at + 4).map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize);
    let quad = |at: usize| data.get(at..at + 8).map(|bytes| u64::from_le_bytes(bytes.try_into().unwrap()) as usize);
    let (Some(0x28), Some(files_at), Some(files_size), Some(data_at)) = (word(0), word(0x1C), word(0x20), word(0x24)) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    let mut at = 0;
    while at + 0x20 <= files_size {
        let entry = files_at + at;
        let (Some(offset), Some(size), Some(name_size)) = (quad(entry + 8), quad(entry + 16), word(entry + 0x1C)) else { break };
        let name: Vec<u16> = data.get(entry + 0x20..entry + 0x20 + name_size).unwrap_or_default().chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        if let Some(bytes) = data.get(data_at + offset..data_at + offset + size) {
            files.push((String::from_utf16_lossy(&name), bytes));
        }
        at += 0x20 + (name_size + 3 & !3);
    }
    files
}

/// LZ11, as the system archives keep their files.
fn lz11(source: &[u8]) -> Option<Vec<u8>> {
    if source.first() != Some(&0x11) {
        return None;
    }
    let size = source.get(1..4).map(|bytes| bytes[0] as usize | (bytes[1] as usize) << 8 | (bytes[2] as usize) << 16)?;
    let mut out: Vec<u8> = Vec::with_capacity(size);
    let mut i = 4;
    while out.len() < size {
        let flags = *source.get(i)?;
        i += 1;
        for bit in 0..8 {
            if out.len() >= size {
                break;
            }
            if flags & (0x80 >> bit) == 0 {
                out.push(*source.get(i)?);
                i += 1;
                continue;
            }
            let byte = |k: usize| source.get(i + k).map(|&b| b as usize);
            let (count, distance) = match byte(0)? >> 4 {
                0 => {
                    let found = ((byte(0)? & 0xF) << 4 | byte(1)? >> 4) + 0x11;
                    let distance = (byte(1)? & 0xF) << 8 | byte(2)?;
                    i += 3;
                    (found, distance)
                }
                1 => {
                    let found = ((byte(0)? & 0xF) << 12 | byte(1)? << 4 | byte(2)? >> 4) + 0x111;
                    let distance = (byte(2)? & 0xF) << 8 | byte(3)?;
                    i += 4;
                    (found, distance)
                }
                short => {
                    let distance = (byte(0)? & 0xF) << 8 | byte(1)?;
                    i += 2;
                    (short + 1, distance)
                }
            };
            for _ in 0..count {
                let from = out.len().checked_sub(distance + 1)?;
                out.push(out[from]);
            }
        }
    }
    Some(out)
}

/// shared_font.bin, the 0x80-byte APT header and the BCFNT unrelocated,
/// from Azahar's open-source font archive.
fn shared_font(archive_header: &[u8]) -> Result<Vec<u8>, String> {
    let romfs = header_bytes(archive_header);
    let compressed = romfs_files(&romfs).into_iter().find(|(name, _)| name == "cbf_std.bcfnt.lz").ok_or("the font archive has no cbf_std.bcfnt.lz")?.1;
    let font = lz11(compressed).filter(|font| font.starts_with(b"CFNT")).ok_or("the font archive's font is not LZ11 BCFNT")?;
    Ok(font_as_dump(font))
}

/// the user's own shared font as the engine takes it, from whatever it came
/// in: a dump (shared_font.bin), the font itself (.bcfnt), the font's system
/// archive as a .cia installed over the console's, that archive's RomFS, or
/// any of them in a .zip. where there are several, the Korean one.
fn own_font(file: &Path, work: &Path, keys: Option<&decrypt::Keys>) -> Result<Vec<u8>, String> {
    let data = std::fs::read(file).map_err(|e| format!("{}, {e}", file.display()))?;
    let not_a_font = || format!("{} is not a shared font (.bcfnt, shared_font.bin, or the font's .cia, .romfs or a .zip of one)", file.display());
    if !data.starts_with(b"PK\x03\x04") {
        return font_in(&data, &file.to_string_lossy(), work, keys)?.map(|(font, _)| font).ok_or_else(not_a_font);
    }
    let mut found = None;
    for (name, entry) in zip_files(&data).map_err(|e| format!("{}, {e}", file.display()))? {
        if let Some((font, korean)) = font_in(&entry, &name, work, keys)? {
            if korean {
                return Ok(font);
            }
            found.get_or_insert(font);
        }
    }
    found.ok_or_else(not_a_font)
}

/// whether a font's name says it is the Korean one, as cbf_ko-Hang-KR is.
fn korean_name(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    name.contains("ko-hang") || name.contains("_ko") || name.contains("korea")
}

/// the shared font in one file's data as the engine takes it, and whether
/// it is the Korean one: None where the data is no font.
fn font_in(data: &[u8], name: &str, work: &Path, keys: Option<&decrypt::Keys>) -> Result<Option<(Vec<u8>, bool)>, String> {
    if data.starts_with(b"CFNT") {
        return Ok(Some((font_as_dump(data.to_vec()), korean_name(name))));
    }
    if data.len() > 0x84 && matches!(&data[0x80..0x84], b"CFNT" | b"CFNU") {
        return Ok(Some((data.to_vec(), korean_name(name))));
    }
    let unpacked;
    let romfs = if data.get(..4) == Some(&0x2020u32.to_le_bytes()[..]) {
        // the .cia written and its RomFS unpacked in the work folder, then
        // both taken away
        let dir = work.join("font-cia");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}, {e}", dir.display()))?;
        let cia = dir.join("font.cia");
        let result = std::fs::write(&cia, data).map_err(|e| format!("{}, {e}", cia.display())).and_then(|_| {
            let title = decrypt::unpack_archive(&cia, &dir, keys)?;
            let folder = dir.join(format!("{title:016X}"));
            std::fs::read(folder.join("0000.romfs")).map_err(|e| format!("{}, {e}", folder.display()))
        });
        let _ = std::fs::remove_dir_all(&dir);
        unpacked = result?;
        &unpacked[..]
    } else {
        data
    };
    let files = romfs_files(romfs);
    let fonts: Vec<&(String, &[u8])> = files.iter().filter(|(name, _)| name.starts_with("cbf_") && (name.ends_with(".bcfnt") || name.ends_with(".bcfnt.lz"))).collect();
    // the Korean font first, of the several a system archive may hold
    let Some((font_name, font)) = fonts.iter().find(|(name, _)| korean_name(name)).or_else(|| fonts.first()).copied() else { return Ok(None) };
    let font = if font_name.ends_with(".lz") { lz11(font).ok_or_else(|| format!("{font_name} in {name} is not LZ11"))? } else { font.to_vec() };
    if !font.starts_with(b"CFNT") {
        return Err(format!("{font_name} in {name} is not a BCFNT"));
    }
    Ok(Some((font_as_dump(font), korean_name(font_name) || korean_name(name))))
}

/// the files in a .zip, by name, stored or deflated: what its central
/// directory lists, folders left out.
fn zip_files(data: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let u16_at = |at: usize| data.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as usize).ok_or("a .zip cut short");
    let u32_at = |at: usize| data.get(at..at + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()) as usize).ok_or("a .zip cut short");
    // the end of the central directory, within the last 64 KiB and its comment
    let end = (0..data.len().saturating_sub(21)).rev().take(0x10000 + 22).find(|&at| data[at..].starts_with(b"PK\x05\x06")).ok_or("no .zip directory")?;
    let count = u16_at(end + 10)?;
    let mut at = u32_at(end + 16)?;
    let mut files = Vec::new();
    for _ in 0..count {
        if !data.get(at..).is_some_and(|rest| rest.starts_with(b"PK\x01\x02")) {
            return Err("a broken .zip directory".into());
        }
        let (method, packed, name_len, extra_len, comment_len, local) = (u16_at(at + 10)?, u32_at(at + 20)?, u16_at(at + 28)?, u16_at(at + 30)?, u16_at(at + 32)?, u32_at(at + 42)?);
        let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + name_len).ok_or("a .zip cut short")?).into_owned();
        at += 46 + name_len + extra_len + comment_len;
        if name.ends_with('/') {
            continue;
        }
        let start = local + 30 + u16_at(local + 26)? + u16_at(local + 28)?;
        let packed = data.get(start..start + packed).ok_or("a .zip cut short")?;
        let file = match method {
            0 => packed.to_vec(),
            8 => {
                let mut out = Vec::new();
                std::io::Read::read_to_end(&mut flate2::read::DeflateDecoder::new(packed), &mut out).map_err(|e| format!("{name} in the .zip, {e}"))?;
                out
            }
            // another way of packing, which no font is likely to come in
            _ => continue,
        };
        files.push((name, file));
    }
    Ok(files)
}

/// a BCFNT as the engine takes a shared font: the system's 0x80 byte header
/// before it, the font's pointers still counting from its own start.
fn font_as_dump(mut font: Vec<u8>) -> Vec<u8> {
    font[3] = b'U';
    let mut out = vec![0u8; 0x80];
    out[..12].copy_from_slice(&[2u32, 1, font.len() as u32].map(u32::to_le_bytes).concat());
    out.extend(font);
    out
}

/// whether data is the console's Mii parts: their version, then the twenty
/// parts' offsets in order, the first just past them, inside the file.
fn is_mii_parts(data: &[u8]) -> bool {
    let words: Vec<u32> = data.chunks_exact(4).take(21).map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap())).collect();
    words.len() == 21 && words[0] == 0x0509_0014 && words[1] == 0x54 && words[1..].windows(2).all(|pair| pair[0] <= pair[1]) && (words[20] as usize) < data.len()
}

/// the Mii parts in data, itself or a file of its RomFS.
fn mii_parts(data: &[u8]) -> Option<Vec<u8>> {
    std::iter::once(data).chain(romfs_files(data).into_iter().map(|(_, file)| file)).find(|found| is_mii_parts(found)).map(<[u8]>::to_vec)
}

/// the console's Mii parts in every game's sysdata, from the kit's folder,
/// a game that carries them (Animal Crossing: New Leaf does) or Nintendo's
/// servers with the keys' common key, kept in work for the builds after,
/// else Azahar's placeholder.
fn mii_parts_everywhere(kit: &Kit, keys: Option<&Keys>, recomp: &Path, pn: &Path, say: &dyn Fn(String)) -> Result<(), String> {
    let write = |path: &Path, data: &[u8]| std::fs::write(path, data).map_err(|e| format!("{}, {e}", path.display()));
    let kept = kit.work.join("mii_parts.dat");
    let own = ["CFL_Res.dat", "00000000.app.romfs"].iter().filter_map(|name| std::fs::read(kit.kit.join(name)).ok()).find_map(|data| mii_parts(&data));
    if let Some(parts) = own {
        write(&kept, &parts)?;
    } else if !kept.is_file() {
        if let Some(parts) = std::fs::read(recomp.join("CFL_Res.dat")).ok().or_else(|| keys.and_then(|keys| mii_parts_from_nintendo(kit, keys, say))) {
            write(&kept, &parts)?;
        }
    }
    let placeholder = kit.work.join("mii_placeholder.dat");
    if !kept.is_file() && !placeholder.is_file() {
        match kit.get(MII_URL).map(|header| mii_parts(&header_bytes(&header))) {
            Ok(Some(parts)) => write(&placeholder, &parts)?,
            _ => say("== no Mii placeholder, Mii heads stay blank".to_owned()),
        }
    }
    let (parts, placeholder) = (std::fs::read(&kept).ok(), std::fs::read(&placeholder).ok());
    for sysdata in std::fs::read_dir(pn.join("games")).into_iter().flatten().flatten().map(|entry| entry.path().join("sysdata")).filter(|dir| dir.is_dir()) {
        if let Some(parts) = &parts {
            write(&sysdata.join("CFL_Res.dat"), parts)?;
            let _ = std::fs::remove_file(sysdata.join("CFL_Res.placeholder.dat"));
        } else if let Some(parts) = &placeholder {
            write(&sysdata.join("CFL_Res.placeholder.dat"), parts)?;
        }
    }
    Ok(())
}

/// the console's Mii parts from Nintendo's update servers, the way a 3DS gets
/// its system data: the Mii data title's ticket, metadata and content, the
/// title key opened with the keys' common key.
fn mii_parts_from_nintendo(kit: &Kit, keys: &Keys, say: &dyn Fn(String)) -> Option<Vec<u8>> {
    const CDN: &str = "http://nus.cdn.c.shop.nintendowifi.net/ccs/download/0004009b00010202/";
    let (ticket, tmd) = match kit.get(&format!("{CDN}cetk")).and_then(|ticket| Ok((ticket, kit.get(&format!("{CDN}tmd"))?))) {
        Ok(both) => both,
        Err(error) => {
            say(format!("== Nintendo's servers can't be reached for the Mii parts, {error}"));
            return None;
        }
    };
    let Ok(key) = decrypt::title_key(&ticket, Some(keys)) else {
        say("== the aes_keys.txt has no common key, no Mii parts from Nintendo's servers".to_owned());
        return None;
    };
    for (id, index, kind, size) in decrypt::contents(&tmd).ok()? {
        let mut content = kit.get(&format!("{CDN}{id:08x}")).ok()?;
        content.truncate(size as usize);
        if kind & 1 != 0 {
            decrypt::cbc(&key, decrypt::content_iv(index), &mut content);
        }
        let mut plain = std::io::Cursor::new(Vec::new());
        decrypt::ncch(&mut std::io::Cursor::new(&content), 0, &mut plain, 0, content.len() as u64, Some(keys), true).ok()?;
        let ncch = plain.into_inner();
        let word = |at: usize| ncch.get(at..at + 4).map(|bytes| u32::from_le_bytes(bytes.try_into().unwrap()) as usize);
        // the RomFS's level 3, past the IVFC header and master hash, on a
        // block of its own
        let romfs = word(0x1B0)? * 0x200;
        let block = 1usize.checked_shl(word(romfs + 0x4C)? as u32)?;
        let level3 = ncch.get(romfs + (0x60 + word(romfs + 0x08)?).div_ceil(block) * block..)?;
        if let Some((_, parts)) = romfs_files(level3).into_iter().find(|(_, file)| is_mii_parts(file)) {
            say("== the console's Mii parts from Nintendo's servers, for Mii heads (experimental)".to_owned());
            return Some(parts.to_vec());
        }
    }
    None
}

/// copies a file, its permissions with it, the folder it goes in made.
fn copy(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}, {e}", parent.display()))?;
    }
    std::fs::copy(from, to).map(|_| ()).map_err(|e| format!("copying {} to {}, {e}", from.display(), to.display()))
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(from).map_err(|e| format!("{}, {e}", from.display()))?.flatten() {
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            copy(&entry.path(), &target)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_github_file_comes_from_jsdelivr_when_github_is_out_of_reach() {
        let asked = std::sync::Mutex::new(Vec::new());
        let fetch = |url: &str| {
            asked.lock().unwrap().push(url.to_owned());
            if url.starts_with("https://cdn.jsdelivr.net/") { Ok(b"font".to_vec()) } else { Err("blocked".to_owned()) }
        };
        let none = Path::new("/nonexistent-pocket-native-test");
        let kit = Kit { rom: none, out: none, kit: none, work: none, precache: false, keys: None, game_only: true, dlc: &[], played: None, shared_font: None, #[cfg(feature = "apk")] apk: None, fetch: Some(&fetch) };
        assert_eq!(kit.get(FONT_URL).unwrap(), b"font");
        assert_eq!(asked.lock().unwrap()[1], "https://cdn.jsdelivr.net/gh/azahar-emu/azahar@c9e1e946a0b5d30a58ae14dee83c1f203a49622d/externals/open_source_archives/include/shared_font.app.romfs.h");
    }

    /// a .zip's entries, the first deflated and the rest stored.
    fn zip_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let (mut out, mut directory) = (Vec::new(), Vec::new());
        for (index, (name, data)) in entries.iter().enumerate() {
            let (method, packed) = if index == 0 {
                let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
                std::io::Write::write_all(&mut encoder, data).unwrap();
                (8u16, encoder.finish().unwrap())
            } else {
                (0, data.to_vec())
            };
            let local = out.len() as u32;
            let sizes = [0u32, packed.len() as u32, data.len() as u32].map(u32::to_le_bytes).concat();
            out.extend(b"PK\x03\x04");
            out.extend([20u16, 0, method, 0, 0].map(u16::to_le_bytes).concat());
            out.extend(&sizes);
            out.extend([name.len() as u16, 0].map(u16::to_le_bytes).concat());
            out.extend(name.as_bytes());
            out.extend(&packed);
            directory.extend(b"PK\x01\x02");
            directory.extend([20u16, 20, 0, method, 0, 0].map(u16::to_le_bytes).concat());
            directory.extend(&sizes);
            directory.extend([name.len() as u16, 0, 0, 0, 0].map(u16::to_le_bytes).concat());
            directory.extend([0u32, local].map(u32::to_le_bytes).concat());
            directory.extend(name.as_bytes());
        }
        let at = out.len() as u32;
        out.extend(&directory);
        out.extend(b"PK\x05\x06");
        out.extend([0u16, 0, entries.len() as u16, entries.len() as u16].map(u16::to_le_bytes).concat());
        out.extend([directory.len() as u32, at].map(u32::to_le_bytes).concat());
        out.extend(0u16.to_le_bytes());
        out
    }

    /// a .zip of fonts gives its Korean one, whatever comes first, and one
    /// of no font is refused.
    #[test]
    fn a_zip_gives_its_korean_font() {
        let work = std::env::temp_dir().join(format!("pn-zip-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let zip = work.join("fonts.zip");
        std::fs::write(&zip, zip_of(&[("readme.txt", b"hello"), ("fonts/cbf_std.bcfnt", b"CFNTstandard"), ("fonts/cbf_ko-Hang-KR.bcfnt", b"CFNTkorean")])).unwrap();
        let font = own_font(&zip, &work, None).unwrap();
        assert_eq!(&font[0x80..], b"CFNUkorean");
        std::fs::write(&zip, zip_of(&[("cbf_std.bcfnt", b"CFNTstandard")])).unwrap();
        assert_eq!(&own_font(&zip, &work, None).unwrap()[0x80..], b"CFNUstandard");
        std::fs::write(&zip, zip_of(&[("readme.txt", b"hello")])).unwrap();
        assert!(own_font(&zip, &work, None).is_err());
        std::fs::remove_dir_all(&work).unwrap();
    }

    /// the probes' addresses, from [[probe]] tables only.
    #[test]
    fn probe_addresses_come_from_probe_tables() {
        let profile = "name = \"x\"\nat = 1\n\n[[probe]]\nat = 0x40_2338 # after the judge\nname = \"judge\"\n\n[[option]]\nat = 5\n\n[[probe]]\nat = 16\n";
        assert_eq!(probe_addresses(profile), vec![0x402338, 16]);
    }

    /// a real font file, PN_FONT_TEST naming it, comes out as a dump with
    /// Hangul in it.
    #[test]
    fn a_real_font_is_taken() {
        let Some(file) = std::env::var_os("PN_FONT_TEST").map(PathBuf::from) else { return };
        let work = std::env::temp_dir().join(format!("pn-font-{}", std::process::id()));
        std::fs::create_dir_all(&work).unwrap();
        let font = own_font(&file, &work, None).unwrap();
        assert_eq!(&font[0x80..0x84], b"CFNU");
        // the UTF-16 code of 가 somewhere in a CMAP
        assert!(font.windows(2).any(|pair| pair == [0x00, 0xAC]));
        assert!(!work.join("font-cia").exists());
        std::fs::remove_dir_all(&work).unwrap();
    }

    #[test]
    fn lz11_takes_literals_and_back_references() {
        // "ab", then three bytes from two back: "ababa"
        assert_eq!(lz11(&[0x11, 5, 0, 0, 0b0010_0000, b'a', b'b', 0x20, 0x01]).unwrap(), b"ababa");
    }

    #[test]
    fn a_z3ds_game_is_its_zstd_stream_after_the_header_and_metadata() {
        let dir = std::env::temp_dir().join(format!("z3ds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let game: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        let mut file = vec![0u8; 0x20];
        file[10..12].copy_from_slice(&0x20u16.to_le_bytes());
        file[12..16].copy_from_slice(&8u32.to_le_bytes());
        file[24..32].copy_from_slice(&(game.len() as u64).to_le_bytes());
        file.extend([0xAA; 8]);
        for piece in game.chunks(40_000) {
            file.extend(ruzstd::encoding::compress_to_vec(piece, ruzstd::encoding::CompressionLevel::Fastest));
        }
        file.extend(0x184D2A5Eu32.to_le_bytes());
        file.extend(4u32.to_le_bytes());
        file.extend([1, 2, 3, 4]);
        std::fs::write(dir.join("game.zcci"), &file).unwrap();
        let unpacked = unpacked(&dir.join("game.zcci"), &dir, None, &|_| {}).unwrap();
        assert_eq!(std::fs::read(unpacked).unwrap(), game);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_card_image_is_trimmed_to_its_last_partition() {
        let dir = std::env::temp_dir().join(format!("trim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut image = vec![0u8; 0x4000];
        image[0x120..0x124].copy_from_slice(&1u32.to_le_bytes());
        image[0x124..0x128].copy_from_slice(&3u32.to_le_bytes());
        std::fs::write(dir.join("game.3ds"), &image).unwrap();
        assert_eq!(trimmed_size(&dir.join("game.3ds")).unwrap(), 4 * 0x200);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
