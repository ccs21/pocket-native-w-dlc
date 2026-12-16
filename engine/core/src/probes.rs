//! probes: places in a game's code where a value it works out is logged, a
//! rhythm game's timing of each press against its note say. a probe takes
//! the place of a nop at its address, the build's and the loader's alike, as
//! an svc of its own that logs what it reads and changes nothing.

use crate::System;

/// the svc a probe is, past the console's own.
pub const SVC: u32 = 0xF0;
/// the ARM instruction for it.
pub const INSTRUCTION: u32 = 0xEF00_0000 | SVC;

/// whether an ARM word does nothing, as the nops a probe may take the place
/// of: nop, and mov r0, r0.
pub fn is_nop(word: u32) -> bool {
    matches!(word, 0xE320_F000 | 0xE1A0_0000)
}

/// what a probe reads: a register, or memory past one.
#[derive(Debug, Clone, PartialEq)]
pub struct Read {
    pub kind: Kind,
    pub register: usize,
    /// past the register's value, for memory; none for the register itself.
    pub offset: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    U8,
    U16,
    U32,
    I32,
    F32,
    /// a float in seconds, shown in milliseconds.
    Ms,
}

/// one probe: where it is, what it is called, and what it reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Probe {
    pub at: u32,
    pub name: String,
    pub reads: Vec<Read>,
}

impl Read {
    /// a read as a profile writes it: a kind, then a register, and an
    /// offset past it for memory, as in "ms r4+0x1C" or "u32 r0".
    pub fn parse(text: &str) -> Result<Read, String> {
        let (kind, place) = text.trim().split_once(char::is_whitespace).ok_or_else(|| format!("\"{text}\" is no kind and place"))?;
        let kind = match kind {
            "u8" => Kind::U8,
            "u16" => Kind::U16,
            "u32" => Kind::U32,
            "i32" => Kind::I32,
            "f32" => Kind::F32,
            "ms" => Kind::Ms,
            other => return Err(format!("\"{other}\" is no kind: u8, u16, u32, i32, f32 or ms")),
        };
        let place = place.trim();
        let (register, offset) = match place.split_once('+') {
            Some((register, offset)) => (register.trim(), Some(offset.trim())),
            None => (place, None),
        };
        let register = match register {
            "sp" => 13,
            "lr" => 14,
            _ => register.strip_prefix('r').and_then(|n| n.parse().ok()).filter(|&n: &usize| n < 13).ok_or_else(|| format!("\"{register}\" is no register"))?,
        };
        let offset = offset
            .map(|offset| {
                let parsed = match offset.strip_prefix("0x").or_else(|| offset.strip_prefix("0X")) {
                    Some(hex) => u32::from_str_radix(hex, 16),
                    None => offset.parse(),
                };
                parsed.map_err(|_| format!("\"{offset}\" is no offset"))
            })
            .transpose()?;
        Ok(Read { kind, register, offset })
    }
}

/// puts each probe in place of the nop at its address in the loaded code,
/// one at a place that is no nop left out.
pub fn place(system: &mut System) {
    for probe in system.config.probes.clone() {
        let mut word = [0u8; 4];
        let read = system.memory.read_bytes_quiet(probe.at, &mut word);
        let word = u32::from_le_bytes(word);
        if !read || !is_nop(word) {
            log::warn!("probe {} left out: 0x{:08X} holds 0x{word:08X}, no nop", probe.name, probe.at);
            continue;
        }
        system.memory.write32_privileged(probe.at, INSTRUCTION);
        log::info!("probe {} at 0x{:08X}", probe.name, probe.at);
    }
}

/// the console's clock in milliseconds, as probes and the pad's presses are
/// logged at: a press and the note it went to set side by side.
pub fn clock_ms(system: &System) -> f64 {
    system.cpu.cycles as f64 * 1000.0 / crate::kernel::thread::CPU_CLOCK_HZ as f64
}

/// logs what the probe the code just reached reads.
pub fn hit(system: &mut System) {
    // the code stopped after the svc, or the interpreter is a word on
    let pc = system.cpu.regs[15];
    let Some(probe) = system.config.probes.iter().find(|probe| probe.at == pc.wrapping_sub(4) || probe.at == pc.wrapping_sub(8)).cloned() else {
        log::warn!("a probe's svc at 0x{:08X} that no probe is at", pc.wrapping_sub(4));
        return;
    };
    let values: Vec<String> = probe.reads.iter().map(|read| value(system, read)).collect();
    log::info!("probe {} @{:.1}: {}", probe.name, clock_ms(system), values.join(", "));
}

fn value(system: &mut System, read: &Read) -> String {
    let base = system.cpu.regs[read.register];
    let Some(offset) = read.offset else {
        return match read.kind {
            Kind::F32 => format!("{}", f32::from_bits(base)),
            Kind::Ms => format!("{:.1} ms", f32::from_bits(base) * 1000.0),
            Kind::I32 => format!("{}", base as i32),
            _ => format!("{base}"),
        };
    };
    let mut bytes = [0u8; 4];
    let size = match read.kind {
        Kind::U8 => 1,
        Kind::U16 => 2,
        _ => 4,
    };
    if !system.memory.read_bytes_quiet(base.wrapping_add(offset), &mut bytes[..size]) {
        return "unmapped".into();
    }
    let word = u32::from_le_bytes(bytes);
    match read.kind {
        Kind::U8 | Kind::U16 | Kind::U32 => format!("{word}"),
        Kind::I32 => format!("{}", word as i32),
        Kind::F32 => format!("{}", f32::from_bits(word)),
        Kind::Ms => format!("{:.1} ms", f32::from_bits(word) * 1000.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_parse_as_profiles_write_them() {
        assert_eq!(Read::parse("ms r4+0x1C").unwrap(), Read { kind: Kind::Ms, register: 4, offset: Some(0x1C) });
        assert_eq!(Read::parse("u8 r4 + 61").unwrap(), Read { kind: Kind::U8, register: 4, offset: Some(61) });
        assert_eq!(Read::parse("u32 r0").unwrap(), Read { kind: Kind::U32, register: 0, offset: None });
        assert!(Read::parse("f64 r0").is_err());
        assert!(Read::parse("u8 r15").is_err());
        assert!(Read::parse("u8").is_err());
    }
}
