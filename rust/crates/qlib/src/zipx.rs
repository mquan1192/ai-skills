//! Zip archives. Source: `zipfile` (8 files). Written archives use a fixed time (1980-01-01, `ZIP_TIME` of the
//! Python tools) so the output is reproducible; the header fields are those Python writes on every host.

use crate::err::QErr;
use std::io::{Cursor, Read, Write};
use std::path::Path;
use std::sync::Arc;

/// One member to write.
#[derive(Debug, Clone)]
pub struct Member {
    pub name: String,
    pub data: Vec<u8>,
    /// `ZIP_DEFLATED` (level 9) when true, `ZIP_STORED` otherwise.
    pub deflate: bool,
    /// Unix mode, written as `external_attr = mode << 16` exactly as given (`0o644`, or `0o100755` for `bin/q`).
    /// `None`: `0o600`, the default of `ZipFile.writestr(name, …)`.
    pub mode: Option<u32>,
}

/// What `ZipFile.infolist()` tells about one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub name: String,
    pub size: u64,
    pub compressed: u64,
    /// `external_attr >> 16` of the central directory, whatever system the archive says it was made on; `None` when
    /// it holds no Unix attributes.
    pub mode: Option<u32>,
    /// The host byte says Unix: only then does an unpacking tool such as `unzip` use `mode`.
    pub unix: bool,
    pub encrypted: bool,
}

impl Info {
    pub fn is_dir(&self) -> bool {
        self.name.ends_with('/')
    }

    /// The member is a symbolic link: its data is the path the link points to.
    pub fn is_symlink(&self) -> bool {
        self.mode.is_some_and(|m| m & 0o170_000 == 0o120_000)
    }
}

/// An archive open for reading (`zipfile.ZipFile(path)`), read into memory once.
pub struct Archive {
    zip: zip::ZipArchive<Cursor<Arc<[u8]>>>,
    /// The same bytes: `infos` reads what the crate hides.
    data: Arc<[u8]>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive, QErr> {
        Archive::from_bytes(crate::fs::read_bytes(path)?)
    }

    /// `ZipFile(io.BytesIO(data))`; not a zip → `File is not a zip file` (`BadZipFile`).
    pub fn from_bytes(data: Vec<u8>) -> Result<Archive, QErr> {
        let data: Arc<[u8]> = data.into();
        zip::ZipArchive::new(Cursor::new(Arc::clone(&data)))
            .map(|zip| Archive { zip, data })
            .map_err(|_| QErr::failed("File is not a zip file"))
    }

    /// `namelist()`, in archive order.
    pub fn names(&self) -> Vec<String> {
        (0..self.zip.len()).map(|i| self.zip.name_for_index(i).and_then(Result::ok).map(|n| n.into_owned()).unwrap_or_default()).collect()
    }

    /// `infolist()`, in archive order.
    pub fn infos(&mut self) -> Result<Vec<Info>, QErr> {
        let mut out = Vec::new();
        for i in 0..self.zip.len() {
            let f = self.zip.by_index_raw(i).map_err(|e| QErr::failed(e.to_string()))?;
            out.push(Info {
                name: f.name().map_err(|e| QErr::failed(e.to_string()))?.into_owned(),
                size: f.size(),
                compressed: f.compressed_size(),
                mode: mode_at(&self.data, f.central_header_start()),
                unix: host_at(&self.data, f.central_header_start()) == Some(3),
                encrypted: f.encrypted(),
            });
        }
        Ok(out)
    }

    /// `read(name)`; the checksum is verified.
    pub fn read(&mut self, name: &str) -> Result<Vec<u8>, QErr> {
        self.read_max(name, u64::MAX)
    }

    /// `read(name)` that stops with an error at more than `max` bytes, whatever size the archive gives for it.
    pub fn read_max(&mut self, name: &str, max: u64) -> Result<Vec<u8>, QErr> {
        let i = self
            .zip
            .index_for_name(name)
            .ok_or_else(|| QErr::failed(format!("There is no item named {} in the archive", crate::text::repr(name))))?;
        let f = self.zip.by_index(i).map_err(|e| QErr::failed(e.to_string()))?;
        let mut data = Vec::new();
        f.take(max.saturating_add(1)).read_to_end(&mut data).map_err(|e| QErr::failed(e.to_string()))?;
        if data.len() as u64 > max {
            return Err(QErr::failed(format!("{} is larger than the {max} bytes left for it", crate::text::repr(name))));
        }
        Ok(data)
    }
}

/// `external_attr >> 16` of the central header at `at`. `unix_mode()` of the crate goes by the "made by" byte, so it
/// makes up a mode for an archive written on Windows and a link in it reads as a plain file.
fn mode_at(data: &[u8], at: u64) -> Option<u32> {
    let head = data.get(usize::try_from(at).ok()?..)?;
    let bytes = head.strip_prefix(b"PK\x01\x02").and_then(|h| h.get(36..38))?;
    Some(u32::from(u16::from_le_bytes(bytes.try_into().ok()?))).filter(|m| *m != 0)
}

/// The host byte ("made by") of the central header at `at`: 0 DOS, 3 Unix, 10 NTFS.
fn host_at(data: &[u8], at: u64) -> Option<u8> {
    data.get(usize::try_from(at).ok()?..)?.strip_prefix(b"PK\x01\x02")?.get(1).copied()
}

/// Member names, in archive order (`namelist()`).
pub fn list(path: &Path) -> Result<Vec<String>, QErr> {
    Ok(Archive::open(path)?.names())
}

/// Bytes of one member (`read(name)`). Many members of one archive: use [`Archive`].
pub fn read_member(path: &Path, name: &str) -> Result<Vec<u8>, QErr> {
    Archive::open(path)?.read(name)
}

/// The bytes of a new archive with `members`, in the given order.
pub fn to_bytes(members: &[Member]) -> Result<Vec<u8>, QErr> {
    let fail = |e: zip::result::ZipError| QErr::failed(e.to_string());
    let time = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).map_err(|e| QErr::failed(e.to_string()))?;
    let mut w = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for m in members {
        let base = zip::write::SimpleFileOptions::default().last_modified_time(time);
        let o = if m.deflate {
            base.compression_method(zip::CompressionMethod::Deflated).compression_level(Some(9))
        } else {
            base.compression_method(zip::CompressionMethod::Stored)
        };
        w.start_file(m.name.as_str(), o).map_err(fail)?;
        w.write_all(&m.data)?;
    }
    let mut bytes = w.finish().map_err(fail)?.into_inner();
    patch_central_directory(&mut bytes, members);
    Ok(bytes)
}

/// Write a new archive with `members`, in the given order.
pub fn write(path: &Path, members: &[Member]) -> Result<(), QErr> {
    crate::fs::write_bytes(path, &to_bytes(members)?)
}

/// Python writes `create_system = 3` (Unix), `external_attr = mode << 16` and version 2.0 for every member; the `zip`
/// crate writes the host system, adds the regular-file bit and gives version 1.0 to a stored member.
fn patch_central_directory(b: &mut [u8], members: &[Member]) {
    let le16 = |b: &[u8], at: usize| {
        b.get(at..at + 2).and_then(|x| <[u8; 2]>::try_from(x).ok()).map_or(0, |x| usize::from(u16::from_le_bytes(x)))
    };
    let le32 = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .and_then(|x| <[u8; 4]>::try_from(x).ok())
            .and_then(|x| usize::try_from(u32::from_le_bytes(x)).ok())
            .unwrap_or(0)
    };
    let Some(end) = b.windows(4).rposition(|w| w == b"PK\x05\x06") else { return };
    let mut at = le32(b, end + 16);
    for m in members {
        if b.get(at..at + 4) != Some(b"PK\x01\x02") {
            return;
        }
        let next = at + 46 + le16(b, at + 28) + le16(b, at + 30) + le16(b, at + 32);
        let local = le32(b, at + 42);
        if let Some(slot) = b.get_mut(at + 4..at + 8) {
            slot.copy_from_slice(&[20, 3, 20, 0]);
        }
        if let Some(slot) = b.get_mut(local + 4..local + 6) {
            slot.copy_from_slice(&[20, 0]);
        }
        if let Some(slot) = b.get_mut(at + 38..at + 42) {
            slot.copy_from_slice(&(m.mode.unwrap_or(0o600) << 16).to_le_bytes());
        }
        at = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_python_bytes() {
        let m = |name: &str, data: &[u8], deflate, mode| Member { name: name.into(), data: data.into(), deflate, mode };
        let b = to_bytes(&[m("d/a.txt", b"hello hello hello", true, Some(0o644)), m("bin/q", b"x", false, Some(0o100_755))]).unwrap();
        // Python 3.12.6, ZipInfo(name, (1980,1,1,0,0,0)) with external_attr = mode << 16, writestr(…, compresslevel=9)
        assert_eq!(crate::hash::sha256_hex(&b), "55c105856102e58d5e5da46d9540fb5a8fcc6d690a847191162d649900f6f269");
        let mut a = Archive::from_bytes(b).unwrap();
        assert_eq!(a.names(), vec!["d/a.txt", "bin/q"]);
        assert_eq!(a.read("d/a.txt").unwrap(), b"hello hello hello");
        assert_eq!(a.read_max("d/a.txt", 17).unwrap().len(), 17);
        assert!(a.read_max("d/a.txt", 16).unwrap_err().msg.contains("larger than"));
        assert_eq!(a.infos().unwrap().get(1).and_then(|i| i.mode), Some(0o100_755));
        assert_eq!(a.read("no").unwrap_err().msg, "There is no item named 'no' in the archive");
        assert!(Archive::from_bytes(b"no zip".to_vec()).is_err());
    }

    /// A zip tool on Windows writes the DOS (0) or NTFS (10) host byte; the link bits stand in the header all the same.
    #[test]
    fn a_symlink_is_seen_whatever_the_host_byte_says() {
        let m = |name: &str, mode| Member { name: name.into(), data: b"../x".into(), deflate: false, mode };
        let members = [m("a.txt", Some(0o100_644)), m("link", Some(0o120_777)), m("dos.txt", Some(0))];
        for host in [3u8, 0, 10] {
            let mut b = to_bytes(&members).unwrap();
            let heads: Vec<usize> = (0..b.len()).filter(|&i| b[i..].starts_with(b"PK\x01\x02")).collect();
            assert_eq!(heads.len(), 3);
            heads.iter().for_each(|h| b[h + 5] = host);
            let infos = Archive::from_bytes(b).unwrap().infos().unwrap();
            assert!(infos.iter().all(|i| i.unix == (host == 3)), "host byte {host}");
            let got: Vec<_> = infos.iter().map(|i| (i.mode, i.is_symlink())).collect();
            assert_eq!(got, [(Some(0o100_644), false), (Some(0o120_777), true), (None, false)], "host byte {host}");
        }
    }
}
