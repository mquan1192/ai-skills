//! Port of plugins/q-kb/engine/scripts/ops.py @42d37983e4fc (RS-09).
//!
//! Maintenance helpers: writer lock, copy of the index, history pruning after a backup.

use crate::core::{KErr, Res, Store, int, json_text, now, owned, relative, safe_path};
use qlib::time::{Clock, isoformat_sep, parse_at};
use qlib::obj;
use qlib::pyjson::Value;
use rusqlite::{Connection, params};
use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub const LOCK: &str = ".qkb/cache/writer.lock";
/// A lock older than this is left by a writer that crashed.
const STALE: Duration = Duration::from_secs(600);

/// `os.open(path, O_CREAT | O_EXCL | O_WRONLY, 0o600)`.
fn create_new(path: &Path) -> std::io::Result<File> {
    let mut o = OpenOptions::new();
    o.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut o, 0o600);
    o.open(path)
}

/// Seconds since the last change of a file; a time in the future counts as 0.
fn age(path: &Path) -> std::io::Result<Duration> {
    let at = std::fs::metadata(path)?.modified()?;
    Ok(SystemTime::now().duration_since(at).unwrap_or_default())
}

/// Pause before the next look at a lock file that is busy.
const BUSY_WAIT: Duration = Duration::from_millis(20);

/// On Windows a file that another process is opening or deleting at this moment refuses access: "access denied" (5),
/// "sharing violation" (32) or "lock violation" (33). It passes by itself.
fn busy(e: &std::io::Error) -> bool {
    e.kind() == ErrorKind::PermissionDenied || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}

/// One writer at a time (build, update, migrate, semantic writes, maintain). The lock file holds the process ID and time;
/// it is removed when the value is dropped.
#[derive(Debug)]
pub struct WriterLock {
    path: PathBuf,
    /// The lock of a crashed writer was removed first.
    pub took_over: bool,
}

impl WriterLock {
    pub fn take(root: &Path) -> Res<WriterLock> {
        WriterLock::take_after(root, STALE)
    }

    /// `take` with another age for a lock left by a crash.
    pub fn take_after(root: &Path, stale: Duration) -> Res<WriterLock> {
        let path = safe_path(root, LOCK)?;
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let mut took_over = false;
        for _ in 0..5 {
            // A few rounds: a take-over or a release may happen between two steps.
            match create_new(&path) {
                Ok(mut file) => {
                    let lock = WriterLock { path, took_over };
                    let pid = std::process::id();
                    file.write_all(json_text(&obj! {"pid" => pid, "at" => now()}).as_bytes())?;
                    return Ok(lock);
                }
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
                Err(e) if busy(&e) => {
                    std::thread::sleep(BUSY_WAIT);
                    continue;
                }
                Err(e) => return Err(e.into()),
            }
            let age = match age(&path) {
                Ok(a) => a,
                Err(e) if e.kind() == ErrorKind::NotFound => continue, // released meanwhile
                Err(e) if busy(&e) => {
                    std::thread::sleep(BUSY_WAIT);
                    continue;
                }
                Err(e) => return Err(e.into()),
            };
            if age < stale {
                let secs = age.as_secs();
                return Err(KErr::q(format!("Another writer is running (lock {LOCK}, {secs} s old); retry when it ends")));
            }
            // The stale lock is gone after this: race on the exclusive creation again; exactly one process wins.
            match take_over(&path, stale)? {
                Some(removed) => took_over |= removed,
                None => return Err(KErr::q(format!("Another writer is taking over a stale lock ({LOCK}); retry when it ends"))),
            }
        }
        Err(KErr::q(format!("Writer lock {LOCK} is in use; retry when the other writer ends")))
    }
}

impl Drop for WriterLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Remove a stale lock under a second exclusive guard file; `None` = another process holds the guard. Only the holder of
/// the guard checks the lock again and removes it if it is still stale, so a process that saw the stale lock earlier can
/// never remove the fresh lock of the winner. A guard left by a crash is removed once it is itself stale.
fn take_over(lock: &Path, stale: Duration) -> Res<Option<bool>> {
    let guard = lock.with_file_name("writer.lock.takeover");
    if let Err(e) = create_new(&guard) {
        if e.kind() != ErrorKind::AlreadyExists && !busy(&e) {
            return Err(e.into());
        }
        if age(&guard).is_ok_and(|a| a > stale) {
            let _ = std::fs::remove_file(&guard);
        }
        return Ok(None);
    }
    let removed = match age(lock) {
        Ok(a) if a >= stale => std::fs::remove_file(lock).map(|()| true),
        Ok(_) => Ok(false),
        Err(e) => Err(e),
    };
    let _ = std::fs::remove_file(&guard);
    match removed {
        Ok(r) => Ok(Some(r)),
        Err(e) if e.kind() == ErrorKind::NotFound || busy(&e) => Ok(Some(false)), // the caller looks again
        Err(e) => Err(e.into()),
    }
}

/// `now()` as part of a file name.
pub fn stamp() -> String {
    now().replace(':', "").replace('+', "_")
}

/// A consistent copy of an index in a new file.
pub fn copy_index(db: &Connection, to: &Path) -> Res<()> {
    if let Some(folder) = to.parent() {
        std::fs::create_dir_all(folder)?;
    }
    create_new(to)?;
    db.execute("VACUUM INTO ?", params![to.to_string_lossy()])?;
    Ok(())
}

/// Delete history rows older than N days, only after a backup newer than every row to delete.
pub fn prune_history(store: &Store, days: u64, apply: bool) -> Res<Value> {
    let too_old = || KErr::Other("OverflowError", "date value out of range".into());
    let back = days.checked_mul(86_400).map(Duration::from_secs).ok_or_else(too_old)?;
    let at = Clock::system().time() - back.as_secs_f64();
    if at < 0.0 {
        return Err(too_old());
    }
    let cutoff = Clock::system().now_utc() - back;
    let cutoff = isoformat_sep(&cutoff.naive_utc(), Some(*cutoff.fixed_offset().offset()), 'T');
    let row = store.row("SELECT count(*) AS n, max(at) AS newest FROM history WHERE at < ?", params![cutoff])?.unwrap_or_default();
    let count = int(&row, "n").unwrap_or(0);
    let nothing = "Nothing to prune";
    if count == 0 {
        return Ok(obj! {"rows" => 0, "older_than" => cutoff, "dry_run" => !apply, "backup" => Value::Null, "note" => nothing});
    }
    let newest = parse_at(&owned(&row, "newest")).map_or(f64::MAX, |t| t.timestamp());
    let folder = safe_path(&store.root, ".qkb/backups")?;
    let mut fresh: Vec<(f64, PathBuf)> = Vec::new();
    for item in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
        let name = item.file_name().to_string_lossy().into_owned();
        let Ok(meta) = std::fs::metadata(item.path()) else { continue };
        if !meta.is_file() || !name.starts_with("index-") || !name.ends_with(".sqlite3") {
            continue;
        }
        let at = crate::retrieval::mtime_ns(&meta) as f64 / 1e9;
        if at > newest {
            fresh.push((at, item.path()));
        }
    }
    let Some((_, backup)) = fresh.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)) else {
        return Err(KErr::q("Run backup first: no backup in .qkb/backups is newer than the history rows to prune"));
    };
    if apply {
        store.tx(|| store.run("DELETE FROM history WHERE at < ?", params![cutoff]))?;
    }
    let note = if apply {
        "History rows deleted; restore them from the backup if needed"
    } else {
        "Dry run; add --apply to delete"
    };
    Ok(obj! {"rows" => count, "older_than" => cutoff, "dry_run" => !apply, "backup" => relative(&backup, &store.root),
             "note" => note})
}
