//! the title's sound through ALSA, or AAudio on Android, stretched in time
//! to keep it a twentieth to a tenth of a second behind the picture whatever
//! the frame rate, counting all of it not yet heard, and leaving some out to
//! catch up at once when it falls far behind.

use std::sync::mpsc;

use zakuro_core::AUDIO_SAMPLE_RATE;

/// where the sound goes: how many frames it holds that have not played yet,
/// and taking more, all of them before it returns.
trait Device {
    /// frames queued, at the title's rate.
    fn queued(&mut self) -> i64;
    fn write(&mut self, frames: &[[i16; 2]]);
    /// how much to keep queued, in seconds, which is about how far the
    /// sound lags the picture.
    fn target(&self) -> f64 {
        0.1
    }
    /// times the device ran dry so far, where it counts them.
    fn underruns(&self) -> i32 {
        0
    }
    /// past how far behind, in seconds, the oldest sound is left out, and
    /// down to how far.
    fn catch_up(&self) -> (f64, f64) {
        (self.target() * 4.0, self.target())
    }
    /// stops while no sound comes, the game paused, or starts again.
    fn idle(&mut self, _idle: bool) {}
    /// how long the newest frame written takes to be heard, in seconds,
    /// where the device can say.
    fn latency(&mut self) -> Option<f64> {
        None
    }
    /// found unable to play here, for play to open the device another way.
    /// whether the sound is kept close to the target, the low-latency path:
    /// left to wander anywhere within half the target either way, it came
    /// sooner and later against the picture through a song, every few
    /// seconds, which a rhythm game's player hears.
    fn steady(&self) -> bool {
        false
    }
    fn failing(&self) -> bool {
        false
    }
}

/// the low-latency sound path wanted, from the menu: the device opens again
/// the other way when it changes.
pub static LOW_LATENCY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// milliseconds the sound is held ahead of the device more or less than its
/// usual, from the menu: less is heard sooner, nearer the picture, and runs
/// dry sooner when the game stalls.
pub static SYNC_MS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// a device's target with the menu's sound sync, never under 20 ms.
fn synced(target: f64) -> f64 {
    (target + SYNC_MS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1000.0).max(0.02)
}

pub fn play(samples: mpsc::Receiver<Vec<[i16; 2]>>) {
    std::thread::spawn(move || {
        // the device opens once the game's sound comes, after its shaders
        // are prepared: one left open and silent through minutes of that
        // came up mute on some systems
        let Ok(start) = samples.recv() else { return };
        let mut low = LOW_LATENCY.load(std::sync::atomic::Ordering::Relaxed);
        let Some(mut device) = open(low) else {
            for _ in samples {}
            return;
        };
        let mut start = Some(start);
        let mut pacer = Pacer::new(synced(device.target()), device.catch_up());
        let mut sync = SYNC_MS.load(std::sync::atomic::Ordering::Relaxed);
        let mut since_log = std::time::Instant::now();
        // a gap in the game's sound or a write held up, past 50 ms, logged a
        // few a minute: which side a stall the player hears began on
        let (mut last_came, mut gaps_logged, mut gaps_since) = (std::time::Instant::now(), 0u32, std::time::Instant::now());
        loop {
            // half a second with nothing, the game paused or the app away,
            // and the device stops until sound comes again
            let first = match start.take().map(Ok).unwrap_or_else(|| samples.recv_timeout(std::time::Duration::from_millis(500))) {
                Ok(first) => first,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    device.idle(true);
                    match samples.recv() {
                        Ok(first) => {
                            device.idle(false);
                            first
                        }
                        Err(_) => break,
                    }
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            };
            // everything waiting, taken at once, so that how far the sound is
            // behind counts it: left in the channel it would pile up unseen
            let mut input = first;
            for more in samples.try_iter() {
                input.extend_from_slice(&more);
            }
            let gap = last_came.elapsed();
            let writing = std::time::Instant::now();
            let behind = pacer.take(device.as_mut(), &input);
            let written = writing.elapsed();
            last_came = std::time::Instant::now();
            let limit = std::time::Duration::from_millis(50);
            if (gap > limit && gap < std::time::Duration::from_millis(450)) || written > limit {
                if gaps_since.elapsed() >= std::time::Duration::from_secs(60) {
                    (gaps_logged, gaps_since) = (0, std::time::Instant::now());
                }
                gaps_logged += 1;
                if gaps_logged <= 30 {
                    log::info!("a sound stall: {:.0} ms with no sound from the game, {:.0} ms writing to the device, {} underruns so far", gap.as_secs_f64() * 1000.0, written.as_secs_f64() * 1000.0, device.underruns());
                }
            }
            let wanted = SYNC_MS.load(std::sync::atomic::Ordering::Relaxed);
            if wanted != sync {
                sync = wanted;
                pacer.retarget(synced(device.target()));
                log::info!("sound sync {sync:+} ms, the sound held {:.0} ms ahead", synced(device.target()) * 1000.0);
            }
            if LOW_LATENCY.load(std::sync::atomic::Ordering::Relaxed) != low {
                low = !low;
                // the old stream closed before the new one opens
                drop(device);
                match open(low) {
                    Some(again) => device = again,
                    None => {
                        for _ in samples {}
                        return;
                    }
                }
                pacer = Pacer::new(synced(device.target()), device.catch_up());
                log::info!("sound reopened, low latency {low}");
            }
            if device.failing() {
                if let Some(again) = open_again() {
                    device = again;
                    pacer = Pacer::new(synced(device.target()), device.catch_up());
                }
            }
            if since_log.elapsed() >= std::time::Duration::from_secs(10) {
                let heard = device.latency().map_or(String::new(), |latency| format!(", heard {:.0} ms after it is written", latency * 1000.0));
                log::info!(
                    "sound {:.0} ms behind{heard}, stretched {:.2} times (aiming at {:.2}), {} ms left out to catch up, {} underruns so far",
                    behind / AUDIO_SAMPLE_RATE * 1000.0,
                    pacer.applied,
                    pacer.ratio,
                    (std::mem::take(&mut pacer.dropped) as f64 / AUDIO_SAMPLE_RATE * 1000.0) as u64,
                    device.underruns()
                );
                since_log = std::time::Instant::now();
            }
        }
    });
}

/// keeps the sound target seconds behind: stretches it longer while less is
/// queued and shorter while more is, and far behind leaves the oldest out.
struct Pacer {
    stretch: Stretch,
    target: f64,
    /// past how many frames behind the oldest is left out, and down to how
    /// many.
    over: f64,
    to: f64,
    ratio: f64,
    /// the ratio last applied, 1 when the sound went out as it came.
    applied: f64,
    chunk: Vec<[i16; 2]>,
    /// frames left out since the last look.
    dropped: usize,
    /// how far behind, evened out over a few tenths of a second: a frame's
    /// sound comes at once, and the device takes it in bursts.
    smoothed: f64,
}

impl Pacer {
    fn new(target_seconds: f64, (over, to): (f64, f64)) -> Pacer {
        let frames = |seconds: f64| AUDIO_SAMPLE_RATE * seconds;
        Pacer { stretch: Stretch::default(), target: frames(target_seconds), over: frames(over), to: frames(to), ratio: 1.0, applied: 1.0, chunk: Vec::new(), dropped: 0, smoothed: frames(target_seconds) }
    }

    /// holds the sound this far ahead from here on, eased toward.
    fn retarget(&mut self, target_seconds: f64) {
        self.target = AUDIO_SAMPLE_RATE * target_seconds;
    }

    /// takes the title's newest sound to the device, and says how many of
    /// the title's frames were not yet heard before it went.
    fn take(&mut self, device: &mut dyn Device, input: &[[i16; 2]]) -> f64 {
        self.stretch.feed(input);
        // the sound not yet heard: in the device, and here, not stretched yet
        let behind = device.queued() as f64 + self.stretch.pending() as f64;
        // far behind, after a stall or with a device that holds less than it
        // should, the oldest is left out to catch up at once rather than be
        // stretched away over minutes
        if behind > self.over {
            self.dropped += self.stretch.skip((behind - self.to) as usize);
        }
        self.smoothed += (behind - self.smoothed) * 0.05;
        let ratio = if device.steady() {
            // kept within a few hundredths of a second of the target, gently:
            // a stretch of a few percent is not heard, and a splice now and
            // then is not the steady one every 23 ms
            let wanted = (1.0 + (self.target - self.smoothed) / self.target / 4.0).clamp(0.97, 1.03);
            self.ratio += (wanted - self.ratio) * 0.1;
            if (self.smoothed - self.target).abs() < (SEGMENT + SEEK) as f64 / 2.0 { 1.0 } else { self.ratio }
        } else {
            let wanted = (1.0 + (self.target - behind) / self.target).clamp(0.75, 2.5);
            self.ratio += (wanted - self.ratio) * 0.1;
            // within half the target either way, past what the stretcher
            // holds back, the sound goes out as it came: every stretched
            // segment is a splice, and a steady one every 23 ms made a game's
            // square waves choppy
            if (behind - self.target).abs() < self.target / 2.0 + (SEGMENT + SEEK) as f64 { 1.0 } else { self.ratio }
        };
        self.applied = ratio;
        self.chunk.clear();
        self.stretch.stretch(ratio, &mut self.chunk);
        device.write(&self.chunk);
        behind
    }
}

#[cfg(not(target_os = "android"))]
fn open(_low: bool) -> Option<Box<dyn Device>> {
    Alsa::open().map(|alsa| Box::new(alsa) as Box<dyn Device>)
}

#[cfg(target_os = "android")]
fn open(low: bool) -> Option<Box<dyn Device>> {
    AAudio::open(low).map(|aaudio| Box::new(aaudio) as Box<dyn Device>)
}

/// the device opened the usual way, after the first way failed.
#[cfg(target_os = "android")]
fn open_again() -> Option<Box<dyn Device>> {
    AAudio::open(false).map(|aaudio| Box::new(aaudio) as Box<dyn Device>)
}

#[cfg(not(target_os = "android"))]
fn open_again() -> Option<Box<dyn Device>> {
    None
}

/// the sound through ALSA's default device, from libasound when the system
/// has it.
#[cfg(not(target_os = "android"))]
struct Alsa {
    _library: libloading::Library,
    pcm: *mut u8,
    write: unsafe extern "C" fn(*mut u8, *const u8, u64) -> i64,
    recover: unsafe extern "C" fn(*mut u8, i32, i32) -> i32,
    delay: unsafe extern "C" fn(*mut u8, *mut i64) -> i32,
    /// whether the device was found broken past recovering, said once.
    broken: bool,
}

#[cfg(not(target_os = "android"))]
impl Alsa {
    fn open() -> Option<Alsa> {
        // SAFETY: plain ALSA calls on the device this opens, with buffers
        // that live as long as each call, and functions kept no longer than
        // the library they came from
        unsafe {
            let Ok(alsa) = libloading::Library::new("libasound.so.2") else {
                log::warn!("no libasound, playing without sound");
                return None;
            };
            let open: libloading::Symbol<unsafe extern "C" fn(*mut *mut u8, *const u8, i32, i32) -> i32> = alsa.get(b"snd_pcm_open\0").ok()?;
            let set: libloading::Symbol<unsafe extern "C" fn(*mut u8, i32, i32, u32, u32, i32, u32) -> i32> = alsa.get(b"snd_pcm_set_params\0").ok()?;
            let write = *alsa.get::<unsafe extern "C" fn(*mut u8, *const u8, u64) -> i64>(b"snd_pcm_writei\0").ok()?;
            let recover = *alsa.get::<unsafe extern "C" fn(*mut u8, i32, i32) -> i32>(b"snd_pcm_recover\0").ok()?;
            let delay = *alsa.get::<unsafe extern "C" fn(*mut u8, *mut i64) -> i32>(b"snd_pcm_delay\0").ok()?;
            let mut pcm = std::ptr::null_mut();
            if open(&mut pcm, c"default".as_ptr().cast(), 0, 0) < 0 || set(pcm, 2, 3, 2, AUDIO_SAMPLE_RATE.round() as u32, 1, 150_000) < 0 {
                log::warn!("could not open the sound device, playing without sound");
                return None;
            }
            if let Ok(get) = alsa.get::<unsafe extern "C" fn(*mut u8, *mut u64, *mut u64) -> i32>(b"snd_pcm_get_params\0") {
                let (mut buffer, mut period) = (0, 0);
                get(pcm, &mut buffer, &mut period);
                log::info!("sound at {} Hz, the device buffering {buffer} samples in periods of {period}", AUDIO_SAMPLE_RATE.round());
            }
            Some(Alsa { _library: alsa, pcm, write, recover, delay, broken: false })
        }
    }
}

#[cfg(not(target_os = "android"))]
impl Device for Alsa {
    /// a bit more than a tenth of a second, which the RG52 Mini's device
    /// needs to play without gaps, as upstream found.
    fn target(&self) -> f64 {
        0.15
    }

    /// past a second behind, and down to a second, as the RG52 Mini's lag
    /// was fixed with
    fn catch_up(&self) -> (f64, f64) {
        (1.0, 1.0)
    }

    fn queued(&mut self) -> i64 {
        let mut queued = 0i64;
        // SAFETY: the device open made, and a number for ALSA to fill
        if unsafe { (self.delay)(self.pcm, &mut queued) } < 0 {
            queued = 0;
        }
        queued
    }

    fn write(&mut self, frames: &[[i16; 2]]) {
        let mut done = 0;
        while done < frames.len() {
            // SAFETY: the frames left, interleaved stereo as the device was set up
            let written = unsafe { (self.write)(self.pcm, frames[done..].as_ptr().cast(), (frames.len() - done) as u64) };
            if written < 0 {
                // SAFETY: as above
                let recovered = unsafe { (self.recover)(self.pcm, written as i32, 1) };
                if recovered < 0 {
                    if !self.broken {
                        log::warn!("the sound device failed ({written}) and did not recover ({recovered}), sound stops");
                        self.broken = true;
                    }
                    break;
                }
            } else {
                done += written as usize;
            }
        }
    }
}

/// how much sound AAudio keeps queued, in seconds: a phone's scheduler
/// holds a thread up longer than a handheld's, and less ran the device dry.
/// on the low-latency path, whose device takes the sound a few milliseconds
/// at a time, less is queued, the sound that much nearer the picture: held
/// at 50 ms, a phone's stalls ran it dry hundreds of times a song, and 80 ms
/// is where it had settled by itself without. the menu's sound sync moves it.
#[cfg(target_os = "android")]
const AAUDIO_TARGET: f64 = 0.1;
#[cfg(target_os = "android")]
const AAUDIO_LOW_TARGET: f64 = 0.08;

/// the sound through AAudio at the device's own rate, which the title's is
/// resampled to here: a stream at the title's rate would have the system
/// resample it, and lose the low-latency path for it.
#[cfg(target_os = "android")]
struct AAudio {
    stream: ndk::audio::AudioStream,
    /// whether the stream is on the low-latency path.
    low: bool,
    target: f64,
    /// the device's frames to one of the title's.
    step: f64,
    /// where the resampler is between the last frame and the next.
    at: f64,
    last: [f32; 2],
    out: Vec<[i16; 2]>,
    /// when the times the device ran dry were last counted, and how many.
    checked: (std::time::Instant, i32),
    /// the low-latency path found running dry for good.
    failing: bool,
    /// when the stream opened, and how many checks in a row found it dry.
    opened: std::time::Instant,
    bad: u32,
}

#[cfg(target_os = "android")]
impl AAudio {
    fn open(low: bool) -> Option<AAudio> {
        use ndk::audio::{AudioDirection, AudioFormat, AudioPerformanceMode, AudioSharingMode, AudioStreamBuilder};
        let target = if low { AAUDIO_LOW_TARGET } else { AAUDIO_TARGET };
        let opened = AudioStreamBuilder::new().and_then(|builder| {
            builder
                .direction(AudioDirection::Output)
                .format(AudioFormat::PCM_I16)
                .channel_count(2)
                .sharing_mode(AudioSharingMode::Shared)
                // the usual path takes the sound in bursts of up to a tenth of
                // a second, which a rhythm game's player hears late
                .performance_mode(if low { AudioPerformanceMode::LowLatency } else { AudioPerformanceMode::None })
                // room for twice the target at the usual 48 kHz
                .buffer_capacity_in_frames((AAUDIO_TARGET * 2.0 * 48_000.0) as i32)
                .open_stream()
        });
        let stream = match opened {
            Ok(stream) => stream,
            Err(error) => {
                log::warn!("could not open AAudio, playing without sound, {error:?}");
                return None;
            }
        };
        // room for twice what play keeps queued, in whole bursts: a buffer
        // smaller than that never holds the target, and play would stretch
        // the sound to fill it for ever
        let burst = stream.frames_per_burst().max(64);
        let rate = stream.sample_rate().max(1) as f64;
        let wanted = ((target * 2.0 * rate) as u32).div_ceil(burst as u32).max(2) as i32 * burst;
        // the size set comes back as an error from the ndk crate, which takes
        // any result but 0 for one, so it is read back instead
        let _ = stream.set_buffer_size_in_frames(wanted);
        let size = stream.buffer_size_in_frames();
        if let Err(error) = stream.request_start() {
            log::warn!("could not start AAudio, playing without sound, {error:?}");
            return None;
        }
        log::info!("sound through AAudio at {rate} Hz, {burst} frames a burst, a buffer of {size} of {} frames, {:?}", stream.buffer_capacity_in_frames(), stream.performance_mode());
        let low = low && stream.performance_mode() == AudioPerformanceMode::LowLatency;
        Some(AAudio { step: AUDIO_SAMPLE_RATE / rate, low, target, at: 0.0, last: [0.0; 2], out: Vec::new(), checked: (std::time::Instant::now(), stream.x_run_count()), failing: false, opened: std::time::Instant::now(), bad: 0, stream })
    }
}

#[cfg(target_os = "android")]
impl Device for AAudio {
    fn queued(&mut self) -> i64 {
        let device = (self.stream.frames_written() - self.stream.frames_read()).max(0);
        (device as f64 * self.step) as i64
    }

    fn target(&self) -> f64 {
        self.target
    }

    fn underruns(&self) -> i32 {
        self.stream.x_run_count()
    }

    fn steady(&self) -> bool {
        self.low
    }

    fn failing(&self) -> bool {
        self.failing
    }

    fn latency(&mut self) -> Option<f64> {
        let stamp = self.stream.timestamp(ndk::audio::Clockid::Monotonic).ok()?;
        let mut now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        // SAFETY: a plain clock read into a timespec that lives across it
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) };
        let now = now.tv_sec as i64 * 1_000_000_000 + now.tv_nsec as i64;
        let rate = self.stream.sample_rate().max(1) as f64;
        // the frames written past the one heard at the stamp, less the time
        // gone since
        Some((self.stream.frames_written() - stamp.frame_position) as f64 / rate - (now - stamp.time_nanoseconds) as f64 / 1e9)
    }

    fn idle(&mut self, idle: bool) {
        let _ = if idle { self.stream.request_pause() } else { self.stream.request_start() };
    }

    fn write(&mut self, frames: &[[i16; 2]]) {
        // linear between the title's frames, at the device's rate
        self.out.clear();
        // the low-latency path's device reads on whether or not anything was
        // written, and what is written behind where it reads is never heard:
        // a stream that started before the sound came, or ran dry, is put
        // ahead again with silence
        if self.low {
            let behind = self.stream.frames_read() - self.stream.frames_written();
            if behind >= 0 {
                let rate = self.stream.sample_rate().max(1) as f64;
                let lead = behind as usize + (self.target / 2.0 * rate) as usize;
                self.out.resize(lead, [0, 0]);
            }
        }
        for frame in frames {
            let next = frame.map(f32::from);
            while self.at < 1.0 {
                let t = self.at as f32;
                self.out.push([0, 1].map(|channel| (self.last[channel] + (next[channel] - self.last[channel]) * t) as i16));
                self.at += self.step;
            }
            self.at -= 1.0;
            self.last = next;
        }
        let mut done = 0;
        while done < self.out.len() {
            // SAFETY: the frames left, interleaved stereo 16-bit as the stream
            // was opened, waiting at most a tenth of a second for room
            match unsafe { self.stream.write(self.out[done..].as_ptr().cast(), (self.out.len() - done) as i32, 100_000_000) } {
                Ok(0) | Err(_) => break,
                Ok(written) => done += written as usize,
            }
        }
        // running dry more than a few times a second for seconds on end, the
        // low-latency path does not suit this device: play goes back to the
        // usual one
        // after the first ten seconds, while the game loads and its sound
        // comes in fits, and three bad stretches in a row
        if self.low && self.opened.elapsed() >= std::time::Duration::from_secs(10) && self.checked.0.elapsed() >= std::time::Duration::from_secs(3) {
            let runs = self.stream.x_run_count();
            if runs - self.checked.1 > 30 {
                self.bad += 1;
                log::info!("the low-latency sound ran dry {} times in 3 s", runs - self.checked.1);
            } else {
                self.bad = 0;
            }
            if self.bad >= 3 {
                log::warn!("the low-latency sound kept running dry, going back to the usual path");
                self.failing = true;
            }
            self.checked = (std::time::Instant::now(), runs);
        }
    }
}

const SEGMENT: usize = 1024;
const OVERLAP: usize = 256;
const SEEK: usize = 192;
const HOP: usize = SEGMENT - OVERLAP;

/// stretches sound in time without changing its pitch, WSOLA: segments of
/// the input are laid one after another, each moved within a small window to
/// where it best continues the last and crossfaded into it.
#[derive(Default)]
struct Stretch {
    input: Vec<[f32; 2]>,
    at: f64,
    tail: Vec<[f32; 2]>,
}

impl Stretch {
    /// takes more of the title's sound in.
    fn feed(&mut self, samples: &[[i16; 2]]) {
        self.input.extend(samples.iter().map(|&[l, r]| [l as f32, r as f32]));
    }

    /// frames taken in and not yet stretched out.
    fn pending(&self) -> usize {
        self.input.len().saturating_sub(self.at as usize)
    }

    /// leaves out up to frames of the oldest sound not yet stretched, and
    /// says how many it left out; the next segment crossfades over the gap.
    fn skip(&mut self, frames: usize) -> usize {
        let frames = frames.min(self.pending());
        self.at += frames as f64;
        frames
    }

    /// stretches what was taken in by ratio, longer above one, into out.
    fn stretch(&mut self, ratio: f64, out: &mut Vec<[i16; 2]>) {
        let step = HOP as f64 / ratio;
        loop {
            let base = self.at.round() as usize;
            if base + SEEK + SEGMENT > self.input.len() {
                break;
            }
            let mut best = (f32::MIN, base);
            if self.tail.is_empty() || ratio == 1.0 {
                best.1 = base;
            } else {
                for start in (base.saturating_sub(SEEK)..=base + SEEK).step_by(4) {
                    let score: f32 = (0..OVERLAP)
                        .step_by(2)
                        .map(|i| {
                            let (a, b) = (self.tail[i], self.input[start + i]);
                            (a[0] + a[1]) * (b[0] + b[1])
                        })
                        .sum();
                    if score > best.0 {
                        best = (score, start);
                    }
                }
            }
            let start = best.1;
            for i in 0..HOP {
                let sample = self.input[start + i];
                let mixed = if i < OVERLAP && !self.tail.is_empty() {
                    let w = i as f32 / OVERLAP as f32;
                    [self.tail[i][0] * (1.0 - w) + sample[0] * w, self.tail[i][1] * (1.0 - w) + sample[1] * w]
                } else {
                    sample
                };
                out.push(mixed.map(|value| value.clamp(-32768.0, 32767.0) as i16));
            }
            self.tail = self.input[start + HOP..start + SEGMENT].to_vec();
            self.at += step;
        }
        let used = (self.at as usize).saturating_sub(SEEK);
        if used > 0 {
            self.input.drain(..used);
            self.at -= used as f64;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// a device that plays at the title's rate in real time and holds at
    /// most capacity frames, its writes waiting for room as a real one's do,
    /// the clock moving only as it plays.
    struct Simulated {
        capacity: usize,
        queued: usize,
        /// frames played, which is the clock.
        played: usize,
    }

    impl Device for Simulated {
        fn queued(&mut self) -> i64 {
            self.queued as i64
        }

        fn write(&mut self, frames: &[[i16; 2]]) {
            let mut left = frames.len();
            while left > 0 {
                let room = self.capacity - self.queued;
                if room == 0 {
                    // full: wait while a burst plays
                    let burst = 96.min(self.queued);
                    self.queued -= burst;
                    self.played += burst;
                    continue;
                }
                let taken = room.min(left);
                self.queued += taken;
                left -= taken;
            }
        }

        fn target(&self) -> f64 {
            0.05
        }
    }

    /// minutes of a title making its sound on its own thread at speed
    /// times real time, a frame's worth at a time into a channel, while play
    /// takes it to a device of capacity frames: how far behind the sound
    /// ends, in seconds, counting what waits in the channel, in the pacer and
    /// in the device.
    fn run(capacity: usize, speed: f64, minutes: f64, all_at_once: bool) -> f64 {
        let mut device = Simulated { capacity, queued: 0, played: 0 };
        let mut pacer = Pacer::new(synced(device.target()), device.catch_up());
        let per_frame = (AUDIO_SAMPLE_RATE / 60.0) as usize;
        let tone: Vec<[i16; 2]> = (0..per_frame).map(|i| [((i as f32 * 0.07).sin() * 8000.0) as i16; 2]).collect();
        let mut channel: std::collections::VecDeque<Vec<[i16; 2]>> = Default::default();
        let mut made = 0usize;
        // the title, which makes each frame's sound when the clock, the
        // frames the device played, comes to it
        let mut catch_up = |played: usize, channel: &mut std::collections::VecDeque<Vec<[i16; 2]>>| {
            while ((made + per_frame) as f64) <= played as f64 * speed + per_frame as f64 {
                channel.push_back(tone.clone());
                made += per_frame;
            }
        };
        let end = (AUDIO_SAMPLE_RATE * 60.0 * minutes) as usize;
        while device.played < end {
            catch_up(device.played, &mut channel);
            let Some(first) = channel.pop_front() else {
                // nothing waiting: the device plays a burst meanwhile
                let burst = 96.min(device.queued).max(1);
                device.queued = device.queued.saturating_sub(burst);
                device.played += burst;
                continue;
            };
            let mut input = first;
            if all_at_once {
                input.extend(channel.drain(..).flatten());
            }
            // the write waits for room, and the title goes on meanwhile
            pacer.take(&mut device, &input);
        }
        let waiting: usize = channel.iter().map(Vec::len).sum();
        (waiting as f64 + pacer.stretch.pending() as f64 + device.queued as f64 / pacer.ratio) / AUDIO_SAMPLE_RATE
    }

    /// a buffer too small to hold the target, as AAudio's was, must not
    /// leave the sound further and further behind.
    #[test]
    fn a_small_buffer_does_not_drift() {
        let behind = run(192, 1.0, 5.0, true);
        assert!(behind < 0.2, "{:.0} ms behind after five minutes", behind * 1000.0);
    }

    #[test]
    fn a_roomy_buffer_stays_near_the_target() {
        let behind = run(4096, 1.0, 5.0, true);
        assert!(behind < 0.2, "{:.0} ms behind after five minutes", behind * 1000.0);
    }

    /// a title running a little fast makes sound faster than it plays, which
    /// is squeezed or left out rather than piled up.
    #[test]
    fn a_fast_title_does_not_drift() {
        let behind = run(4096, 1.05, 5.0, true);
        assert!(behind < 0.25, "{:.0} ms behind after five minutes", behind * 1000.0);
    }

    /// at one to one the sound goes out as it came, a square wave of a
    /// game's music with no splice in it
    #[test]
    fn unstretched_sound_goes_out_as_it_came() {
        let square: Vec<[i16; 2]> = (0..48_000).map(|i| if (i / 37) % 2 == 0 { [6000; 2] } else { [-6000; 2] }).collect();
        let mut stretch = Stretch::default();
        let mut out = Vec::new();
        for chunk in square.chunks(547) {
            stretch.feed(chunk);
            stretch.stretch(1.0, &mut out);
        }
        assert!(out.len() > 40_000);
        assert!(out == square[..out.len()], "spliced at {:?}", out.iter().zip(&square).position(|(a, b)| a != b));
    }

    /// a device that keeps the sound at the target hears it as it came,
    /// a square wave of a game's music with no splice in it
    #[test]
    fn sound_near_the_target_goes_out_as_it_came() {
        struct Steady(Vec<[i16; 2]>);
        impl Device for Steady {
            fn queued(&mut self) -> i64 {
                (AUDIO_SAMPLE_RATE * 0.1) as i64
            }
            fn write(&mut self, frames: &[[i16; 2]]) {
                self.0.extend_from_slice(frames);
            }
        }
        let square: Vec<[i16; 2]> = (0..96_000).map(|i| if (i / 37) % 2 == 0 { [6000; 2] } else { [-6000; 2] }).collect();
        let (mut device, mut pacer) = (Steady(Vec::new()), Pacer::new(0.1, (0.4, 0.1)));
        for chunk in square.chunks(545) {
            pacer.take(&mut device, chunk);
        }
        assert!(device.0.len() > 80_000);
        assert!(device.0 == square[..device.0.len()], "spliced at {:?}", device.0.iter().zip(&square).position(|(a, b)| a != b));
    }

    #[test]
    fn skipping_leaves_out_only_what_is_pending() {
        let mut stretch = Stretch::default();
        stretch.feed(&[[0; 2]; 1000]);
        assert_eq!(stretch.pending(), 1000);
        assert_eq!(stretch.skip(400), 400);
        assert_eq!(stretch.pending(), 600);
        assert_eq!(stretch.skip(10_000), 600);
        assert_eq!(stretch.pending(), 0);
    }
}
