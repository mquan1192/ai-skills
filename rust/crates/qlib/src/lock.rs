//! Locks. Source: `msvcrt.locking` / `fcntl.flock` (steplog, turn log: non-blocking, one attempt) and
//! `os.open(O_CREAT | O_EXCL)` lock files (tasks, router events). `File::try_lock` works on local NTFS (Measured).

use crate::err::QErr;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// An exclusive lock on an open file; released when dropped (the handle closes).
pub struct FileLock {
    file: File,
}

impl FileLock {
    /// Open (create) `path` for appending and take the lock without waiting. `Ok(None)` = held by another
    /// process (Python: `OSError` from `LK_NBLCK` / `LOCK_NB`).
    pub fn try_acquire(path: &Path) -> Result<Option<FileLock>, QErr> {
        let file = OpenOptions::new().create(true).append(true).read(true).open(path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(FileLock { file })),
            Err(std::fs::TryLockError::WouldBlock) => Ok(None),
            Err(std::fs::TryLockError::Error(e)) => Err(e.into()),
        }
    }

    /// The locked file (to append to it while locked).
    pub fn file(&mut self) -> &mut File {
        &mut self.file
    }
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = self.file.unlock();
    }
}

/// A lock file made with `O_CREAT | O_EXCL`; removed when dropped.
pub struct ExclFile {
    path: PathBuf,
}

impl ExclFile {
    /// Create `path` exclusively. An existing lock older than `max_age` is removed first and the create is tried
    /// once more (tasks.py: 60 s). `Ok(None)` = held.
    pub fn create(path: &Path, max_age: Option<Duration>) -> Result<Option<ExclFile>, QErr> {
        for attempt in 0..2 {
            match OpenOptions::new().write(true).create_new(true).open(path) {
                Ok(_) => return Ok(Some(ExclFile { path: path.to_path_buf() })),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    let old = max_age.is_some_and(|m| {
                        std::fs::metadata(path)
                            .and_then(|md| md.modified())
                            .ok()
                            .and_then(|t| t.elapsed().ok())
                            .is_some_and(|age| age > m)
                    });
                    if attempt == 0 && old {
                        let _ = std::fs::remove_file(path);
                        continue;
                    }
                    return Ok(None);
                }
                Err(e) => return Err(e.into()),
            }
        }
        Ok(None)
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for ExclFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exclusive() -> Result<(), QErr> {
        let d = crate::fs::temp_dir("qlib-lock-")?;
        let p = d.join(".lock");
        let a = ExclFile::create(&p, None)?;
        assert!(a.is_some());
        assert!(ExclFile::create(&p, None)?.is_none());
        std::thread::sleep(Duration::from_millis(30));
        assert!(ExclFile::create(&p, Some(Duration::from_millis(1)))?.is_some());
        drop(a);
        let f = d.join("log");
        let l1 = FileLock::try_acquire(&f)?;
        assert!(l1.is_some());
        drop(l1);
        assert!(FileLock::try_acquire(&f)?.is_some());
        std::fs::remove_dir_all(&d)?;
        Ok(())
    }
}
