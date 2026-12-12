//! a single game's APK, made from the template the release carries
//! (scripts/android/make_template.sh) with no Android SDK: the template's
//! entries copied, its manifest given the game's package and name, its icons
//! the game's own, the game's files added, aligned as Android wants them,
//! and the whole signed with APK Signature Scheme v2 with the user's own
//! key, made the first time and kept.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// the template's placeholders for the package and the label.
pub const TEMPLATE_PACKAGE: &str = "pn.single.placeholder";
pub const TEMPLATE_LABEL: &str = "PN_SINGLE_LABEL";

/// where an entry's bytes come from.
pub enum Source {
    File(PathBuf),
    Bytes(Vec<u8>),
}

/// what goes into a game's APK.
pub struct Apk<'a> {
    pub template: &'a Path,
    pub out: &'a Path,
    /// the Android package name, io.github.pocketnative.g<title id>.
    pub package: String,
    /// the name under the icon.
    pub label: String,
    /// the game's 48x48 icon as RGBA, none to keep the template's.
    pub icon: Option<Vec<u8>>,
    /// the entries added, by their name in the APK.
    pub files: Vec<(String, Source)>,
    /// where the user's signing key is kept, made there the first time.
    pub signing: &'a Path,
}

/// the package name a game's APK goes by: its title id's, the same whatever
/// it is called, so that a rebuild installs over it, saves and all.
pub fn package_for(title_id: u64) -> String {
    format!("io.github.pocketnative.g{title_id:016x}")
}

fn err(what: impl std::fmt::Display) -> String {
    format!("making the APK, {what}")
}

// -- zip --------------------------------------------------------------------

/// an entry of the template.
struct TemplateEntry {
    name: String,
    method: u16,
    crc: u32,
    compressed: u32,
    size: u32,
    data_at: u64,
}

fn u16_at(data: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([data[at], data[at + 1]])
}

fn u32_at(data: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(data[at..at + 4].try_into().unwrap())
}

/// the template's entries, from its central directory.
fn read_template(data: &[u8]) -> Result<Vec<TemplateEntry>, String> {
    let bad = || err("the template is not a zip");
    let tail = data.len().saturating_sub(0x10000 + 22);
    let eocd = (tail..data.len().saturating_sub(21)).rev().find(|&at| u32_at(data, at) == 0x0605_4b50).ok_or_else(bad)?;
    let (count, mut at) = (u16_at(data, eocd + 10) as usize, u32_at(data, eocd + 16) as usize);
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if data.get(at..at + 46).is_none() || u32_at(data, at) != 0x0201_4b50 {
            return Err(bad());
        }
        let (name_len, extra_len, comment_len) = (u16_at(data, at + 28) as usize, u16_at(data, at + 30) as usize, u16_at(data, at + 32) as usize);
        let local = u32_at(data, at + 42) as usize;
        let name = String::from_utf8_lossy(data.get(at + 46..at + 46 + name_len).ok_or_else(bad)?).into_owned();
        let local_header = data.get(local..local + 30).ok_or_else(bad)?;
        let data_at = (local + 30 + u16_at(local_header, 26) as usize + u16_at(local_header, 28) as usize) as u64;
        entries.push(TemplateEntry { name, method: u16_at(data, at + 10), crc: u32_at(data, at + 16), compressed: u32_at(data, at + 20), size: u32_at(data, at + 24), data_at });
        at += 46 + name_len + extra_len + comment_len;
    }
    Ok(entries)
}

/// a written entry, for the central directory.
struct Written {
    name: String,
    method: u16,
    crc: u32,
    compressed: u32,
    size: u32,
    offset: u32,
}

/// a zip written as it goes, each entry's data aligned.
struct ZipWriter<W: Write + Seek> {
    out: W,
    at: u64,
    written: Vec<Written>,
}

const TOO_BIG: &str = "the game and its files come to over 4 GB, more than an APK can hold";

impl<W: Write + Seek> ZipWriter<W> {
    /// the local header, padded in its extra field so that the data starts
    /// on a multiple of align.
    fn header(&mut self, name: &str, method: u16, crc: u32, compressed: u32, size: u32, align: u64) -> Result<u32, String> {
        let offset = u32::try_from(self.at).map_err(|_| err(TOO_BIG))?;
        let start = self.at + 30 + name.len() as u64;
        let pad = (align - start % align) % align;
        let mut header = Vec::with_capacity(30 + name.len() + pad as usize);
        header.extend(0x0403_4b50u32.to_le_bytes());
        header.extend(20u16.to_le_bytes());
        header.extend(0x0800u16.to_le_bytes());
        header.extend(method.to_le_bytes());
        header.extend([0, 0, 0x21, 0]);
        header.extend(crc.to_le_bytes());
        header.extend(compressed.to_le_bytes());
        header.extend(size.to_le_bytes());
        header.extend((name.len() as u16).to_le_bytes());
        header.extend((pad as u16).to_le_bytes());
        header.extend(name.as_bytes());
        header.resize(header.len() + pad as usize, 0);
        self.out.write_all(&header).map_err(err)?;
        self.at += header.len() as u64;
        Ok(offset)
    }

    /// an entry as it was in the template, compressed or not.
    fn raw(&mut self, entry: &TemplateEntry, data: &[u8]) -> Result<(), String> {
        let align = if entry.method == 0 { alignment(&entry.name) } else { 1 };
        let offset = self.header(&entry.name, entry.method, entry.crc, entry.compressed, entry.size, align)?;
        let bytes = data.get(entry.data_at as usize..entry.data_at as usize + entry.compressed as usize).ok_or_else(|| err("the template is cut short"))?;
        self.out.write_all(bytes).map_err(err)?;
        self.at += bytes.len() as u64;
        self.written.push(Written { name: entry.name.clone(), method: entry.method, crc: entry.crc, compressed: entry.compressed, size: entry.size, offset });
        Ok(())
    }

    /// an entry stored, its CRC filled in after its data.
    fn stored(&mut self, name: &str, source: &Source) -> Result<(), String> {
        let offset = self.header(name, 0, 0, 0, 0, alignment(name))?;
        let header_end = self.at;
        let mut crc = crc32fast::Hasher::new();
        let mut size = 0u64;
        match source {
            Source::Bytes(bytes) => {
                crc.update(bytes);
                self.out.write_all(bytes).map_err(err)?;
                size = bytes.len() as u64;
            }
            Source::File(path) => {
                let mut file = File::open(path).map_err(|e| err(format!("{}, {e}", path.display())))?;
                let mut buffer = vec![0u8; 1 << 20];
                loop {
                    let read = file.read(&mut buffer).map_err(|e| err(format!("{}, {e}", path.display())))?;
                    if read == 0 {
                        break;
                    }
                    crc.update(&buffer[..read]);
                    self.out.write_all(&buffer[..read]).map_err(err)?;
                    size += read as u64;
                }
            }
        }
        let size = u32::try_from(size).map_err(|_| err(TOO_BIG))?;
        let crc = crc.finalize();
        self.at = header_end + size as u64;
        u32::try_from(self.at).map_err(|_| err(TOO_BIG))?;
        // the CRC and sizes into the local header, then back to the end
        self.out.seek(SeekFrom::Start(offset as u64 + 14)).map_err(err)?;
        self.out.write_all(&[crc.to_le_bytes(), size.to_le_bytes(), size.to_le_bytes()].concat()).map_err(err)?;
        self.out.seek(SeekFrom::Start(self.at)).map_err(err)?;
        self.written.push(Written { name: name.to_owned(), method: 0, crc, compressed: size, size, offset });
        Ok(())
    }

    /// the central directory and its end record, kept apart for the
    /// signature to go between them and the entries.
    fn directory(&self) -> Result<(Vec<u8>, Vec<u8>), String> {
        let mut directory = Vec::new();
        for entry in &self.written {
            directory.extend(0x0201_4b50u32.to_le_bytes());
            directory.extend(20u16.to_le_bytes());
            directory.extend(20u16.to_le_bytes());
            directory.extend(0x0800u16.to_le_bytes());
            directory.extend(entry.method.to_le_bytes());
            directory.extend([0, 0, 0x21, 0]);
            directory.extend(entry.crc.to_le_bytes());
            directory.extend(entry.compressed.to_le_bytes());
            directory.extend(entry.size.to_le_bytes());
            directory.extend((entry.name.len() as u16).to_le_bytes());
            directory.extend([0u8; 12]);
            directory.extend(entry.offset.to_le_bytes());
            directory.extend(entry.name.as_bytes());
        }
        let count = u16::try_from(self.written.len()).map_err(|_| err("too many files"))?;
        let mut end = Vec::new();
        end.extend(0x0605_4b50u32.to_le_bytes());
        end.extend([0u8; 4]);
        end.extend(count.to_le_bytes());
        end.extend(count.to_le_bytes());
        end.extend((directory.len() as u32).to_le_bytes());
        end.extend(u32::try_from(self.at).map_err(|_| err(TOO_BIG))?.to_le_bytes());
        end.extend([0u8; 2]);
        Ok((directory, end))
    }
}

/// where an entry's data starts: native libraries on a 16 KiB page, as
/// Android 15 wants them, the game on a 4 KiB one, for it to be mapped where
/// it is, the rest on 4 bytes, as zipalign does.
fn alignment(name: &str) -> u64 {
    if name.ends_with(".so") {
        16384
    } else if name.starts_with("assets/game/") {
        4096
    } else {
        4
    }
}

// -- the manifest -----------------------------------------------------------

/// the binary manifest with every string holding a placeholder given the
/// game's own: its string pool written again, the rest as it was.
pub fn patch_manifest(xml: &[u8], package: &str, label: &str) -> Result<Vec<u8>, String> {
    let bad = |what: &str| err(format!("the template's manifest {what}"));
    if xml.len() < 8 || u16_at(xml, 0) != 0x0003 {
        return Err(bad("is not binary XML"));
    }
    let pool_at = u16_at(xml, 2) as usize;
    if xml.len() < pool_at + 28 || u16_at(xml, pool_at) != 0x0001 {
        return Err(bad("has no string pool first"));
    }
    let pool = &xml[pool_at..];
    let (header_size, pool_size) = (u16_at(pool, 2) as usize, u32_at(pool, 4) as usize);
    let (count, styles, flags) = (u32_at(pool, 8) as usize, u32_at(pool, 12) as usize, u32_at(pool, 16));
    let (strings_start, styles_start) = (u32_at(pool, 20) as usize, u32_at(pool, 24) as usize);
    let utf8 = flags & 0x100 != 0;
    if pool.len() < pool_size || pool_size < header_size + 4 * (count + styles) {
        return Err(bad("has a string pool cut short"));
    }
    let mut strings = Vec::with_capacity(count);
    for i in 0..count {
        let at = strings_start + u32_at(pool, header_size + 4 * i) as usize;
        strings.push(read_pool_string(pool, at, utf8).ok_or_else(|| bad("has a string it can't read"))?);
    }
    let replaced: Vec<String> = strings.iter().map(|text| text.replace(TEMPLATE_PACKAGE, package).replace(TEMPLATE_LABEL, label)).collect();
    if replaced == strings {
        return Err(bad("has no placeholders"));
    }

    let mut data = Vec::new();
    let mut offsets = Vec::with_capacity(count);
    for text in &replaced {
        offsets.push(data.len() as u32);
        write_pool_string(&mut data, text, utf8);
    }
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let style_data = if styles > 0 { pool.get(styles_start..pool_size).ok_or_else(|| bad("has its styles cut short"))? } else { &[][..] };
    let style_offsets = &pool[header_size + 4 * count..header_size + 4 * (count + styles)];
    let new_strings_start = header_size + 4 * (count + styles);
    let new_styles_start = if styles > 0 { new_strings_start + data.len() } else { 0 };
    let new_size = new_strings_start + data.len() + style_data.len();

    let mut out = Vec::with_capacity(xml.len() + new_size);
    out.extend(&xml[..pool_at]);
    let mut header = pool[..header_size].to_vec();
    header[4..8].copy_from_slice(&(new_size as u32).to_le_bytes());
    header[16..20].copy_from_slice(&(flags & !1).to_le_bytes());
    header[20..24].copy_from_slice(&(new_strings_start as u32).to_le_bytes());
    header[24..28].copy_from_slice(&(new_styles_start as u32).to_le_bytes());
    out.extend(header);
    offsets.iter().for_each(|offset| out.extend(offset.to_le_bytes()));
    out.extend(style_offsets);
    out.extend(&data);
    out.extend(style_data);
    out.extend(&xml[pool_at + pool_size..]);
    let total = out.len() as u32;
    out[4..8].copy_from_slice(&total.to_le_bytes());
    Ok(out)
}

/// a string pool's length, one or two units, the high bit of the first
/// saying there is a second.
fn pool_length(pool: &[u8], at: &mut usize, utf8: bool) -> Option<usize> {
    if utf8 {
        let first = *pool.get(*at)? as usize;
        *at += 1;
        if first & 0x80 != 0 {
            let second = *pool.get(*at)? as usize;
            *at += 1;
            return Some((first & 0x7F) << 8 | second);
        }
        Some(first)
    } else {
        let first = u16::from_le_bytes(pool.get(*at..*at + 2)?.try_into().ok()?) as usize;
        *at += 2;
        if first & 0x8000 != 0 {
            let second = u16::from_le_bytes(pool.get(*at..*at + 2)?.try_into().ok()?) as usize;
            *at += 2;
            return Some((first & 0x7FFF) << 16 | second);
        }
        Some(first)
    }
}

fn read_pool_string(pool: &[u8], mut at: usize, utf8: bool) -> Option<String> {
    if utf8 {
        pool_length(pool, &mut at, true)?;
        let bytes = pool_length(pool, &mut at, true)?;
        Some(String::from_utf8_lossy(pool.get(at..at + bytes)?).into_owned())
    } else {
        let units = pool_length(pool, &mut at, false)?;
        let raw = pool.get(at..at + units * 2)?;
        Some(String::from_utf16_lossy(&raw.chunks_exact(2).map(|unit| u16::from_le_bytes([unit[0], unit[1]])).collect::<Vec<_>>()))
    }
}

fn write_pool_string(out: &mut Vec<u8>, text: &str, utf8: bool) {
    let units = text.encode_utf16().count();
    if utf8 {
        for length in [units, text.len()] {
            if length > 0x7F {
                out.extend([0x80 | (length >> 8) as u8, length as u8]);
            } else {
                out.push(length as u8);
            }
        }
        out.extend(text.as_bytes());
        out.push(0);
    } else {
        if units > 0x7FFF {
            out.extend(((0x8000 | (units >> 16)) as u16).to_le_bytes());
        }
        out.extend((units as u16).to_le_bytes());
        text.encode_utf16().for_each(|unit| out.extend(unit.to_le_bytes()));
        out.extend([0, 0]);
    }
}

// -- the icon ---------------------------------------------------------------

/// a PNG's width and height, from its header.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    (png.get(..8)? == b"\x89PNG\r\n\x1a\n" && png.get(12..16)? == b"IHDR").then(|| (u32::from_be_bytes(png[16..20].try_into().unwrap()), u32::from_be_bytes(png[20..24].try_into().unwrap())))
}

/// the 48x48 icon on a side x side square, scaled smoothly to fill the
/// middle `fill` of it, the rest clear.
pub fn icon_image(icon: &[u8], side: u32, fill: f32) -> Vec<u8> {
    let mut out = vec![0u8; (side * side * 4) as usize];
    let inner = (side as f32 * fill).round();
    let start = (side as f32 - inner) / 2.0;
    let sample = |x: f32, y: f32| -> [f32; 4] {
        // bilinear, between the icon's pixel centres
        let (x, y) = ((x - 0.5).clamp(0.0, 47.0), (y - 0.5).clamp(0.0, 47.0));
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(47), (y0 + 1).min(47));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let pixel = |x: usize, y: usize| -> [f32; 4] {
            let at = (y * 48 + x) * 4;
            [icon[at] as f32, icon[at + 1] as f32, icon[at + 2] as f32, icon[at + 3] as f32]
        };
        let (a, b, c, d) = (pixel(x0, y0), pixel(x1, y0), pixel(x0, y1), pixel(x1, y1));
        std::array::from_fn(|i| (a[i] * (1.0 - fx) + b[i] * fx) * (1.0 - fy) + (c[i] * (1.0 - fx) + d[i] * fx) * fy)
    };
    for y in 0..side {
        for x in 0..side {
            let (u, v) = ((x as f32 + 0.5 - start) / inner * 48.0, (y as f32 + 0.5 - start) / inner * 48.0);
            if !(0.0..48.0).contains(&u) || !(0.0..48.0).contains(&v) {
                continue;
            }
            let at = ((y * side + x) * 4) as usize;
            for (byte, value) in out[at..at + 4].iter_mut().zip(sample(u, v)) {
                *byte = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

/// RGBA as a PNG, its image data stored in zlib's uncompressed blocks.
pub fn encode_png(rgba: &[u8], width: u32, height: u32) -> Vec<u8> {
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let start = out.len();
        out.extend(kind);
        out.extend(data);
        let crc = crc32fast::hash(&out[start..]);
        out.extend(crc.to_be_bytes());
    }
    let mut raw = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks_exact(width as usize * 4) {
        raw.push(0);
        raw.extend(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push((i + 1 == blocks.len()) as u8);
        zlib.extend((block.len() as u16).to_le_bytes());
        zlib.extend((!(block.len() as u16)).to_le_bytes());
        zlib.extend(*block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    zlib.extend((b << 16 | a).to_be_bytes());
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    header.extend([8, 6, 0, 0, 0]);
    chunk(&mut png, b"IHDR", &header);
    chunk(&mut png, b"IDAT", &zlib);
    chunk(&mut png, b"IEND", &[]);
    png
}

/// the game's icon in place of one of the template's: a legacy icon filled
/// to its edges, an adaptive icon's foreground inside the middle two thirds
/// that every launcher's mask leaves.
fn icon_for(name: &str, template_png: &[u8], icon: &[u8]) -> Option<Vec<u8>> {
    let file = name.rsplit('/').next()?;
    let fill = match file {
        "ic_launcher.png" => 1.0,
        "ic_launcher_foreground.png" => 0.6,
        _ => return None,
    };
    let (width, height) = png_size(template_png)?;
    let side = width.min(height);
    Some(encode_png(&icon_image(icon, side, fill), side, side))
}

// -- signing ----------------------------------------------------------------

/// the user's signing key, made the first time in dir and kept there: an
/// APK signed with another one will not install over it.
pub struct Signer {
    key: p256::ecdsa::SigningKey,
    certificate: Vec<u8>,
}

impl Signer {
    pub fn load_or_make(dir: &Path) -> Result<Signer, String> {
        use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
        let (key_file, certificate_file) = (dir.join("key.pk8"), dir.join("certificate.der"));
        if let (Ok(key), Ok(certificate)) = (std::fs::read(&key_file), std::fs::read(&certificate_file)) {
            let key = p256::ecdsa::SigningKey::from_pkcs8_der(&key).map_err(|e| err(format!("{} can't be read, {e}", key_file.display())))?;
            return Ok(Signer { key, certificate });
        }
        let key = p256::ecdsa::SigningKey::random(&mut rand_core::OsRng);
        let certificate = certificate(&key)?;
        std::fs::create_dir_all(dir).map_err(|e| err(format!("{}, {e}", dir.display())))?;
        let pkcs8 = key.to_pkcs8_der().map_err(err)?;
        std::fs::write(&key_file, pkcs8.as_bytes()).map_err(|e| err(format!("{}, {e}", key_file.display())))?;
        std::fs::write(&certificate_file, &certificate).map_err(|e| err(format!("{}, {e}", certificate_file.display())))?;
        Ok(Signer { key, certificate })
    }

    fn sign(&self, data: &[u8]) -> Vec<u8> {
        use p256::ecdsa::signature::Signer as _;
        let signature: p256::ecdsa::Signature = self.key.sign(data);
        signature.to_der().as_bytes().to_vec()
    }

    fn public_key(&self) -> Result<Vec<u8>, String> {
        use p256::pkcs8::EncodePublicKey;
        Ok(self.key.verifying_key().to_public_key_der().map_err(err)?.as_bytes().to_vec())
    }
}

/// DER: a tag and its contents.
fn der(tag: u8, contents: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    let len = contents.len();
    if len < 0x80 {
        out.push(len as u8);
    } else {
        let bytes: Vec<u8> = len.to_be_bytes().into_iter().skip_while(|&b| b == 0).collect();
        out.push(0x80 | bytes.len() as u8);
        out.extend(bytes);
    }
    out.extend(contents);
    out
}

/// a self-signed X.509 certificate for the key, which is all an APK's
/// signer needs: Android trusts no authority, only the same key again.
fn certificate(key: &p256::ecdsa::SigningKey) -> Result<Vec<u8>, String> {
    use p256::pkcs8::EncodePublicKey;
    let sequence = |parts: &[Vec<u8>]| der(0x30, &parts.concat());
    // ecdsa-with-SHA256
    let algorithm = sequence(&[der(0x06, &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02])]);
    // CN=Pocket Native user
    let name = sequence(&[der(0x31, &sequence(&[der(0x06, &[0x55, 0x04, 0x03]), der(0x0C, b"Pocket Native user")]))]);
    let validity = sequence(&[der(0x18, b"20250101000000Z"), der(0x18, b"20750101000000Z")]);
    let public = key.verifying_key().to_public_key_der().map_err(err)?.as_bytes().to_vec();
    let mut serial = [0u8; 8];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut serial);
    serial[0] &= 0x7F;
    serial[0] |= 0x01;
    let tbs = sequence(&[der(0xA0, &der(0x02, &[2])), der(0x02, &serial), algorithm.clone(), name.clone(), validity, name, public]);
    use p256::ecdsa::signature::Signer as _;
    let signature: p256::ecdsa::Signature = key.sign(&tbs);
    let mut bits = vec![0u8];
    bits.extend(signature.to_der().as_bytes());
    Ok(sequence(&[tbs, algorithm, der(0x03, &bits)]))
}

/// a value with its length before it, as the signing block nests them.
fn prefixed(data: &[u8]) -> Vec<u8> {
    let mut out = (data.len() as u32).to_le_bytes().to_vec();
    out.extend(data);
    out
}

/// APK Signature Scheme v2's ECDSA with SHA-256.
const ECDSA_SHA256: u32 = 0x0201;

/// the v2 digest: SHA-256 of each 1 MiB chunk of each section, then of
/// those.
fn content_digest(sections: &mut [&mut dyn FnMut(&mut dyn FnMut(&[u8]))]) -> Vec<u8> {
    let mut chunks = Vec::new();
    for section in sections.iter_mut() {
        section(&mut |chunk: &[u8]| {
            let mut hash = Sha256::new();
            hash.update([0xA5]);
            hash.update((chunk.len() as u32).to_le_bytes());
            hash.update(chunk);
            chunks.push(hash.finalize());
        });
    }
    let mut top = Sha256::new();
    top.update([0x5A]);
    top.update((chunks.len() as u32).to_le_bytes());
    chunks.iter().for_each(|chunk| top.update(chunk));
    top.finalize().to_vec()
}

const CHUNK: usize = 1 << 20;

/// the APK signing block for these contents.
fn signing_block(signer: &Signer, digest: &[u8]) -> Result<Vec<u8>, String> {
    let digests = prefixed(&prefixed(&[ECDSA_SHA256.to_le_bytes().to_vec(), prefixed(digest)].concat()));
    let certificates = prefixed(&prefixed(&signer.certificate));
    let signed_data = [digests, certificates, prefixed(&[])].concat();
    let signatures = prefixed(&prefixed(&[ECDSA_SHA256.to_le_bytes().to_vec(), prefixed(&signer.sign(&signed_data))].concat()));
    let signer_block = [prefixed(&signed_data), signatures, prefixed(&signer.public_key()?)].concat();
    let value = prefixed(&prefixed(&signer_block));
    let mut pair = ((4 + value.len()) as u64).to_le_bytes().to_vec();
    pair.extend(0x7109_871Au32.to_le_bytes());
    pair.extend(value);
    let size = (pair.len() + 8 + 16) as u64;
    let mut block = size.to_le_bytes().to_vec();
    block.extend(pair);
    block.extend(size.to_le_bytes());
    block.extend(b"APK Sig Block 42");
    Ok(block)
}

// -- putting it together ----------------------------------------------------

/// makes the APK, written beside its place first and put there when whole.
pub fn make(apk: &Apk) -> Result<(), String> {
    let template = std::fs::read(apk.template).map_err(|e| err(format!("{}, {e}", apk.template.display())))?;
    let entries = read_template(&template)?;
    let signer = Signer::load_or_make(apk.signing)?;
    if let Some(parent) = apk.out.parent() {
        std::fs::create_dir_all(parent).map_err(|e| err(format!("{}, {e}", parent.display())))?;
    }
    let part = apk.out.with_extension("apk.part");
    let result = (|| {
        let file = File::options().read(true).write(true).create(true).truncate(true).open(&part).map_err(|e| err(format!("{}, {e}", part.display())))?;
        let mut zip = ZipWriter { out: BufWriter::new(file), at: 0, written: Vec::new() };
        let added: std::collections::HashSet<&str> = apk.files.iter().map(|(name, _)| name.as_str()).collect();
        for entry in entries.iter().filter(|entry| !added.contains(entry.name.as_str())) {
            let original = template.get(entry.data_at as usize..entry.data_at as usize + entry.compressed as usize).ok_or_else(|| err("the template is cut short"))?;
            if entry.name == "AndroidManifest.xml" {
                let xml = inflated(entry, original)?;
                zip.stored(&entry.name, &Source::Bytes(patch_manifest(&xml, &apk.package, &apk.label)?))?;
            } else if let Some(png) = apk.icon.as_deref().filter(|_| entry.method == 0).and_then(|icon| icon_for(&entry.name, original, icon)) {
                zip.stored(&entry.name, &Source::Bytes(png))?;
            } else if entry.name.starts_with("META-INF/") {
                // a signature the template had is no longer the APK's
            } else {
                zip.raw(entry, &template)?;
            }
        }
        for (name, source) in &apk.files {
            zip.stored(name, source)?;
        }
        let (directory, end) = zip.directory()?;
        let entries_end = zip.at;
        let mut file = zip.out.into_inner().map_err(|e| err(e.error()))?;

        // the digest of the entries as written, the directory and its end
        let mut read_entries = |each: &mut dyn FnMut(&[u8])| {
            let mut buffer = vec![0u8; CHUNK];
            let mut done = 0u64;
            let _ = file.seek(SeekFrom::Start(0));
            while done < entries_end {
                let len = (entries_end - done).min(CHUNK as u64) as usize;
                if file.read_exact(&mut buffer[..len]).is_err() {
                    return;
                }
                each(&buffer[..len]);
                done += len as u64;
            }
        };
        let mut read_directory = |each: &mut dyn FnMut(&[u8])| directory.chunks(CHUNK).for_each(each);
        let mut read_end = |each: &mut dyn FnMut(&[u8])| end.chunks(CHUNK).for_each(each);
        let digest = content_digest(&mut [&mut read_entries, &mut read_directory, &mut read_end]);
        let block = signing_block(&signer, &digest)?;

        let mut end = end.clone();
        let directory_at = u32::try_from(entries_end + block.len() as u64).map_err(|_| err(TOO_BIG))?;
        end[16..20].copy_from_slice(&directory_at.to_le_bytes());
        file.seek(SeekFrom::Start(entries_end)).map_err(err)?;
        file.write_all(&[block, directory, end].concat()).map_err(err)?;
        file.sync_all().map_err(err)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
        return result;
    }
    std::fs::rename(&part, apk.out).map_err(|e| err(format!("{}, {e}", apk.out.display())))
}

/// a template entry's bytes, deflated or stored.
fn inflated(entry: &TemplateEntry, data: &[u8]) -> Result<Vec<u8>, String> {
    match entry.method {
        0 => Ok(data.to_vec()),
        8 => {
            let mut out = Vec::with_capacity(entry.size as usize);
            flate2::read::DeflateDecoder::new(data).read_to_end(&mut out).map_err(err)?;
            Ok(out)
        }
        other => Err(err(format!("{} is compressed with method {other}", entry.name))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a binary XML document of only a string pool, the strings given, UTF-8
    /// or UTF-16, and a chunk after it that must come through as it was.
    fn xml(strings: &[&str], utf8: bool) -> Vec<u8> {
        let mut data = Vec::new();
        let mut offsets = Vec::new();
        for text in strings {
            offsets.push(data.len() as u32);
            write_pool_string(&mut data, text, utf8);
        }
        while data.len() % 4 != 0 {
            data.push(0);
        }
        let start = 28 + 4 * strings.len();
        let mut pool = Vec::new();
        pool.extend(1u16.to_le_bytes());
        pool.extend(28u16.to_le_bytes());
        pool.extend(((start + data.len()) as u32).to_le_bytes());
        pool.extend((strings.len() as u32).to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        pool.extend((if utf8 { 0x100u32 } else { 0 }).to_le_bytes());
        pool.extend((start as u32).to_le_bytes());
        pool.extend(0u32.to_le_bytes());
        offsets.iter().for_each(|offset| pool.extend(offset.to_le_bytes()));
        pool.extend(data);
        let after = [0x02, 0x01, 0x10, 0x00, 0x10, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8];
        let mut out = vec![3, 0, 8, 0];
        out.extend(((8 + pool.len() + after.len()) as u32).to_le_bytes());
        out.extend(pool);
        out.extend(after);
        out
    }

    fn strings_of(xml: &[u8]) -> Vec<String> {
        let pool = &xml[8..];
        let (count, utf8) = (u32_at(pool, 8) as usize, u32_at(pool, 16) & 0x100 != 0);
        (0..count).map(|i| read_pool_string(pool, u32_at(pool, 20) as usize + u32_at(pool, 28 + 4 * i) as usize, utf8).unwrap()).collect()
    }

    #[test]
    fn the_manifest_takes_the_games_package_and_name() {
        for utf8 in [false, true] {
            let template = xml(&["package", TEMPLATE_PACKAGE, "pn.single.placeholder.game", TEMPLATE_LABEL, "io.github.pocketnative.Game"], utf8);
            let patched = patch_manifest(&template, "io.github.pocketnative.g0004000000123400", "프리티 리듬 레인보우 라이브").unwrap();
            assert_eq!(
                strings_of(&patched),
                ["package", "io.github.pocketnative.g0004000000123400", "io.github.pocketnative.g0004000000123400.game", "프리티 리듬 레인보우 라이브", "io.github.pocketnative.Game"]
            );
            assert_eq!(u32_at(&patched, 4) as usize, patched.len());
            assert_eq!(&patched[patched.len() - 16..], &template[template.len() - 16..]);
        }
    }

    #[test]
    fn a_png_has_its_size_and_a_valid_stream() {
        let icon: Vec<u8> = (0..48 * 48).flat_map(|i| [(i % 48 * 5) as u8, (i / 48 * 5) as u8, 128, 255]).collect();
        let image = icon_image(&icon, 108, 0.6);
        assert_eq!(image[3], 0, "clear around the foreground");
        assert_eq!(image[(54 * 108 + 54) * 4 + 3], 255, "the icon in the middle");
        let png = encode_png(&image, 108, 108);
        assert_eq!(png_size(&png), Some((108, 108)));
        let decoded = {
            let at = 8 + 8 + 13 + 4 + 8;
            let len = u32::from_be_bytes(png[at - 8..at - 4].try_into().unwrap()) as usize;
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(&png[at..at + len]).read_to_end(&mut out).unwrap();
            out
        };
        assert_eq!(decoded.len(), 108 * (108 * 4 + 1));
    }

    /// a whole APK from a small template, signed with a key made for it;
    /// with PN_APK_TEST_OUT set, left there for a verifier to check, and
    /// with PN_APK_TEST_TEMPLATE the real template used instead (CI).
    #[test]
    fn a_game_apk_is_made_and_signed() {
        let root = std::env::temp_dir().join(format!("pn-apk-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let real = std::env::var_os("PN_APK_TEST_TEMPLATE").map(PathBuf::from);
        let template = real.clone().unwrap_or_else(|| root.join("template.apk"));
        if real.is_none() {
            let mut zip = ZipWriter { out: File::create(&template).unwrap(), at: 0, written: Vec::new() };
            zip.stored("AndroidManifest.xml", &Source::Bytes(xml(&["package", TEMPLATE_PACKAGE, TEMPLATE_LABEL], false))).unwrap();
            zip.stored("classes.dex", &Source::Bytes(b"dex\n035\0".to_vec())).unwrap();
            zip.stored("res/mipmap-hdpi-v4/ic_launcher.png", &Source::Bytes(encode_png(&[0; 72 * 72 * 4], 72, 72))).unwrap();
            zip.stored("lib/arm64-v8a/libpocketnative.so", &Source::Bytes(vec![0x7F; 100])).unwrap();
            let (directory, end) = zip.directory().unwrap();
            zip.out.write_all(&[directory, end].concat()).unwrap();
        }
        let game = root.join("게임.3ds");
        std::fs::write(&game, vec![0x42; 3 << 20]).unwrap();
        let out = std::env::var_os("PN_APK_TEST_OUT").map(PathBuf::from).unwrap_or_else(|| root.join("out.apk"));
        let icon: Vec<u8> = (0..48 * 48).flat_map(|i| [(i % 48 * 5) as u8, (i / 48 * 5) as u8, 128, 255]).collect();
        make(&Apk {
            template: &template,
            out: &out,
            package: package_for(0x0004_0000_0012_3400),
            label: "프리티 리듬".into(),
            icon: Some(icon),
            files: vec![("lib/arm64-v8a/libgame.so".into(), Source::Bytes(vec![1; 5000])), ("assets/game/game.3ds".into(), Source::File(game))],
            signing: &root.join("signing"),
        })
        .unwrap();
        let data = std::fs::read(&out).unwrap();
        let entries = read_template(&data).unwrap();
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        if real.is_some() {
            for entry in &entries {
                let align = if entry.name.ends_with(".so") { 16384 } else if entry.name.starts_with("assets/game/") { 4096 } else { 4 };
                assert!(entry.method != 0 || entry.data_at % align == 0, "{} not aligned", entry.name);
            }
            assert!(names.contains(&"lib/arm64-v8a/libgame.so") && names.contains(&"assets/game/game.3ds"));
            std::fs::remove_dir_all(&root).unwrap();
            return;
        }
        assert_eq!(names, ["AndroidManifest.xml", "classes.dex", "res/mipmap-hdpi-v4/ic_launcher.png", "lib/arm64-v8a/libpocketnative.so", "lib/arm64-v8a/libgame.so", "assets/game/game.3ds"]);
        let game = &entries[5];
        assert_eq!(game.data_at % 4096, 0);
        assert_eq!(entries[4].data_at % 16384, 0);
        assert_eq!(&data[game.data_at as usize..game.data_at as usize + 3], &[0x42; 3]);
        assert_eq!(png_size(&data[entries[2].data_at as usize..]), Some((72, 72)));
        assert!(data.windows(16).any(|window| window == b"APK Sig Block 42"));
        // the key is kept, the next APK signed with the same
        let key = std::fs::read(root.join("signing").join("key.pk8")).unwrap();
        assert!(Signer::load_or_make(&root.join("signing")).is_ok());
        assert_eq!(std::fs::read(root.join("signing").join("key.pk8")).unwrap(), key);
        std::fs::remove_dir_all(&root).unwrap();
    }
}

