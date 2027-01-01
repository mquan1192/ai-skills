//! Sound without a library: the energy of a PCM16 WAV in steps of 20 ms, and the length of a recording as its header
//! gives it (WAV, MP4 / M4A / MOV, MKV / WebM). Energy is not speech: music and noise have it too.

use qlib::err::QErr;
use std::fs::File;
use std::io::{BufReader, Read, Seek, SeekFrom};
use std::path::Path;

/// Steps per second.
const STEPS: u32 = 50;
/// A header box or element larger than this is not read.
const MAX_HEAD: u64 = 64 * 1024 * 1024;

const RATES: std::ops::RangeInclusive<u32> = 4_000..=768_000;
const MAX_CHANNELS: u16 = 64;

pub struct Sound {
    /// Level of each step in dB below full scale.
    levels: Vec<f32>,
    /// Above this level a step may be a voice.
    limit: f32,
    /// The quietest tenth of the recording.
    floor: f32,
}

struct Wav {
    channels: u16,
    rate: u32,
    bits: u16,
    format: u16,
    /// Bytes of sound that the header promises, never more than the file holds.
    size: u64,
}

fn io(e: &std::io::Error) -> QErr {
    QErr::failed(e.to_string())
}

fn le(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, x| n << 8 | u64::from(*x))
}

fn be(b: &[u8]) -> u64 {
    b.iter().fold(0, |n, x| n << 8 | u64::from(*x))
}

fn part(b: &[u8], from: usize, n: usize) -> &[u8] {
    b.get(from..from + n).unwrap_or(&[])
}

/// Reads up to the start of the samples.
fn wav_head<R: Read + Seek>(r: &mut R, total: u64) -> Result<Wav, QErr> {
    let wav = wav_fields(r, total)?;
    // a step of 20 ms is read at once, and a slow rate would mean millions of steps
    if !RATES.contains(&wav.rate) || !(1..=MAX_CHANNELS).contains(&wav.channels) {
        return Err(QErr::failed(format!("damaged WAV header: {} samples a second, {} channels", wav.rate, wav.channels)));
    }
    Ok(wav)
}

fn wav_fields<R: Read + Seek>(r: &mut R, total: u64) -> Result<Wav, QErr> {
    let mut head = [0u8; 12];
    r.read_exact(&mut head).map_err(|_| QErr::failed("not a WAV file"))?;
    if part(&head, 0, 4) != b"RIFF" || part(&head, 8, 4) != b"WAVE" {
        return Err(QErr::failed("not a WAV file"));
    }
    let mut wav = Wav { channels: 0, rate: 0, bits: 0, format: 0, size: 0 };
    loop {
        let mut chunk = [0u8; 8];
        r.read_exact(&mut chunk).map_err(|_| QErr::failed("WAV without sound data"))?;
        let size = le(part(&chunk, 4, 4));
        match part(&chunk, 0, 4) {
            b"fmt " if (16..=1024).contains(&size) => {
                let mut body = vec![0u8; usize::try_from(size).unwrap_or(16)];
                r.read_exact(&mut body).map_err(|e| io(&e))?;
                let short = |at: usize| u16::try_from(le(part(&body, at, 2))).unwrap_or(0);
                (wav.format, wav.channels, wav.bits) = (short(0), short(2), short(14));
                if wav.format == 0xFFFE {
                    wav.format = short(24);
                }
                wav.rate = u32::try_from(le(part(&body, 4, 4))).unwrap_or(0);
            }
            b"data" => {
                let left = total.saturating_sub(r.stream_position().map_err(|e| io(&e))?);
                // a program that writes to a pipe leaves the size open
                wav.size = if size == 0 { left } else { size.min(left) };
                return Ok(wav);
            }
            _ => {
                let skip = i64::try_from(size + size % 2).unwrap_or(i64::MAX);
                r.seek(SeekFrom::Current(skip)).map_err(|e| io(&e))?;
            }
        }
    }
}

impl Sound {
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    pub fn read(path: &str) -> Result<Sound, QErr> {
        let file = File::open(path).map_err(|e| io(&e))?;
        let total = file.metadata().map_err(|e| io(&e))?.len();
        let mut r = BufReader::with_capacity(1 << 18, file);
        let wav = wav_head(&mut r, total)?;
        if wav.format != 1 || wav.bits != 16 {
            return Err(QErr::failed(
                "not PCM 16 bit: write one with `ffmpeg -nostdin -i IN -vn -ac 1 -ar 16000 -c:a pcm_s16le OUT.wav`",
            ));
        }
        let step = (wav.rate / STEPS) as usize * usize::from(wav.channels) * 2;
        let mut data = r.take(wav.size);
        let mut buf = vec![0u8; step];
        let mut levels = Vec::new();
        while data.read_exact(&mut buf).is_ok() {
            let sum: f64 = buf
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| f64::from(i16::from_le_bytes(*b)))
                .map(|x| x * x)
                .sum();
            let rms = (sum / (step / 2) as f64).sqrt() / 32768.0;
            levels.push((20.0 * rms.max(1e-5).log10()) as f32);
        }
        if levels.is_empty() {
            return Err(QErr::failed("WAV without sound data"));
        }
        let mut sorted = levels.clone();
        sorted.sort_by(f32::total_cmp);
        let at = |share: f64| sorted.get((sorted.len() as f64 * share) as usize).copied().unwrap_or(-100.0);
        let (floor, loud) = (at(0.1), at(0.95));
        // a third of the way from the quiet parts to the loud ones, and never within 6 dB of the noise
        let limit = (floor + (loud - floor) * 0.35).max(floor + 6.0).max(-60.0);
        Ok(Sound { levels, limit, floor })
    }

    #[allow(clippy::cast_precision_loss)]
    pub fn length(&self) -> f64 {
        self.levels.len() as f64 / f64::from(STEPS)
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn steps(&self, start: f64, end: f64) -> &[f32] {
        let at = |t: f64| ((t.max(0.0) * f64::from(STEPS)).round() as usize).min(self.levels.len());
        self.levels.get(at(start)..at(end)).unwrap_or(&[])
    }

    /// Seconds between the two times in which something can be heard.
    #[allow(clippy::cast_precision_loss)]
    pub fn heard(&self, start: f64, end: f64) -> f64 {
        self.steps(start, end).iter().filter(|l| **l > self.limit).count() as f64 / f64::from(STEPS)
    }

    /// Nothing between the two times stands out of the quietest tenth of the recording.
    pub fn silent(&self, start: f64, end: f64) -> bool {
        let steps = self.steps(start, end);
        !steps.is_empty() && steps.iter().all(|l| *l < (self.floor + 4.0).max(-65.0)) && self.limit > self.floor + 8.0
    }
}

fn wav_length(path: &Path) -> Option<f64> {
    let file = File::open(path).ok()?;
    let total = file.metadata().ok()?.len();
    let wav = wav_head(&mut BufReader::new(file), total).ok()?;
    let second = u64::from(wav.rate) * u64::from(wav.channels) * u64::from(wav.bits / 8);
    ratio(wav.size, second)
}

#[allow(clippy::cast_precision_loss)]
fn ratio(units: u64, per_second: u64) -> Option<f64> {
    (per_second > 0 && units > 0).then_some(units as f64 / per_second as f64)
}

/// `moov/mvhd` of an MP4 family file. The box may stand at the end, after the sound: boxes are skipped, not read.
fn mp4_length(path: &Path) -> Option<f64> {
    let mut file = File::open(path).ok()?;
    let total = file.metadata().ok()?.len();
    let mut end = total;
    let mut at = 0;
    while at + 8 <= end {
        file.seek(SeekFrom::Start(at)).ok()?;
        let mut head = [0u8; 16];
        file.read_exact(head.get_mut(..8)?).ok()?;
        let (mut size, mut skip) = (be(part(&head, 0, 4)), 8);
        let kind = [head[4], head[5], head[6], head[7]];
        if size == 1 {
            file.read_exact(head.get_mut(8..)?).ok()?;
            (size, skip) = (be(part(&head, 8, 8)), 16);
        } else if size == 0 {
            size = end - at;
        }
        if size < skip {
            return None;
        }
        match &kind {
            b"moov" => (end, at) = (at.checked_add(size)?.min(total), at + skip),
            b"mvhd" => {
                let mut b = [0u8; 32];
                file.read_exact(&mut b).ok()?;
                return if b[0] == 1 {
                    ratio(be(part(&b, 24, 8)), be(part(&b, 20, 4)))
                } else {
                    ratio(be(part(&b, 16, 4)), be(part(&b, 12, 4)))
                };
            }
            _ => at = at.checked_add(size)?,
        }
    }
    None
}

/// A number of Matroska: the first byte says how long it is. `mark`: keep the bit that says it (an element id).
fn vint(r: &mut impl Read, mark: bool) -> Option<(u64, usize)> {
    let mut b = [0u8; 8];
    r.read_exact(b.get_mut(..1)?).ok()?;
    let n = b[0].leading_zeros() as usize + 1;
    if n > 8 {
        return None;
    }
    r.read_exact(b.get_mut(1..n)?).ok()?;
    let all = be(part(&b, 0, n));
    Some((if mark { all } else { all & !(1 << (7 * n)) }, n))
}

/// `Segment/Info/Duration` of a Matroska or WebM file. A stream that was never closed has none.
fn mkv_length(path: &Path) -> Option<f64> {
    const SEGMENT: u64 = 0x1853_8067;
    const INFO: u64 = 0x1549_A966;
    const CLUSTER: u64 = 0x1F43_B675;
    let file = File::open(path).ok()?;
    let mut r = BufReader::new(file);
    let (mut scale, mut length) = (1_000_000.0, None);
    let mut end = u64::MAX;
    for _ in 0..200 {
        if r.stream_position().ok()? >= end {
            break;
        }
        let Some((id, _)) = vint(&mut r, true) else { break };
        let (size, _) = vint(&mut r, false)?;
        match id {
            SEGMENT => {}
            CLUSTER => break,
            INFO => end = r.stream_position().ok()?.checked_add(size)?,
            0x2A_D7B1 | 0x4489 if size <= 8 => {
                let mut b = [0u8; 8];
                r.read_exact(b.get_mut(..usize::try_from(size).ok()?)?).ok()?;
                if id == 0x4489 {
                    length = Some(if size == 4 { f64::from(f32::from_be_bytes([b[0], b[1], b[2], b[3]])) } else { f64::from_be_bytes(b) });
                } else {
                    #[allow(clippy::cast_precision_loss)]
                    let n = be(part(&b, 0, usize::try_from(size).ok()?)) as f64;
                    scale = n;
                }
            }
            _ if size < MAX_HEAD => {
                r.seek(SeekFrom::Current(i64::try_from(size).ok()?)).ok()?;
            }
            _ => break,
        }
    }
    length.map(|x| x * scale / 1e9).filter(|x| x.is_finite() && *x > 0.0)
}

/// Seconds of a recording, when its header says so; an MP3, OGG, FLAC or AAC file does not in a simple way.
pub fn length(path: &Path) -> Option<f64> {
    let ext = path.extension()?.to_str()?.to_lowercase();
    match ext.as_str() {
        "wav" => wav_length(path),
        "mp4" | "m4a" | "mov" | "m4v" | "3gp" => mp4_length(path),
        "mkv" | "webm" | "mka" => mkv_length(path),
        _ => None,
    }
}
