//! Port of plugins/q-design/setup/install.py @b1ab7b82a185 (RS-06): the q-design skills of a folder install,
//! `.claude/skills/design-<skill>/`. 4.0.0: no Python script is copied; the skills call `q design …`.

use crate::core::plug::{self, Plugin, Run};
use crate::core::{self, InstallError, Package, Res};
use qlib::args::{Args, Opt, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::{fs as qfs, out};
use std::path::Path;

pub const NAME: &str = "q-design";
const STATE: &str = ".design";
/// State folder of version 1; this installer never reads it.
const OLD_STATE: &str = ".webdesign";

static I18N: [(&str, &str); 3] = [
    ("vi", include_str!("data/design-i18n/vi.json")),
    ("en", include_str!("data/design-i18n/en.json")),
    ("ja", include_str!("data/design-i18n/ja.json")),
];

const OPTS: &[Opt] = &[
    Opt::value("target").help("the project folder (required)"),
    Opt::flag("apply").help("write; without it nothing is written"),
    Opt::flag("uninstall"),
    Opt::flag("adopt").help("take over files with the same name that the install record does not list"),
    Opt::value("rollback").help("undo the run with this backup stamp"),
    Opt::flag("list-backups"),
    Opt::value("language"),
    Opt::value("source").help("install from this Q Kit repository"),
];
const SPEC: Spec = Spec::new("q setup plugin design", OPTS, &[]);

/// `q setup plugin design …`. Exit 0 done or dry run, 1 error, 2 stopped or bad use.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let Some(target_arg) = a.value("target") else {
        return Err(QErr::usage("the following arguments are required: --target"));
    };
    let target = qfs::abspath(Path::new(target_arg));
    if !target.is_dir() {
        let s = plug::strings(&I18N, a.value("language").unwrap_or("vi"));
        out::err_line(&s.t("setup.target_missing", &[("target", target_arg)]));
        return Ok(2);
    }
    let (_, _, shown) = plug::languages(&target, None, None);
    let strings = plug::strings(&I18N, a.value("language").unwrap_or(&shown));
    if target.join(OLD_STATE).is_dir() {
        out::err_line(&strings.t("setup.old_state_dir", &[("old", OLD_STATE), ("new", STATE)]));
    }
    Ok(install(&a, target_arg, &target, &strings).unwrap_or_else(|e| plug::failed(&e, &strings)))
}

fn install(a: &Args, target_arg: &str, target: &Path, strings: &Strings) -> Res<i32> {
    let source = a.value("source");
    let known = Plugin::or_name(NAME, source);
    let mut package =
        Package { name: known.name, version: known.version, state_dir: STATE.into(), ..Package::default() };
    if let Some(code) = plug::undo(target, &package, a.flag("list-backups"), a.value("rollback"), strings)? {
        return Ok(code);
    }
    let plan = if a.flag("uninstall") {
        core::plan_uninstall(target, &package)?
    } else {
        let p = plug::plugin(NAME, source)?;
        match p.check(&p.sources(&["skills"])) {
            None => out::err_line(&strings.t("setup.manifest_missing", &[])),
            Some(bad) => {
                if let Some(first) = bad.first() {
                    let f = [("count", &*bad.len().to_string()), ("first", first)];
                    out::err_line(&strings.t("setup.manifest_mismatch", &f));
                    return Ok(2);
                }
            }
        }
        let mut skills: Vec<String> = std::fs::read_dir(p.path("skills"))?
            .flatten()
            .filter(|e| e.path().join("SKILL.md").is_file())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        skills.sort();
        package.files = plug::bin_files(source)?;
        for skill in skills {
            let folder = format!("design-{skill}");
            let (files, named) = p.skill(&skill, &folder, &format!(".claude/skills/{folder}"))?;
            if !named {
                let path = format!("skills/{skill}/SKILL.md");
                return Err(InstallError::new("setup.name_line_missing", &[("path", &path)]));
            }
            package.files.extend(files);
        }
        core::plan_install(target, &package, a.flag("adopt"))?
    };
    let r = Run {
        apply: a.flag("apply"),
        target_arg,
        word: "design",
        pending_counts: false,
        backup_key: None,
        next_key: None,
    };
    Ok(plug::run(&plan, strings, &r))
}
