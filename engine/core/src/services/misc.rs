//! small services that need only a handful of commands to keep a title moving.

use crate::kernel::ipc::{CommandBuffer, Header};
use crate::services::dlc;
use crate::System;

/// what am answers for a title that is not installed.
const TITLE_NOT_FOUND: u32 = 0xD8A0_83FA;

pub fn handle(
    system: &mut System,
    buffer: &CommandBuffer,
    header: Header,
    service: &str,
) -> bool {
    let command = header.command_id();
    match service {
        // -- Power and shell state ------------------------------------------
        "ptm:u" | "ptm:s" | "ptm:sysm" | "ptm:play" => match command {
            // GetAdapterState, 1 = plugged in / GetShellState, 1 = open.
            0x0005 | 0x0006 => {
                buffer.reply(&mut system.memory, command, &[1]);
                true
            }
            // GetBatteryLevel, 5 = full.
            0x0007 => {
                buffer.reply(&mut system.memory, command, &[5]);
                true
            }
            // GetBatteryChargeState, not charging.
            0x0008 => {
                buffer.reply(&mut system.memory, command, &[0]);
                true
            }
            // GetPedometerState / GetTotalStepCount
            0x0009 | 0x000C => {
                buffer.reply(&mut system.memory, command, &[0]);
                true
            }
            // GetStepHistory(hours, start time, buffer), no steps in any of
            // those hours
            0x000B => {
                let hours = buffer.get(&mut system.memory, 1).min(0x8000);
                let pointer = buffer.get(&mut system.memory, 5);
                system.memory.write_bytes(pointer, &vec![0; hours as usize * 2]);
                buffer.reply(&mut system.memory, command, &[]);
                true
            }
            _ => false,
        },

        // -- Network daemons ------------------------------------------------
        "ndm:u" => match command {
            // EnterExclusiveState / LeaveExclusiveState / SuspendDaemons /
            // ResumeDaemons / OverrideDefaultDaemons, all no-ops offline.
            0x0001 | 0x0002 | 0x0006 | 0x0007 | 0x0008 | 0x0009 | 0x000A | 0x000E | 0x0014 => {
                buffer.reply(&mut system.memory, command, &[]);
                true
            }
            _ => false,
        },

        // -- Installed titles -----------------------------------------------
        // the add-on content (DLC) unpacked beside the game, see
        // services::dlc; with none a title asking about one hears it is not
        // there instead of reading an empty description
        "am:app" => am_app(system, buffer, command),

        // -- Wifi connection ------------------------------------------------
        "ac:u" | "ac:i" => match command {
            // GetWifiStatus, 0 = not connected, which is the truth.
            0x000D => {
                buffer.reply(&mut system.memory, command, &[0]);
                true
            }
            // GetLastErrorCode / GetStatus
            0x000A | 0x000E => {
                buffer.reply(&mut system.memory, command, &[0]);
                true
            }
            // CloseAsync and friends still have to signal their event.
            0x0005 | 0x0008 => {
                buffer.reply(&mut system.memory, command, &[]);
                true
            }
            // RegisterDisconnectEvent and SetClientVersion
            0x0030 | 0x0040 => {
                buffer.reply(&mut system.memory, command, &[]);
                true
            }
            // IsConnected, no
            0x003E => {
                buffer.reply(&mut system.memory, command, &[0]);
                true
            }
            _ => false,
        },

        // -- Accounts, background downloads and http ------------------------
        // setting a session up works offline, only its requests need the
        // network
        "act:u" | "act:a" | "boss:U" | "boss:P" | "http:C" => match command {
            0x0001 => {
                buffer.reply(&mut system.memory, command, &[]);
                true
            }
            // GetUuid(slot, unique id), the account's UUID, which works
            // offline: Minecraft panics without one
            0x000E if service.starts_with("act") => {
                buffer.reply(&mut system.memory, command, &ACCOUNT_UUID);
                true
            }
            _ => false,
        },

        _ => false,
    }
}

/// the one account's UUID, the same on every run.
const ACCOUNT_UUID: [u32; 4] = [0x5A61_6B75, 0x726F_4000, 0x8000_0000, 0x0000_0001];

/// a reply with values, then the mapped buffers of the request at the
/// command buffer's indexes given, handed back as the console does.
fn reply_with_buffers(system: &mut System, buffer: &CommandBuffer, command: u16, values: &[u32], buffers: &[u32]) {
    let descriptors: Vec<[u32; 2]> = buffers.iter().map(|&at| [buffer.get(&mut system.memory, at), buffer.get(&mut system.memory, at + 1)]).collect();
    buffer.set(&mut system.memory, 0, Header::new(command, values.len() as u32 + 1, descriptors.len() as u32 * 2).0);
    buffer.set(&mut system.memory, 1, 0);
    let mut at = 2;
    for &value in values {
        buffer.set(&mut system.memory, at, value);
        at += 1;
    }
    for [descriptor, pointer] in descriptors {
        buffer.set(&mut system.memory, at, descriptor);
        buffer.set(&mut system.memory, at + 1, pointer);
        at += 2;
    }
}

/// a DLC content's ContentInfo, 0x18 bytes: index, type, id, size and its
/// state, owned and downloaded when its data is there.
fn content_info(title: &dlc::DlcTitle, content: &dlc::Content) -> [u8; 0x18] {
    let mut info = [0u8; 0x18];
    info[0..2].copy_from_slice(&content.index.to_le_bytes());
    info[2..4].copy_from_slice(&content.kind.to_le_bytes());
    info[4..8].copy_from_slice(&content.id.to_le_bytes());
    info[8..16].copy_from_slice(&content.size.to_le_bytes());
    info[16] = if title.has(content.index) { 0x03 } else { 0 };
    info
}

/// am:app's commands, answered from the DLC beside the game.
fn am_app(system: &mut System, buffer: &CommandBuffer, command: u16) -> bool {
    use zakuro_cpu::Bus;
    let word = |system: &mut System, index: u32| buffer.get(&mut system.memory, index);
    let u64_at = |system: &mut System, index: u32| word(system, index) as u64 | (word(system, index + 1) as u64) << 32;
    let dir = system.config.dlc_dir.clone();
    match command {
        // GetDLCContentInfoCount(media, title id) -> count
        0x1001 => {
            let title_id = u64_at(system, 2);
            match dlc::find(dir.as_deref(), title_id) {
                Some(title) => {
                    log::info!("am: DLC {title_id:016X} has {} contents", title.contents.len());
                    buffer.reply(&mut system.memory, command, &[title.contents.len() as u32]);
                }
                None => {
                    log::debug!("am: no DLC {title_id:016X}");
                    buffer.reply_error(&mut system.memory, command, TITLE_NOT_FOUND);
                }
            }
            true
        }
        // FindDLCContentInfos(media, title id, count, <indexes>, <infos>)
        0x1002 => {
            let title_id = u64_at(system, 2);
            let count = word(system, 4);
            let (indexes, out) = (word(system, 6), word(system, 8));
            let Some(title) = dlc::find(dir.as_deref(), title_id) else {
                buffer.reply_error(&mut system.memory, command, TITLE_NOT_FOUND);
                return true;
            };
            for i in 0..count.min(0x1000) {
                let index = system.memory.read16(indexes + i * 2);
                // an index the title lacks reads as a content not there
                let missing = dlc::Content { id: 0, index, kind: 0, size: 0 };
                let content = title.contents.iter().find(|content| content.index == index).unwrap_or(&missing);
                let mut info = content_info(&title, content);
                if content == &missing {
                    info[16] = 0;
                }
                system.memory.write_bytes(out + i * 0x18, &info);
            }
            reply_with_buffers(system, buffer, command, &[], &[5, 7]);
            true
        }
        // ListDLCContentInfos(count, media, title id, start, <infos>) -> read
        0x1003 => {
            let count = word(system, 1);
            let title_id = u64_at(system, 3);
            let start = word(system, 5) as usize;
            let out = word(system, 7);
            let Some(title) = dlc::find(dir.as_deref(), title_id) else {
                buffer.reply_error(&mut system.memory, command, TITLE_NOT_FOUND);
                return true;
            };
            let listed: Vec<[u8; 0x18]> = title.contents.iter().skip(start).take(count as usize).map(|content| content_info(&title, content)).collect();
            for (i, info) in listed.iter().enumerate() {
                system.memory.write_bytes(out + i as u32 * 0x18, info);
            }
            reply_with_buffers(system, buffer, command, &[listed.len() as u32], &[6]);
            true
        }
        // GetDLCTitleInfos(media, count, <title ids>, <infos>)
        0x1005 => {
            let count = word(system, 2);
            let (ids, out) = (word(system, 4), word(system, 6));
            for i in 0..count.min(0x1000) {
                let title_id = system.memory.read32(ids + i * 8) as u64 | (system.memory.read32(ids + i * 8 + 4) as u64) << 32;
                let Some(title) = dlc::find(dir.as_deref(), title_id) else {
                    buffer.reply_error(&mut system.memory, command, TITLE_NOT_FOUND);
                    return true;
                };
                let mut info = [0u8; 0x18];
                info[0..8].copy_from_slice(&title_id.to_le_bytes());
                info[8..16].copy_from_slice(&title.size().to_le_bytes());
                info[16..18].copy_from_slice(&title.version.to_le_bytes());
                system.memory.write_bytes(out + i * 0x18, &info);
            }
            reply_with_buffers(system, buffer, command, &[], &[3, 5]);
            true
        }
        // GetNumDataTitleTickets(title id) -> count, one ticket for a DLC
        // title that is there
        0x1006 => {
            let title_id = u64_at(system, 1);
            let count = dlc::find(dir.as_deref(), title_id).is_some() as u32;
            buffer.reply(&mut system.memory, command, &[count]);
            true
        }
        // ListDataTitleTicketInfos(count, title id, start, <infos>) -> read
        0x1007 => {
            let count = word(system, 1);
            let title_id = u64_at(system, 2);
            let start = word(system, 4);
            let out = word(system, 6);
            let title = dlc::find(dir.as_deref(), title_id);
            let read = match &title {
                Some(title) if count > 0 && start == 0 => {
                    let mut info = [0u8; 0x18];
                    info[0..8].copy_from_slice(&title_id.to_le_bytes());
                    info[16..18].copy_from_slice(&title.version.to_le_bytes());
                    info[20..24].copy_from_slice(&0x350u32.to_le_bytes());
                    system.memory.write_bytes(out, &info);
                    1
                }
                _ => 0,
            };
            reply_with_buffers(system, buffer, command, &[read], &[5]);
            true
        }
        // IsDataTitleInUse(media, title id), no
        0x1009 => {
            buffer.reply(&mut system.memory, command, &[0]);
            true
        }
        // GetPatchTitleInfos, no update is installed
        0x100D => {
            buffer.reply_error(&mut system.memory, command, TITLE_NOT_FOUND);
            true
        }
        _ => false,
    }
}
