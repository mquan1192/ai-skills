//! `q setup plugin core`: one short block in the project's `CLAUDE.md`. It says that a Q Kit skill that fits the task
//! is opened, also after a process skill of another set, and names the ones that such a skill hides most often. Only
//! plugins that are on are named. The text comes from `templates/CLAUDE-fragment*.md` of q-core.

use crate::core::plug::{self, Plugin, Run};
use crate::core::{self, InstallError, Package, Res, Src};
use crate::flow;
use qlib::args::{Args, Opt, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::{fs as qfs, out};
use std::path::Path;

pub const NAME: &str = "q-core";
pub const STATE: &str = ".qkit";
const FILE: &str = "CLAUDE.md";
const IGNORE: &str = "backup/\npending/\n";
/// The same limit as `max_chars_per_plugin` in `tools/budget.json`, which counts only the English file.
const FRAGMENT_MAX: usize = 400;
/// Template and separator of a language; the first is the one to fall back to.
const TEXTS: [(&str, &str, &str); 3] = [
    ("vi", "templates/CLAUDE-fragment.vi.md", ", "),
    ("en", "templates/CLAUDE-fragment.md", ", "),
    ("ja", "templates/CLAUDE-fragment.ja.md", "、"),
];
/// Where the template takes the skill lines.
const SLOT: &str = "{skills}";
/// The plugin whose skills a folder install brings under other names: `q-design:web` is `design-web` there.
const DESIGN: &str = "q-design";
const DESIGN_MARK: &str = ".claude/skills/design-web/SKILL.md";

const OPTS: &[Opt] = &[
    Opt::value("target").help("the project folder (required)"),
    Opt::flag("apply").help("write; without it nothing is written"),
    Opt::value("plugins").help("plugins to name, with commas between them; without it the ones that the settings files turn on"),
    Opt::value("folder-plugins").help("the same for plugins installed as folders"),
    Opt::value("language").choices(&["auto", "vi", "en", "ja"]),
    Opt::flag("uninstall"),
    Opt::value("rollback").help("undo the run with this backup stamp"),
    Opt::flag("list-backups"),
    Opt::value("source").help("install from this Q Kit repository"),
];
const SPEC: Spec = Spec::new("q setup plugin core", OPTS, &[]);

/// `q setup plugin core …`. Exit 0 done or dry run, 1 error, 2 stopped or bad use.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let Some(target_arg) = a.value("target") else {
        return Err(QErr::usage("the following arguments are required: --target"));
    };
    let target = qfs::abspath(Path::new(target_arg));
    // the language that the installers of q-flow and q-kb wrote down, `.qkit.json` below them
    let chosen = [flow::CONFIG, "kb.config.json"].iter().find_map(|f| plug::languages(&target, Some(f), a.value("language")).1);
    let shown = qlib::config::resolve_language(chosen.as_deref(), None);
    let strings = plug::strings(&[], &shown);
    if !target.is_dir() {
        out::err_line(&strings.t("setup.target_missing", &[("target", target_arg)]));
        return Ok(2);
    }
    let language = chosen.is_some().then_some(shown.as_str());
    Ok(install(&a, target_arg, &target, language, &strings).unwrap_or_else(|e| plug::failed(&e, &strings)))
}

/// The block: the first line of the template, with the skill lines of the plugins that are on in its place. None when
/// no line is left. `folder`: plugins whose skills are folders of the project.
fn block(text: &str, between: &str, on: &[String], folder: &[String]) -> Option<String> {
    let (head, rows) = text.trim().split_once('\n')?;
    let named = |row: &str| {
        let row = row.trim().strip_prefix("- ")?;
        let (before, skill) = row.strip_suffix('`')?.split_once('`')?;
        let (plugin, name) = skill.split_once(':')?;
        if on.iter().any(|p| p == plugin) {
            return Some(row.to_owned());
        }
        folder.iter().any(|p| p == plugin).then(|| format!("{before}`{}-{name}`", plugin.trim_start_matches("q-")))
    };
    let skills: Vec<String> = rows.lines().filter_map(named).collect();
    (!skills.is_empty()).then(|| head.replace(SLOT, &skills.join(between)))
}

/// The language of the block that is there, so that a later run without a setting does not change it.
fn language_there(p: &Plugin, target: &Path) -> Option<&'static str> {
    let there = std::fs::read(target.join(FILE)).ok()?;
    let there = String::from_utf8_lossy(&there).into_owned();
    let mine = |(_, file, _): &&(&str, &str, &str)| {
        let text = qfs::read_text(&p.path(file)).unwrap_or_default();
        text.split_once(SLOT).is_some_and(|(head, _)| there.contains(head))
    };
    TEXTS.iter().find(mine).map(|t| t.0)
}

fn install(a: &Args, target_arg: &str, target: &Path, language: Option<&str>, strings: &Strings) -> Res<i32> {
    let source = a.value("source");
    let known = Plugin::or_name(NAME, source);
    let mut package = Package { name: known.name, version: known.version, state_dir: STATE.into(), ..Package::default() };
    if let Some(code) = plug::undo(target, &package, a.flag("list-backups"), a.value("rollback"), strings)? {
        return Ok(code);
    }
    let plan = if a.flag("uninstall") {
        core::plan_uninstall(target, &package)?
    } else {
        let p = plug::plugin(NAME, source)?;
        let language = language.or_else(|| language_there(&p, target)).unwrap_or(TEXTS[0].0);
        let (_, file, between) = *TEXTS.iter().find(|t| t.0 == language).unwrap_or(&TEXTS[0]);
        if p.check(&[file.to_owned()]).is_none_or(|bad| !bad.is_empty()) {
            return Err(InstallError::new("setup.guide_bad", &[("path", file)]));
        }
        let list = |k: &str| a.value(k).map(|v| v.split(',').map(|n| n.trim().to_owned()).collect::<Vec<String>>());
        let on = list("plugins").unwrap_or_else(|| plug::plugins_on(target).into_iter().collect());
        let mut folder = list("folder-plugins").unwrap_or_default();
        if target.join(DESIGN_MARK).is_file() {
            folder.push(DESIGN.to_owned());
        }
        if let Some(text) = block(&qfs::read_text(&p.path(file))?, between, &on, &folder) {
            let size = qlib::text::len(&text);
            if size > FRAGMENT_MAX {
                let f = [("path", file), ("count", &*size.to_string()), ("limit", &*FRAGMENT_MAX.to_string())];
                return Err(InstallError::new("setup.guide_long", &f));
            }
            package.files = vec![(Src::Bytes(IGNORE.as_bytes().to_vec()), format!("{STATE}/.gitignore"))];
            package.blocks = vec![(FILE.to_owned(), text)];
        } else {
            out::line(&strings.t("setup.guide_none", &[("path", FILE)]));
            if core::read_record(target, STATE)?.is_none() {
                return Ok(0);
            }
        }
        core::plan_install(target, &package, false)?
    };
    let r = Run { apply: a.flag("apply"), target_arg, word: "core", pending_counts: false, backup_key: None, next_key: None };
    Ok(plug::run(&plan, strings, &r))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The files of this repository: at most 400 characters in every language, also with every plugin on.
    #[test]
    fn the_block_fits_in_every_language() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/q-core");
        let names = |l: &[&str]| l.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        for (lang, file, between) in TEXTS {
            let text = std::fs::read_to_string(root.join(file)).unwrap();
            let full = block(&text, between, &names(&["q-code", "q-design"]), &[]).unwrap();
            assert!(full.chars().count() <= FRAGMENT_MAX, "{lang}: {}", full.chars().count());
            for skill in ["`q-code:change`", "`q-code:debug`", "`q-design:web`", "`q-design:deck`"] {
                assert!(full.contains(skill), "{lang}: {full}");
            }
            assert!(!full.contains(SLOT) && !full.contains('\n'), "{full}");
            let code = block(&text, between, &names(&["q-core", "q-code"]), &[]).unwrap();
            assert!(code.contains("`q-code:debug`") && !code.contains("design"), "{code}");
            let folder = block(&text, between, &names(&["q-code"]), &names(&["q-design"])).unwrap();
            assert!(folder.contains("`design-web`") && !folder.contains("q-design"), "{folder}");
            assert_eq!(block(&text, between, &names(&["q-write"]), &[]), None);
        }
    }
}
