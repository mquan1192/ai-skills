//! What the installer core must never do to a project: lose or overwrite what the user wrote. Ported from
//! `tools/tests/test_installer_core.py`, which calls the Python functions in-process and so has no golden case.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use qlib::hash::sha256_hex;
use qlib::pyjson::{self, Value};
use qlib::time::Clock;
use qlib::{fs as qfs, i18n::Strings};
use qsetup::core::{self, Done, Op, Owned, Package, Plan, Src};
use std::collections::BTreeMap;
use std::path::PathBuf;

const RULE: &str = ".claude/rules/pk.md";
const ENGINE: &str = ".pk/engine.md";
const SETTINGS: &str = ".claude/settings.json";
const HOOK: &str = "bash \"$CLAUDE_PROJECT_DIR/.pk/run-hook.sh\" pk_hook.py";

/// A scratch project, removed at the end of the test.
struct P(PathBuf);
impl Drop for P {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn package(v: &str) -> Package {
    let group = format!("[{{\"matcher\": \"startup\", \"hooks\": [{{\"type\": \"command\", \"command\": {}}}]}}]", quoted(HOOK));
    let Value::Object(hooks) = pyjson::loads(&format!("{{\"SessionStart\": {group}}}")).unwrap() else { panic!() };
    let file = |name: &str, dest: &str| (Src::Bytes(format!("{name} {v}\n").into_bytes()), dest.to_owned());
    Package {
        name: "pk".into(),
        version: "4.0.0".into(),
        state_dir: ".pk".into(),
        files: vec![file("engine", ENGINE), file("rules", RULE)],
        hooks,
        allow: vec!["Bash(q pk:*)".into()],
        owned: ["pk_hook.py", "old_hook.py"].map(|script| Owned { script, hook: None }).to_vec(),
        blocks: vec![("CLAUDE.md".into(), format!("pk block {v}"))],
    }
}

fn quoted(s: &str) -> String {
    pyjson::dumps(&Value::from(s), pyjson::Opts::utf8())
}

impl P {
    fn new() -> P {
        P(qfs::realpath(&qfs::temp_dir("qsetup-core-").unwrap()))
    }
    fn put(&self, rel: &str, data: impl AsRef<[u8]>) {
        let path = self.0.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, data).unwrap();
    }
    fn get(&self, rel: &str) -> String {
        std::fs::read_to_string(self.0.join(rel)).unwrap_or_else(|_| panic!("missing {rel}"))
    }
    fn has(&self, rel: &str) -> bool {
        self.0.join(rel).exists()
    }
    fn crlf(&self, rel: &str) {
        self.put(rel, self.get(rel).replace("\r\n", "\n").replace('\n', "\r\n"));
    }
    fn settings(&self) -> Value {
        pyjson::loads(&self.get(SETTINGS)).unwrap()
    }
    fn commands(&self) -> Vec<String> {
        let s = self.settings();
        let groups = s["hooks"]["SessionStart"].as_array().cloned().unwrap_or_default();
        let hooks = groups.iter().flat_map(|g| g["hooks"].as_array().unwrap().clone());
        hooks.map(|h| h["command"].as_str().unwrap().to_owned()).collect()
    }
    fn plan(&self, pkg: &Package) -> Plan {
        core::plan_install(&self.0, pkg, false).unwrap()
    }
    fn install(&self, pkg: &Package) -> (Plan, String) {
        let plan = self.plan(pkg);
        let stamp = core::apply(&plan, &Clock::system()).unwrap();
        (plan, stamp)
    }
    fn uninstall(&self) -> String {
        core::apply(&core::plan_uninstall(&self.0, &package("v1")).unwrap(), &Clock::system()).unwrap()
    }
    fn rollback(&self, stamp: &str) -> Done {
        core::rollback(&self.0, &package("v1"), stamp).unwrap()
    }
    /// Every file and folder (`state` = with `.pk/`).
    fn snapshot(&self, state: bool) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        qfs::walk(&self.0, &mut |w| {
            let rel = |n: &String| qfs::as_posix(w.dir.join(n).strip_prefix(&self.0).unwrap());
            for f in w.files {
                // a link to nothing has no content
                m.insert(rel(f), std::fs::read(w.dir.join(f)).map_or("nothing".into(), |b| sha256_hex(&b)));
            }
            m.extend(w.dirs.iter().filter(|_| state).map(|d| (rel(d), "dir".to_owned())));
        });
        m.retain(|k, _| state || !k.starts_with(".pk/"));
        m
    }
    /// CLAUDE.md and settings.json as the user had them, then an install: (stamp, files before).
    fn existing() -> (P, String, BTreeMap<String, String>) {
        let p = P::new();
        p.put("CLAUDE.md", "# notes\n");
        p.put(SETTINGS, "{\"model\": \"a\"}\n");
        let before = p.snapshot(false);
        let stamp = p.install(&package("v1")).1;
        (p, stamp, before)
    }
}

fn op(plan: &Plan, dest: &str) -> Op {
    plan.files.iter().find(|f| f.dest == dest).unwrap().op
}
fn saved(done: &Done) -> Vec<&str> {
    done.iter().filter(|(o, _)| *o == "saved").map(|(_, p)| p.as_str()).collect()
}

// ---------------------------------------------------------------- user edits

#[test]
fn a_user_edited_file_is_kept_and_the_new_one_is_set_aside() {
    let p = P::new();
    p.install(&package("v1"));
    p.put(ENGINE, "engine v1 + my change\n");
    let (plan, _) = p.install(&package("v2"));
    assert_eq!(op(&plan, ENGINE), Op::KeepUser);
    assert_eq!(p.get(ENGINE), "engine v1 + my change\n");
    assert_eq!(p.get(RULE), "rules v2\n");
    assert_eq!(p.get(&format!(".pk/pending/{ENGINE}")), "engine v2\n");
    assert_eq!(op(&p.plan(&package("v2")), ENGINE), Op::KeepUser, "the next run still sees the edit");
}

#[test]
fn a_foreign_file_blocks_and_adopt_can_be_undone() {
    let p = P::new();
    p.put(ENGINE, "someone else's file\n");
    let plan = p.plan(&package("v1"));
    assert!(!plan.blocked.is_empty());
    assert!(core::apply(&plan, &Clock::system()).is_err());
    assert_eq!(p.get(ENGINE), "someone else's file\n");
    let plan = core::plan_install(&p.0, &package("v1"), true).unwrap();
    let stamp = core::apply(&plan, &Clock::system()).unwrap();
    assert_eq!(p.get(ENGINE), "engine v1\n");
    p.rollback(&stamp);
    assert_eq!(p.get(ENGINE), "someone else's file\n");
}

#[test]
fn an_edited_block_and_an_edited_orphan_are_kept() {
    let p = P::new();
    p.put("CLAUDE.md", "# notes\n");
    p.install(&package("v1"));
    p.put("CLAUDE.md", p.get("CLAUDE.md").replace("pk block v1", "pk block v1, my words"));
    p.put(RULE, "my rules\n");
    let mut next = package("v2");
    next.files.pop(); // the rule file is no longer shipped
    let (plan, _) = p.install(&next);
    assert_eq!(plan.blocks.iter().map(|b| b.op).collect::<Vec<_>>(), [Op::KeepUser]);
    assert!(p.get("CLAUDE.md").contains("my words") && p.get("CLAUDE.md").contains("# notes"));
    assert_eq!(op(&plan, RULE), Op::KeepOrphan);
    assert_eq!(p.get(RULE), "my rules\n");
}

#[test]
fn an_edited_hook_entry_is_kept_and_invalid_settings_stop() {
    let p = P::new();
    p.install(&package("v1"));
    p.put(SETTINGS, p.get(SETTINGS).replace("pk_hook.py", "pk_hook.py --my-flag"));
    p.install(&package("v2"));
    assert_eq!(p.commands(), [format!("{HOOK} --my-flag")]);
    p.put(SETTINGS, "{not json");
    assert!(core::plan_install(&p.0, &package("v2"), false).is_err());
    assert_eq!(p.get(SETTINGS), "{not json");
}

#[test]
fn crlf_is_no_edit_but_a_real_edit_with_crlf_is() {
    let p = P::new();
    p.put("CLAUDE.md", "# notes\n");
    p.install(&package("v1"));
    for rel in [ENGINE, RULE, "CLAUDE.md"] {
        p.crlf(rel); // as git with core.autocrlf=true checks the files out
    }
    assert_eq!(p.plan(&package("v1")).changes(), 0);
    let (plan, _) = p.install(&package("v2"));
    assert_eq!(op(&plan, ENGINE), Op::Update);
    assert!(plan.pending.is_empty() && p.get("CLAUDE.md").contains("pk block v2"));
    p.put(ENGINE, "engine v2 + my change\r\n");
    assert_eq!(op(&p.plan(&package("v3")), ENGINE), Op::KeepUser);
    // only text files are read that way
    assert_eq!(core::content_sha(b"a\r\nb\r\n", Some("x.md")), core::content_sha(b"a\nb\n", Some("x.md")));
    for (a, b, name) in [(&b"PNG\r\nab"[..], &b"PNG\nab"[..], "logo.png"), (b"a\r\nb", b"a\nb", "LICENSE")] {
        assert_ne!(core::content_sha(a, Some(name)), core::content_sha(b, Some(name)), "{name}");
    }
    assert_ne!(core::content_sha(b"a\0\r\n", None), core::content_sha(b"a\0\n", None));
}

/// Red proof target: without `check_unchanged` these writes go over the user's file.
#[test]
fn a_disk_changed_after_the_dry_run_stops_with_nothing_written() {
    let (p, _, _) = P::existing();
    for (rel, text) in [(ENGINE, "edited after the dry run\n"), (SETTINGS, "{\"model\": \"b\"}\n"), ("CLAUDE.md", "x\n")] {
        let (old, plan) = (p.get(rel), p.plan(&package("v2")));
        p.put(rel, text);
        let all = p.snapshot(true);
        let e = core::apply(&plan, &Clock::system()).unwrap_err();
        assert_eq!(e.key, "error.changed_since_dry_run", "{rel}");
        assert_eq!(p.snapshot(true), all, "{rel}: no backup folder either");
        p.put(rel, old);
    }
    let q = P::new();
    let plan = q.plan(&package("v1"));
    q.put(RULE, "a file written by someone else\n");
    assert_eq!(core::apply(&plan, &Clock::system()).unwrap_err().key, "error.changed_since_dry_run");
    assert_eq!(q.get(RULE), "a file written by someone else\n");
}

// ---------------------------------------------------------------- rollback

#[test]
fn rollback_keeps_a_copy_of_later_changes_and_never_replaces_it() {
    let (p, stamp, before) = P::existing();
    assert!(saved(&p.rollback(&stamp)).is_empty(), "nothing changed, nothing to keep");
    assert_eq!(p.snapshot(false), before);
    let kept = |n: &str, rel: &str| format!(".pk/backup/{stamp}/changed-after{n}/{rel}");
    for (edit, n) in [("first\n", ""), ("second\n", "-2"), ("first\n", ""), ("third\n", "-3")] {
        p.put("CLAUDE.md", edit);
        let done = p.rollback(&stamp);
        assert_eq!(saved(&done), [format!("CLAUDE.md -> {}", kept(n, "CLAUDE.md"))]);
        assert_eq!(p.get(&kept(n, "CLAUDE.md")), edit);
        let vi = core::describe_rollback(&done, &Strings::new(vec![core::strings_folder()], "vi"));
        assert!(vi.iter().any(|l| l.contains("đã giữ bản bạn sửa sau khi cài")), "{vi:?}");
    }
    assert_eq!(p.get(&kept("", "CLAUDE.md")), "first\n");
    assert_eq!(p.get(&kept("-2", "CLAUDE.md")), "second\n");
    assert_eq!(p.snapshot(false), before);
}

#[test]
fn a_copy_that_fails_stops_the_rollback_before_any_write() {
    let (p, stamp, _) = P::existing();
    p.put(SETTINGS, "{\"model\": \"mine\"}\n");
    p.put(&format!(".pk/backup/{stamp}/changed-after"), "a file where the folder must be\n");
    let all = p.snapshot(true);
    let e = core::rollback(&p.0, &package("v1"), &stamp).unwrap_err();
    assert!(e.key == "error.keep_failed" && e.english().contains(SETTINGS), "{e}");
    assert_eq!(p.snapshot(true), all);
}

/// Text outside the block that was written after the run is the user's: only the block goes back.
#[test]
fn rollback_undoes_only_the_block_of_a_file_changed_later() {
    let block = |done: &Done| done.contains(&("block", "CLAUDE.md".to_owned()));
    let (p, stamp, _) = P::existing();
    p.put("CLAUDE.md", format!("above\n{}\nmy later note\n", p.get("CLAUDE.md")));
    let done = p.rollback(&stamp);
    assert_eq!(p.get("CLAUDE.md"), "above\n# notes\n\nmy later note\n");
    assert!(block(&done) && saved(&done).is_empty(), "{done:?}");
    // the text inside the block was changed too: a copy is kept
    let (p, stamp, _) = P::existing();
    let later = p.get("CLAUDE.md").replace("pk block v1", "my block") + "note\n";
    p.put("CLAUDE.md", &later);
    let copy = format!(".pk/backup/{stamp}/changed-after/CLAUDE.md");
    assert_eq!(saved(&p.rollback(&stamp)), [format!("CLAUDE.md -> {copy}")]);
    assert_eq!((p.get("CLAUDE.md").as_str(), p.get(&copy)), ("# notes\n\nnote\n", later));
    // the user took the block out and wrote something else
    let (p, stamp, _) = P::existing();
    p.put("CLAUDE.md", "all new\n");
    assert!(block(&p.rollback(&stamp)));
    assert_eq!(p.get("CLAUDE.md"), "all new\n");
    // the install made the file: the note stays without the block, an empty file goes away
    for (note, left) in [("note\n", Some("note\n")), ("\n\n", None)] {
        let p = P::new();
        let stamp = p.install(&package("v1")).1;
        p.put("CLAUDE.md", p.get("CLAUDE.md") + note);
        p.rollback(&stamp);
        assert_eq!(p.has("CLAUDE.md").then(|| p.get("CLAUDE.md")).as_deref(), left);
    }
}

#[test]
fn rollback_of_an_update_or_an_uninstall_puts_the_old_block_back() {
    let (p, _, _) = P::existing();
    let v1 = p.get("CLAUDE.md");
    let stamp = p.install(&package("v2")).1;
    p.put("CLAUDE.md", p.get("CLAUDE.md") + "note\n");
    p.rollback(&stamp);
    assert_eq!(p.get("CLAUDE.md"), format!("{v1}note\n"));
    let stamp = p.uninstall();
    p.put("CLAUDE.md", p.get("CLAUDE.md") + "more\n");
    p.rollback(&stamp);
    let text = p.get("CLAUDE.md");
    assert!(text.contains("pk block v1") && text.contains("note\n") && text.contains("more\n"), "{text}");
}

/// A block without its end marker cannot be taken out: the whole file goes back, the later text is kept as a copy.
#[test]
fn rollback_of_a_broken_block_falls_back_to_the_whole_file() {
    let (p, stamp, before) = P::existing();
    let later = p.get("CLAUDE.md").replace("<!-- END qkit:", "<!-- end ") + "note\n";
    p.put("CLAUDE.md", &later);
    assert_eq!(saved(&p.rollback(&stamp)).len(), 1);
    assert_eq!(p.snapshot(false), before);
    assert_eq!(p.get(&format!(".pk/backup/{stamp}/changed-after/CLAUDE.md")), later);
}

#[test]
fn rollback_when_the_user_deleted_or_changed_files_of_the_install() {
    let (p, stamp, _) = P::existing();
    std::fs::remove_file(p.0.join("CLAUDE.md")).unwrap(); // had one before: comes back
    std::fs::remove_file(p.0.join(ENGINE)).unwrap(); // the install made it: stays away
    p.put(RULE, "my rule\n"); // the install made it, the user changed it: stays
    let done = p.rollback(&stamp);
    assert!(saved(&done).is_empty() && done.contains(&("kept", RULE.to_owned())), "{done:?}");
    assert_eq!((p.get("CLAUDE.md").as_str(), p.get(RULE).as_str()), ("# notes\n", "my rule\n"));
    assert!(!p.has(ENGINE));
    assert!(core::rollback(&p.0, &package("v1"), "../../x").is_err());
}

#[test]
fn an_uninstall_can_be_undone_and_keeps_a_file_made_again() {
    let p = P::new();
    p.install(&package("v1"));
    let installed = p.snapshot(false);
    let stamp = p.uninstall();
    assert!(!p.has(ENGINE) && !p.has("CLAUDE.md"), "only the block was in CLAUDE.md");
    p.put(RULE, "made again\n");
    p.rollback(&stamp);
    assert_eq!(p.snapshot(false), installed);
    assert_eq!(p.get(&format!(".pk/backup/{stamp}/changed-after/{RULE}")), "made again\n");
}

// ---------------------------------------------------------------- uninstall

#[test]
fn uninstall_gives_claude_md_back() {
    for (before, tail) in [("# notes\n\nkept\n", ""), ("# notes\n\nkept\n\n", ""), ("# notes\nkept", ""), ("# notes\n", "\ntail\n")] {
        let p = P::new();
        p.put("CLAUDE.md", before);
        p.install(&package("v1"));
        p.put("CLAUDE.md", p.get("CLAUDE.md") + tail);
        p.uninstall();
        let end = if before.ends_with('\n') { "" } else { "\n" };
        assert_eq!(p.get("CLAUDE.md"), format!("{before}{end}{tail}"), "{before:?}");
    }
    let p = P::new();
    p.put("CLAUDE.md", "");
    p.install(&package("v1"));
    p.uninstall();
    assert!(p.has("CLAUDE.md"), "the user had the file: it stays, empty");
}

#[test]
fn uninstall_takes_only_its_own_settings_and_files() {
    let p = P::new();
    let own = "{\"permissions\": {\"allow\": [\"Bash(ls)\", \"Bash(q pk:*)\"], \"deny\": [\"Read(.env)\"]}, \"hooks\": \
               {\"SessionStart\": [{\"matcher\": \"startup\", \"hooks\": [{\"type\": \"command\", \"command\": \"echo mine\"}]}]}}";
    p.put(SETTINGS, own);
    p.put(RULE, "rules v1\n"); // the user already had the same file
    p.install(&package("v1"));
    assert_eq!(p.commands().len(), 2);
    p.uninstall();
    assert_eq!(p.settings(), pyjson::loads(own).unwrap());
    assert_eq!(p.get(RULE), "rules v1\n");
    assert!(!p.has(ENGINE));
    let p = P::new();
    p.put(SETTINGS, "{\"model\": \"a\"}");
    p.install(&package("v1"));
    p.uninstall();
    assert_eq!(p.settings(), pyjson::loads("{\"model\": \"a\"}").unwrap(), "nothing of the install is left");
}

/// The block takes the line ending of the file, and a byte order mark stays: also through update, undo and uninstall.
#[test]
fn a_block_keeps_the_form_of_the_file() {
    let bom = "\u{feff}";
    for own in [
        "# mine\r\n\r\nline\r\n".to_owned(),
        format!("{bom}# mine\r\nline\r\n"),
        format!("{bom}# mine\n"),
        "# mine\n".into(),
        "one line".into(),
        bom.into(),
        String::new(),
    ] {
        let p = P::new();
        p.put("CLAUDE.md", &own);
        let stamp = p.install(&package("v1")).1;
        let text = p.get("CLAUDE.md");
        assert!(text.starts_with(&own) && text.contains("pk block v1"), "{own:?} {text:?}");
        let crlf = own.contains("\r\n");
        assert_eq!(text.matches("\r\n").count(), if crlf { text.matches('\n').count() } else { 0 }, "{text:?}");
        assert_eq!(p.plan(&package("v1")).changes(), 0, "{own:?}");
        p.rollback(&stamp);
        assert_eq!(p.get("CLAUDE.md"), own);
        p.install(&package("v1"));
        let stamp = p.install(&package("v2")).1;
        assert_eq!(p.get("CLAUDE.md"), text.replace("block v1", "block v2"));
        p.put("CLAUDE.md", &(p.get("CLAUDE.md") + "later"));
        p.rollback(&stamp);
        assert_eq!(p.get("CLAUDE.md"), text.clone() + "later");
        p.put("CLAUDE.md", &text);
        p.uninstall();
        let end = if own == "one line" { "\n" } else { "" };
        assert_eq!(p.get("CLAUDE.md"), own.clone() + end);
    }
}

#[test]
fn a_folder_in_the_place_of_the_block_file_stops_the_plan() {
    let p = P::new();
    p.put("CLAUDE.md/notes.md", "x\n");
    let e = core::plan_install(&p.0, &package("v1"), false).err().unwrap();
    assert_eq!(e.key, "error.block_folder");
}

// ---------------------------------------------------------------- links and permission bits (Unix)

#[cfg(unix)]
mod unix {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};

    fn mode(p: &P, rel: &str) -> u32 {
        p.0.join(rel).metadata().unwrap().permissions().mode() & 0o777
    }
    fn chmod(p: &P, rel: &str, mode: u32) {
        std::fs::set_permissions(p.0.join(rel), std::fs::Permissions::from_mode(mode)).unwrap();
    }
    fn link(p: &P, rel: &str) -> String {
        std::fs::read_link(p.0.join(rel)).map(|t| t.to_string_lossy().into_owned()).unwrap_or_default()
    }

    #[test]
    fn a_link_stays_and_its_target_is_written() {
        let p = P::new();
        p.put("docs/A.md", "# notes\n");
        symlink("docs/A.md", p.0.join("CLAUDE.md")).unwrap();
        chmod(&p, "docs/A.md", 0o640);
        let before = p.snapshot(false);
        let stamp = p.install(&package("v1")).1;
        assert_eq!(link(&p, "CLAUDE.md"), "docs/A.md");
        assert!(p.get("docs/A.md").contains("pk block v1"));
        assert_eq!(mode(&p, "docs/A.md"), 0o640);
        assert_eq!(p.plan(&package("v1")).changes(), 0);
        p.rollback(&stamp);
        assert_eq!((link(&p, "CLAUDE.md").as_str(), p.snapshot(false)), ("docs/A.md", before.clone()));
        p.install(&package("v1"));
        p.uninstall();
        assert_eq!((link(&p, "CLAUDE.md").as_str(), p.get("docs/A.md").as_str()), ("docs/A.md", "# notes\n"));
    }

    #[test]
    fn a_removed_link_comes_back_with_the_undo() {
        let p = P::new();
        p.install(&package("v1"));
        // moved and linked by the user after the install
        std::fs::rename(p.0.join(RULE), p.0.join("rule.md")).unwrap();
        std::fs::rename(p.0.join("CLAUDE.md"), p.0.join("notes.md")).unwrap();
        symlink("../../rule.md", p.0.join(RULE)).unwrap();
        symlink("notes.md", p.0.join("CLAUDE.md")).unwrap();
        let before = p.snapshot(false);
        let stamp = p.uninstall();
        assert!(p.0.join(RULE).symlink_metadata().is_err() && p.has("rule.md"));
        assert_eq!((link(&p, "CLAUDE.md").as_str(), p.get("notes.md").trim()), ("notes.md", ""));
        p.rollback(&stamp);
        assert_eq!(link(&p, RULE), "../../rule.md");
        assert_eq!(link(&p, "CLAUDE.md"), "notes.md");
        assert_eq!(p.snapshot(false), before);
    }

    #[test]
    fn permission_bits_survive_install_uninstall_and_undo() {
        let p = P::new();
        p.put(SETTINGS, "{\"model\": \"a\"}\n");
        chmod(&p, SETTINGS, 0o600);
        let stamp = p.install(&package("v1")).1;
        assert_eq!(mode(&p, SETTINGS), 0o600);
        assert_eq!(mode(&p, &format!(".pk/backup/{stamp}/files/{SETTINGS}")), 0o600, "the copy is not more open");
        p.rollback(&stamp);
        assert_eq!((mode(&p, SETTINGS), p.get(SETTINGS).as_str()), (0o600, "{\"model\": \"a\"}\n"));
        // a file that the run deletes
        p.install(&package("v1"));
        chmod(&p, RULE, 0o640);
        let stamp = p.uninstall();
        assert!(!p.has(RULE));
        p.rollback(&stamp);
        assert_eq!((mode(&p, RULE), mode(&p, SETTINGS)), (0o640, 0o600));
        // new files follow the umask as before
        assert_ne!(mode(&p, ENGINE), 0o600);
    }

    /// Outside the project, without a target, or two written paths that are one file: nothing is written.
    #[test]
    fn a_link_that_cannot_be_followed_is_refused() {
        let out = P::new();
        out.put("theirs.md", "theirs\n");
        let agents = Package { files: vec![(Src::Bytes(b"agents\n".to_vec()), "AGENTS.md".into())], ..package("v1") };
        for (to, pkg, key) in [
            (out.0.join("theirs.md"), package("v1"), "error.outside"),
            (out.0.join("nothing.md"), package("v1"), "error.link_broken"),
            (PathBuf::from("nothing.md"), package("v1"), "error.link_broken"),
            (PathBuf::from("AGENTS.md"), agents, "error.same_file"),
        ] {
            let p = P::new();
            p.put("AGENTS.md", "mine\n");
            symlink(&to, p.0.join("CLAUDE.md")).unwrap();
            let before = p.snapshot(true);
            let e = core::plan_install(&p.0, &pkg, true).err().unwrap_or_else(|| panic!("{key}"));
            assert_eq!(e.key, key, "{to:?}");
            assert_eq!((p.snapshot(true), out.get("theirs.md").as_str()), (before, "theirs\n"));
            assert_eq!(link(&p, "CLAUDE.md"), to.to_string_lossy());
        }
    }
}
