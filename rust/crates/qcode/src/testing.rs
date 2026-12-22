//! A temporary project folder for the unit tests of this crate.

use std::path::{Path, PathBuf};

pub struct Lab(PathBuf);

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Lab {
    pub fn new(files: &[(&str, &str)]) -> Lab {
        let lab = Lab(qlib::fs::temp_dir("qcode-").unwrap());
        files.iter().for_each(|(rel, s)| lab.write(rel, s));
        lab
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn text(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }

    pub fn write(&self, rel: &str, s: &str) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, s).unwrap();
    }
}

/// `qlib::out::capture`, one test at a time: its buffers belong to the process, the tests run in threads.
pub fn capture<F: FnOnce() -> i32>(f: F) -> (String, String, i32) {
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    qlib::out::capture(f)
}
