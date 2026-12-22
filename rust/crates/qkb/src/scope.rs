//! Port of plugins/q-kb/scripts/kb_scope.py (RS-10).
//!
//! Remembers the KB search scope on this machine (`.qkb/local/scope.json`). A scope is a key of `project_scopes`, a
//! `<project>` or `<project>/<part>` folder below `kb_root`, or `all`. Exit code: 0 done, 1 not saved, 2 bad use or
//! unknown scope.

use qlib::err::QErr;
use qlib::i18n::{Folder, Strings};
use qlib::pyjson::{self, Map, Value};
use qlib::{config, fs, kbcfg, obj, out, text, time};
use std::collections::BTreeSet;
use std::path::Path;

const I18N: &[(&str, &str)] = &[
    ("vi", include_str!("data/i18n/vi.json")),
    ("en", include_str!("data/i18n/en.json")),
    ("ja", include_str!("data/i18n/ja.json")),
];

pub(crate) type Cfg = Map<String, Value>;

/// The texts of q-kb in the language of the project.
pub(crate) fn strings(cfg: Option<&Cfg>) -> Strings {
    let language = cfg.and_then(|c| c.get("language")).and_then(Value::as_str);
    Strings::new(vec![Folder::Embedded(I18N)], &config::resolve_language(language, None))
}

/// `str(cfg.get(key) or default)`.
pub(crate) fn setting(cfg: &Cfg, key: &str, default: &str) -> String {
    match cfg.get(key).filter(|v| pyjson::truthy(v)) {
        Some(Value::String(s)) => s.clone(),
        Some(v) => pyjson::repr(v),
        None => default.to_owned(),
    }
}

fn folders(dir: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    entries.filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().into_owned()).collect()
}

fn valid_scopes(root: &Path, cfg: &Cfg) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = kbcfg::project_scopes(Some(cfg)).into_iter().map(|(k, _)| k).collect();
    names.insert("all".to_owned());
    let kb = root.join(setting(cfg, "kb_root", "kb"));
    for project in folders(&kb) {
        names.extend(folders(&kb.join(&project)).into_iter().map(|part| format!("{project}/{part}")));
        names.insert(project);
    }
    names
}

/// `q kb scope set <scope | all> | get | clear`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let mut words = Vec::new();
    let mut rest = argv.iter().map(String::as_str);
    while let Some(w) = rest.next() {
        if w == "--root" {
            rest.next();
        } else {
            words.push(w);
        }
    }
    let root = kbcfg::project_root(argv);
    let cfg = kbcfg::load(&root);
    let s = strings(cfg.as_ref());
    let set = match words.as_slice() {
        ["set", scope] => Some(text::strip(scope).trim_matches('/')),
        ["get" | "clear", ..] => None,
        _ => return Err(QErr::usage(s.t("kb.scope.usage", &[]))),
    };
    let Some(cfg) = cfg else { return Err(QErr::usage(s.t("kb.scope.no_index", &[]))) };
    let path = kbcfg::state_path(&root, "scope.json");
    let default = setting(&cfg, "default_scope", "all");
    if let Some(scope) = set {
        let allowed = valid_scopes(&root, &cfg);
        if !allowed.contains(scope) {
            let choices = allowed.into_iter().collect::<Vec<_>>().join(", ");
            return Err(QErr::usage(s.t("kb.scope.unknown", &[("scope", scope), ("choices", &choices)])));
        }
        let set_at = time::strftime_local(&time::Clock::system(), "%Y-%m-%dT%H:%M:%S")?;
        if !kbcfg::write_json(path.as_deref(), &obj! {"scope" => scope, "set_at" => set_at}) {
            return Err(QErr::code(1, s.t("kb.scope.write_failed", &[])));
        }
        out::line(&s.t("kb.scope.saved", &[("scope", scope)]));
    } else if words.first() == Some(&"get") {
        let saved = kbcfg::saved_scope(&root);
        let origin = if saved.is_some() { "kb.scope.origin_saved" } else { "kb.scope.origin_default" };
        let scope = saved.unwrap_or(default);
        out::line(&s.t("kb.scope.current", &[("scope", &scope), ("origin", &s.t(origin, &[]))]));
    } else {
        if let Some(p) = path.filter(|p| p.is_file() && !fs::is_link(p)) {
            std::fs::remove_file(p)?;
        }
        out::line(&s.t("kb.scope.cleared", &[("scope", &default)]));
    }
    Ok(0)
}
