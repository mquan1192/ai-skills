//! The members of an archive, read as CPython's `zipfile` reads them.
//!
//! Private, because `qlib::zipx` keeps one member per name: an archive can hold two members with the same name, and
//! the gate must read both. The bytes of a member are still unpacked, and their checksum verified, by `zipx`.

use qlib::err::QErr;

/// One member of the central directory.
pub struct Member {
    pub name: String,
    /// Name as the local header must repeat it.
    orig_name: String,
    flags: u16,
    method: u16,
    crc: u32,
    packed: u64,
    size: u64,
    header: i128,
    /// Where the next member (or the directory) starts.
    end: i128,
}

/// Why the directory could not be read.
enum Bad {
    /// `BadZipFile`: not an archive; the caller scans the raw bytes.
    NotZip,
    /// Python stops with another error.
    Stop(&'static str),
}

const LOCAL: &[u8] = b"PK\x03\x04";
const CENTRAL: &[u8] = b"PK\x01\x02";
const END: &[u8] = b"PK\x05\x06";
const END64: &[u8] = b"PK\x06\x06";
const LOCATOR64: &[u8] = b"PK\x06\x07";
const UTF8_NAME: u16 = 0x800;
/// `_check_compression` / `MAX_EXTRACT_VERSION`.
const MAX_VERSION: u8 = 63;

const CP437: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

fn uint(b: &[u8], at: usize, len: usize) -> Option<u64> {
    let part = b.get(at..at.checked_add(len)?)?;
    Some(part.iter().rev().fold(0, |v, x| (v << 8) | u64::from(*x)))
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    uint(b, at, 2).and_then(|v| u16::try_from(v).ok())
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    uint(b, at, 4).and_then(|v| u32::try_from(v).ok())
}

/// `data[at..at + len]` cut at the end, as `fp.read(len)`.
fn cut(b: &[u8], at: usize, len: usize) -> &[u8] {
    b.get(at.min(b.len())..at.saturating_add(len).min(b.len())).unwrap_or_default()
}

fn crc32(b: &[u8]) -> u32 {
    !b.iter().fold(u32::MAX, |crc, x| {
        (0..8).fold(crc ^ u32::from(*x), |c, _| if c & 1 == 1 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 })
    })
}

fn decode_name(raw: &[u8], flags: u16) -> Option<String> {
    if flags & UTF8_NAME != 0 {
        return String::from_utf8(raw.to_vec()).ok();
    }
    Some(raw.iter().map(|b| if *b < 128 { char::from(*b) } else { CP437.chars().nth(usize::from(*b) - 128).unwrap_or('\u{fffd}') }).collect())
}

/// `_sanitize_filename`: cut at the first NUL, `/` as separator.
fn clean_name(name: &str) -> String {
    let name = name.split('\0').next().unwrap_or_default();
    if cfg!(windows) { name.replace('\\', "/") } else { name.to_owned() }
}

/// `(size of the directory, offset as written, position of the end record)`.
fn end_record(d: &[u8]) -> Result<(u64, u64, u64), Bad> {
    let last = d.len().checked_sub(22).ok_or(Bad::NotZip)?;
    let tail = cut(d, last, 22);
    let at = if tail.starts_with(END) && tail.ends_with(b"\0\0") {
        last
    } else {
        let from = d.len().saturating_sub(65535 + 22);
        let found = cut(d, from, d.len()).windows(4).rposition(|w| w == END).ok_or(Bad::NotZip)?;
        from + found
    };
    let field = |at, len| uint(d, at, len).ok_or(Bad::NotZip);
    if cut(d, at, 22).len() != 22 {
        return Err(Bad::NotZip);
    }
    let plain = (field(at + 12, 4)?, field(at + 16, 4)?, at as u64);
    let Some(loc) = at.checked_sub(20) else { return Ok(plain) };
    if !cut(d, loc, 4).starts_with(LOCATOR64) {
        return Ok(plain);
    }
    if field(loc + 4, 4)? != 0 || field(loc + 16, 4)? > 1 {
        return Err(Bad::NotZip);
    }
    let relative = field(loc + 8, 8)?;
    let expected = loc.checked_sub(56).ok_or(Bad::NotZip)?;
    let mut rec = usize::try_from(relative).ok().filter(|r| *r <= expected).ok_or(Bad::NotZip)?;
    let mut extra = (expected - rec) as u64;
    if !cut(d, rec, 4).starts_with(END64) && rec != expected {
        rec = expected; // prepended data
        extra = 0;
    }
    if !cut(d, rec, 4).starts_with(END64) {
        return Err(Bad::NotZip);
    }
    let (size, offset) = (field(rec + 40, 8)?, field(rec + 48, 8)?);
    if offset.checked_add(size) != Some(relative) || field(rec + 4, 8)?.checked_add(12) != Some(56 + extra) {
        return Err(Bad::NotZip);
    }
    Ok((size, offset, expected as u64 - extra))
}

/// `ZipInfo._decodeExtra`: ZIP64 sizes and the Unicode path field.
fn decode_extra(m: &mut Member, mut extra: &[u8], name_crc: u32) -> Option<()> {
    while extra.len() >= 4 {
        let (kind, len) = (u16_at(extra, 0)?, usize::from(u16_at(extra, 2)?));
        let mut data = extra.get(4..len + 4)?;
        if kind == 1 {
            let mut take = || {
                let v = uint(data, 0, 8);
                data = data.get(8..).unwrap_or_default();
                v
            };
            if m.size == u64::MAX || m.size == 0xFFFF_FFFF {
                m.size = take()?;
            }
            if m.packed == 0xFFFF_FFFF {
                m.packed = take()?;
            }
            if m.header == 0xFFFF_FFFF {
                m.header = i128::from(take()?);
            }
        } else if kind == 0x7075 {
            let (version, crc) = (uint(data, 0, 1)?, u32_at(data, 1)?);
            if version == 1 && crc == name_crc {
                let name = std::str::from_utf8(data.get(5..)?).ok()?;
                if !name.is_empty() {
                    m.name = clean_name(name);
                }
            }
        }
        extra = extra.get(len + 4..)?;
    }
    Some(())
}

fn directory(d: &[u8]) -> Result<Vec<Member>, Bad> {
    let (size, offset, location) = end_record(d)?;
    let start = location.checked_sub(size).ok_or(Bad::NotZip)?;
    let before = i128::from(start) - i128::from(offset); // data in front of the archive
    let at = usize::try_from(start).map_err(|_| Bad::NotZip)?;
    let dir = cut(d, at, usize::try_from(size).map_err(|_| Bad::NotZip)?);
    let mut out: Vec<Member> = Vec::new();
    let mut p = 0;
    while (p as u64) < size {
        let head = dir.get(p..p + 46).ok_or(Bad::NotZip)?;
        if !head.starts_with(CENTRAL) {
            return Err(Bad::NotZip);
        }
        let half = |at| u16_at(head, at).ok_or(Bad::NotZip);
        let word = |at| u32_at(head, at).ok_or(Bad::NotZip);
        let (name_len, extra_len, comment_len) =
            (usize::from(half(28)?), usize::from(half(30)?), usize::from(half(32)?));
        let raw = cut(dir, p + 46, name_len);
        let extra = cut(dir, p + 46 + name_len, extra_len);
        let flags = half(8)?;
        let orig_name = decode_name(raw, flags).ok_or(Bad::Stop("a member name is not valid UTF-8"))?;
        if head.get(6).is_some_and(|v| *v > MAX_VERSION) {
            return Err(Bad::Stop("a member needs a newer zip version"));
        }
        let mut m = Member {
            name: clean_name(&orig_name),
            orig_name,
            flags,
            method: half(10)?,
            crc: word(16)?,
            packed: u64::from(word(20)?),
            size: u64::from(word(24)?),
            header: i128::from(word(42)?),
            end: 0,
        };
        decode_extra(&mut m, extra, crc32(raw)).ok_or(Bad::NotZip)?;
        m.header += before;
        out.push(m);
        p += 46 + name_len + extra_len + comment_len;
    }
    let mut order: Vec<usize> = (0..out.len()).collect();
    order.sort_by_key(|i| out.get(*i).map_or(0, |m| m.header));
    let mut end = i128::from(start);
    for i in order.into_iter().rev() {
        if let Some(m) = out.get_mut(i) {
            m.end = end;
            end = m.header;
        }
    }
    Ok(out)
}

/// `infolist()`; `None` = not an archive (`BadZipFile`), `Err` = an archive that cannot be read.
pub fn members(data: &[u8]) -> Result<Option<Vec<Member>>, QErr> {
    match directory(data) {
        Ok(list) => Ok(Some(list)),
        Err(Bad::NotZip) => Ok(None),
        Err(Bad::Stop(why)) => Err(QErr::failed(why)),
    }
}

impl Member {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }

    /// `archive.read(info)`; `Err` for everything that would leave content unread.
    pub fn read(&self, data: &[u8]) -> Result<Vec<u8>, QErr> {
        let bad = |why: &str| QErr::failed(why.to_owned());
        let at = usize::try_from(self.header).map_err(|_| bad("bad member offset"))?;
        let head = cut(data, at, 30);
        if head.len() != 30 || !head.starts_with(LOCAL) {
            return Err(bad("bad member header"));
        }
        let (Some(flags), Some(name_len), Some(extra_len)) = (u16_at(head, 6), u16_at(head, 26), u16_at(head, 28))
        else {
            return Err(bad("bad member header"));
        };
        let name_len = usize::from(name_len);
        if self.flags & 0x60 != 0 {
            return Err(bad("patched or strongly encrypted member"));
        }
        if decode_name(cut(data, at + 30, name_len), flags).as_ref() != Some(&self.orig_name) {
            return Err(bad("the member has two different names"));
        }
        let from = at + 30 + name_len + usize::from(extra_len);
        if from as i128 + i128::from(self.packed) > self.end && self.end != self.header {
            return Err(bad("overlapped members"));
        }
        if self.flags & 1 != 0 {
            return Err(bad("encrypted member"));
        }
        if self.method != 0 && self.method != 8 {
            return Err(QErr::failed(format!("compression method {} is not supported", self.method)));
        }
        let packed = usize::try_from(self.packed)
            .ok()
            .and_then(|n| data.get(from..from.checked_add(n)?))
            .ok_or_else(|| bad("truncated member"))?;
        self.unpack(packed)
    }

    /// Unpack through an archive of this one member: `zipx` verifies the checksum.
    fn unpack(&self, packed: &[u8]) -> Result<Vec<u8>, QErr> {
        let too_big = |_| QErr::failed("member too big");
        let packed_len = u32::try_from(packed.len()).map_err(too_big)?;
        let size = u32::try_from(self.size).map_err(too_big)?;
        let directory_at = u32::try_from(packed.len() + 31).map_err(too_big)?;
        let mut common = Vec::with_capacity(26);
        common.extend([20, 0, 0, 0]);
        common.extend(self.method.to_le_bytes());
        common.extend([0, 0, 0x21, 0]);
        common.extend(self.crc.to_le_bytes());
        common.extend(packed_len.to_le_bytes());
        common.extend(size.to_le_bytes());
        common.extend([1, 0, 0, 0]);
        let mut zip = Vec::with_capacity(packed.len() + 128);
        zip.extend(LOCAL);
        zip.extend(&common);
        zip.push(b'm');
        zip.extend(packed);
        zip.extend(CENTRAL);
        zip.extend([20, 0]);
        zip.extend(&common);
        zip.extend([0; 14]);
        zip.push(b'm');
        zip.extend(END);
        zip.extend([0, 0, 0, 0, 1, 0, 1, 0, 47, 0, 0, 0]);
        zip.extend(directory_at.to_le_bytes());
        zip.extend([0, 0]);
        let out = qlib::zipx::Archive::from_bytes(zip)?.read("m")?;
        // a size above the real one, with the right checksum, is accepted as in Python: the content is complete
        if out.len() as u64 > self.size {
            return Err(QErr::failed("the member is bigger than its header says"));
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc_and_names() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(CP437.chars().count(), 128);
        assert_eq!(decode_name(b"a\x82\xff", 0).as_deref(), Some("aé\u{a0}"));
        assert_eq!(decode_name(b"\xff", UTF8_NAME), None);
        assert_eq!(clean_name("a\0b"), "a");
    }

    #[test]
    fn not_an_archive() {
        assert!(members(b"").unwrap().is_none());
        assert!(members(b"plain text, no archive at all").unwrap().is_none());
        assert!(members(b"PK\x05\x06").unwrap().is_none());
    }
}
