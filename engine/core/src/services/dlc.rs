//! add-on content (DLC) installed beside the game, what the kit unpacked from
//! the DLC's .cia: for each DLC title a folder named after its title id, with
//! the title's TMD and each content's RomFS, the level-3 image a game reads,
//! as `<index, 4 hex digits>.romfs`.
//!
//! ```text
//! dlc/0004008C00012300/tmd
//! dlc/0004008C00012300/0000.romfs
//! dlc/0004008C00012300/0001.romfs
//! ```
//!
//! am:app answers from these what the console's title database would, and
//! the NCCH archive opens a content's RomFS on the SD card's media.

use std::path::{Path, PathBuf};

/// the high word of a DLC title's id.
pub const DLC_HIGH: u32 = 0x0004_008C;

/// one content of a DLC title, as its TMD lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Content {
    pub id: u32,
    pub index: u16,
    pub kind: u16,
    pub size: u64,
}

/// a DLC title installed beside the game.
#[derive(Debug, Clone)]
pub struct DlcTitle {
    pub title_id: u64,
    pub version: u16,
    pub contents: Vec<Content>,
    dir: PathBuf,
}

impl DlcTitle {
    /// the file holding a content's RomFS.
    pub fn romfs(&self, index: u16) -> PathBuf {
        self.dir.join(format!("{index:04X}.romfs"))
    }

    /// whether the content's data is there, which is what owning it means.
    pub fn has(&self, index: u16) -> bool {
        self.contents.iter().any(|content| content.index == index) && self.romfs(index).is_file()
    }

    /// the contents' sizes together.
    pub fn size(&self) -> u64 {
        self.contents.iter().map(|content| content.size).sum()
    }
}

/// where a signed TMD's body starts, past its signature.
fn body(tmd: &[u8]) -> Option<usize> {
    match u32::from_be_bytes(tmd.get(..4)?.try_into().ok()?) {
        0x10000 | 0x10003 => Some(0x240),
        0x10001 | 0x10004 => Some(0x140),
        0x10002 | 0x10005 => Some(0x80),
        _ => None,
    }
}

/// a TMD's title id, version and contents.
pub fn parse_tmd(tmd: &[u8]) -> Option<(u64, u16, Vec<Content>)> {
    let at = body(tmd)?;
    let be = |from: usize, len: usize| tmd.get(at + from..at + from + len).map(|bytes| bytes.iter().fold(0u64, |value, &byte| value << 8 | byte as u64));
    let title_id = be(0x4C, 8)?;
    let version = be(0x9C, 2)? as u16;
    let count = be(0x9E, 2)? as usize;
    let contents = (0..count)
        .map(|i| {
            let record = 0x9C4 + i * 0x30;
            Some(Content { id: be(record, 4)? as u32, index: be(record + 4, 2)? as u16, kind: be(record + 6, 2)? as u16, size: be(record + 8, 8)? })
        })
        .collect::<Option<Vec<_>>>()?;
    Some((title_id, version, contents))
}

/// the DLC titles in dir, each in a folder of its own with a TMD.
pub fn scan(dir: &Path) -> Vec<DlcTitle> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut titles: Vec<DlcTitle> = entries
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            let tmd = std::fs::read(dir.join("tmd")).ok()?;
            let (title_id, version, contents) = parse_tmd(&tmd)?;
            if (title_id >> 32) as u32 != DLC_HIGH {
                log::warn!("dlc: {} is not add-on content ({title_id:016X})", dir.display());
                return None;
            }
            Some(DlcTitle { title_id, version, contents, dir })
        })
        .collect();
    titles.sort_by_key(|title| title.title_id);
    titles
}

/// the DLC title with this id, if it is installed.
pub fn find(dir: Option<&Path>, title_id: u64) -> Option<DlcTitle> {
    scan(dir?).into_iter().find(|title| title.title_id == title_id)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// a TMD with an RSA-2048 signature for title_id, of the contents given
    /// as (id, index, size).
    pub fn tmd(title_id: u64, version: u16, contents: &[(u32, u16, u64)]) -> Vec<u8> {
        let mut data = vec![0u8; 0x240 + 0x9C4 + contents.len() * 0x30];
        data[..4].copy_from_slice(&0x10004u32.to_be_bytes());
        let body = &mut data[0x140..];
        body[0x4C..0x54].copy_from_slice(&title_id.to_be_bytes());
        body[0x9C..0x9E].copy_from_slice(&version.to_be_bytes());
        body[0x9E..0xA0].copy_from_slice(&(contents.len() as u16).to_be_bytes());
        for (i, &(id, index, size)) in contents.iter().enumerate() {
            let record = &mut body[0x9C4 + i * 0x30..];
            record[..4].copy_from_slice(&id.to_be_bytes());
            record[4..6].copy_from_slice(&index.to_be_bytes());
            record[6..8].copy_from_slice(&0x4001u16.to_be_bytes());
            record[8..16].copy_from_slice(&size.to_be_bytes());
        }
        data
    }

    #[test]
    fn a_tmd_reads_back() {
        let data = tmd(0x0004_008C_0001_2300, 0x0410, &[(0x10, 0, 0x8000), (0x11, 1, 0x20000)]);
        let (id, version, contents) = parse_tmd(&data).unwrap();
        assert_eq!(id, 0x0004_008C_0001_2300);
        assert_eq!(version, 0x0410);
        assert_eq!(contents[1], Content { id: 0x11, index: 1, kind: 0x4001, size: 0x20000 });
    }

    #[test]
    fn a_folder_of_dlc_is_found() {
        let root = std::env::temp_dir().join(format!("pn-dlc-test-{}", std::process::id()));
        let title = root.join("0004008C00012300");
        std::fs::create_dir_all(&title).unwrap();
        std::fs::write(title.join("tmd"), tmd(0x0004_008C_0001_2300, 0, &[(0x10, 0, 0x8000), (0x11, 1, 0x20000)])).unwrap();
        std::fs::write(title.join("0001.romfs"), b"x").unwrap();
        let found = find(Some(&root), 0x0004_008C_0001_2300).unwrap();
        assert!(found.has(1));
        assert!(!found.has(0));
        assert_eq!(found.size(), 0x28000);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
