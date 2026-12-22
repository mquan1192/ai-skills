//! The string tables built into `q` (rust/crates/*/src/data/**/{vi,en,ja}.json) hold the same keys and the same
//! `{fields}`. `strings.t("kb.guard.search")` returns the key itself when a table lacks it, and a text without its field
//! loses a value, so nothing else would fail. In 3.x (tools/strings_check.py) it read the keys in the Python scripts.

use crate::repo_lib::{self, Report};
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::i18n;
use qlib::pyjson::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const LANGUAGES: [&str; 3] = ["vi", "en", "ja"];

const SPEC: Spec = Spec::new(
    "qdev strings-check",
    &[
        Opt::value("root").help("repository (default: the one around the current folder)"),
        Opt::flag("quiet").short('q'),
    ],
    &[],
);

/// Every folder below `src/data/` of a crate that holds a string table.
fn folders(root: &Path) -> Vec<PathBuf> {
    let crates = root.join("rust").join("crates");
    let mut out = Vec::new();
    for name in repo_lib::list_dir(&crates) {
        qlib::fs::walk(&crates.join(name).join("src").join("data"), &mut |w| {
            if LANGUAGES.iter().any(|l| w.files.contains(&format!("{l}.json"))) {
                out.push(w.dir.to_path_buf());
            }
        });
    }
    out.sort();
    out
}

/// The keys of a table; `None` when it is not a JSON object of texts.
fn keys(path: &Path) -> Option<BTreeSet<String>> {
    let table = repo_lib::read_json(path).ok()?;
    let table = table.as_object()?;
    table.values().all(Value::is_string).then(|| table.keys().cloned().collect())
}

/// Check one folder; the number of its keys.
fn check(rep: &mut Report, folder: &Path, label: &str) -> usize {
    let (mut count, mut bad) = (0, false);
    for code in LANGUAGES {
        let path = folder.join(format!("{code}.json"));
        if !path.is_file() {
            rep.error(format!("{label}/{code}.json: missing; every text needs vi, en and ja"));
            bad = true;
        } else if let Some(k) = keys(&path) {
            count = count.max(k.len());
        } else {
            rep.error(format!("{label}/{code}.json: not a JSON object of texts"));
            bad = true;
        }
    }
    if bad {
        return count;
    }
    for (code, missing) in i18n::missing_keys(folder, &LANGUAGES) {
        for key in missing {
            rep.error(format!("{label}/{code}.json: no text for {key}"));
        }
    }
    for (code, key) in i18n::field_mismatch(folder) {
        rep.error(format!("{label}/{code}.json: {key} has other {{fields}} than vi.json"));
    }
    count
}

/// `qdev strings-check [--root <repo>] [-q]`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let root = repo_lib::repo_root(a.value("root"));
    let mut rep = Report::new("strings");
    let found = folders(&root);
    let mut count = 0;
    for folder in &found {
        let label = folder.strip_prefix(&root).map(qlib::fs::as_posix).unwrap_or_default();
        count += check(&mut rep, folder, &label);
    }
    Ok(rep.finish(a.flag("quiet"), &format!("{count} key(s) in {} folder(s)", found.len())))
}
