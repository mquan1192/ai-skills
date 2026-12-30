//! `qdev scan-terms`: the cases of tools/tests/test_scan_terms_git.py, test_scan_terms_fix.py and the scan cases of
//! test_tools.py, and the places where the Rust command is stricter. Samples that a pattern would find are built from
//! pieces, so that this file itself is clean.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use qlib::zipx::{Member, to_bytes};
use std::path::{Path, PathBuf};
use std::process::Command;

const WORD: &str = "orderzeta";
const TERMS: &str = "# test words\norderzeta\n=inv42\n";

struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(qlib::fs::temp_dir("qdev-scan-").unwrap())
    }
    fn put(&self, rel: &str, data: impl AsRef<[u8]>) -> String {
        let p = self.0.join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, data).unwrap();
        p.to_str().unwrap().to_owned()
    }
    fn at(&self, rel: &str) -> String {
        self.0.join(rel).to_str().unwrap().to_owned()
    }
    fn terms(&self) -> String {
        self.put("terms.txt", TERMS)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn clean_env(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS.iter().chain(&["AI_SKILLS_TERMS", "AI_SKILLS_ALLOW"]) {
        c.env_remove(k);
    }
    c.env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" });
    for who in ["AUTHOR", "COMMITTER"] {
        c.env(format!("GIT_{who}_NAME"), "Test Author").env(format!("GIT_{who}_EMAIL"), "test-author");
    }
    c
}

/// (exit code, stdout + stderr)
fn scan(args: &[&str]) -> (i32, String) {
    let mut c = Command::new(env!("CARGO_BIN_EXE_qdev"));
    let o = clean_env(c.arg("scan-terms").args(args)).output().unwrap();
    let text = [o.stdout, o.stderr].concat();
    (o.status.code().unwrap(), String::from_utf8(text).unwrap())
}

fn git(repo: &str, args: &[&str]) -> String {
    let o = clean_env(Command::new("git").args(["-C", repo]).args(args)).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8(o.stdout).unwrap().trim().to_owned()
}

fn repo(t: &Tmp) -> String {
    let r = t.at("work");
    std::fs::create_dir_all(&r).unwrap();
    git(&r, &["init", "-q", "-b", "main"]);
    r
}

fn commit(t: &Tmp, repo: &str, rel: &str, data: impl AsRef<[u8]>, extra: &[&str]) {
    t.put(&format!("work/{rel}"), data);
    git(repo, &["add", "-f", "--", rel]);
    let message: &[&str] = if extra.contains(&"-m") { &[] } else { &["-m", "add file"] };
    git(repo, &[&["commit", "-q", "--no-verify"], message, extra].concat());
}

fn no_word(out: &str) {
    assert!(!out.to_lowercase().contains(WORD) && !out.to_lowercase().contains("inv42"), "{out}");
}

fn has(out: &str, re: &str) {
    assert!(qlib::re::Re::new(re, qlib::re::flags::M).unwrap().is_match(out), "{re} not in:\n{out}");
}

fn zip(members: &[(&str, &[u8])]) -> Vec<u8> {
    let list: Vec<Member> = members
        .iter()
        .map(|(n, d)| Member { name: (*n).into(), data: d.to_vec(), deflate: true, mode: None })
        .collect();
    to_bytes(&list).unwrap()
}

fn utf16(s: &str, bom: bool) -> Vec<u8> {
    let bom = if bom { "\u{feff}" } else { "" };
    format!("{bom}{s}").encode_utf16().flat_map(u16::to_le_bytes).collect()
}

// ---- git history ----

#[test]
fn history_finds_old_content_messages_authors_names_and_tags() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, "orders.md", "Orders ship in two days.\n", &[]);
    let (code, out) = scan(&["--git", &r, "--terms", &terms]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("0 hit(s)"));

    commit(&t, &r, "notes.md", "line one\nThe orderzeta stock list\n", &[]);
    git(&r, &["rm", "-q", "notes.md"]);
    let author = ["-m", "fix\n\nsee Orderzeta ticket", "--author", "Inv42 Person <someone>"];
    commit(&t, &r, "docs/orderzeta-plan.md", "plain\n", &author);
    git(&r, &["branch", "feature/orderzeta"]);
    git(&r, &["tag", "-a", "v1", "-m", "release for inv42"]);
    let (code, out) = scan(&["--git", &r, "--terms", &terms]);
    assert_eq!(code, 1, "{out}");
    has(&out, r"^blob [0-9a-f]{12} notes\.md:2: term#1$");
    has(&out, r"^commit [0-9a-f]{12} message:3: term#1$");
    has(&out, r"^commit [0-9a-f]{12} author:0: term#2 \[name\]$");
    has(&out, r"^tag [0-9a-f]{12} message:\d+: term#2$");
    assert!(out.contains("ref refs/heads/feature/term#1:0: term#1 [name]"), "{out}");
    assert!(out.contains("path docs/term#1-plan.md:0: term#1 [name]"), "{out}");
    no_word(&out);
    let (code, out) = scan(&["--git", &r, "--terms", &terms, "--show-terms"]);
    assert_eq!(code, 1);
    assert!(out.contains(WORD));
}

#[test]
fn trailer_address_is_not_a_hit() {
    let t = Tmp::new();
    let r = repo(&t);
    let message = format!("feat: add\n\nCo-Authored-By: Bot <bot{}example.com>", '@');
    commit(&t, &r, "a.md", "plain\n", &["-m", &message]);
    let (code, out) = scan(&["--git", &r, "--terms", &t.terms()]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn rev_range_and_tag_under_another_name() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, "old.md", "orderzeta\n", &[]);
    git(&r, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    commit(&t, &r, "new.md", "clean\n", &[]);
    let range = ["--rev=HEAD", "--rev=--not", "--rev=--remotes=origin", "--ref=refs/heads/main"];
    let (code, out) = scan(&[&["--git", &r, "--terms", &terms], &range[..]].concat());
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 commits"));
    assert_eq!(scan(&["--git", &r, "--terms", &terms]).0, 1);

    git(&r, &["tag", "-a", "mytag", "-m", "build for orderzeta"]);
    let (code, out) = scan(&["--git", &r, "--terms", &terms, "--rev=mytag", "--rev=^HEAD", "--ref=refs/tags/v2.0.0"]);
    assert_eq!(code, 1, "{out}");
    has(&out, r"tag [0-9a-f]{12} message:\d+: term#1");
    assert!(out.contains("1 tags"));
    no_word(&out);
}

#[test]
fn blob_that_only_a_tag_points_to() {
    // the Python skips it: rev-list gives such a blob no path
    let t = Tmp::new();
    let r = repo(&t);
    commit(&t, &r, "a.md", "plain\n", &[]);
    let file = t.put("loose.txt", "an orderzeta line\n");
    let id = git(&r, &["hash-object", "-w", &file]);
    git(&r, &["tag", "note", &id]);
    let (code, out) = scan(&["--git", &r, "--terms", &t.terms()]);
    assert_eq!(code, 1, "{out}");
    has(&out, r"^blob [0-9a-f]{12} :1: term#1$");
}

#[test]
fn many_objects_are_all_read() {
    // more than one batch of git cat-file, and one object bigger than a pipe
    let t = Tmp::new();
    let r = repo(&t);
    for i in 0..200 {
        t.put(&format!("work/f{i:03}.txt"), format!("file {i}\n{}\n", if i % 50 == 49 { WORD } else { "x" }));
    }
    t.put("work/z-big.txt", format!("{}{WORD}\n", "line\n".repeat(200_000)));
    git(&r, &["add", "-A"]);
    let (code, staged) = scan(&["--git-staged", &r, "--terms", &t.terms()]);
    assert_eq!(code, 1);
    assert!(staged.contains("z-big.txt:200001: term#1") && staged.contains("5 hit(s) in 5 place(s)"), "{staged}");
    git(&r, &["commit", "-q", "--no-verify", "-m", "all"]);
    let (_, out) = scan(&["--git", &r, "--terms", &t.terms()]);
    assert!(out.contains("5 hit(s) in 5 place(s)") && out.contains("201 blobs"), "{out}");
}

#[test]
fn allow_list_and_receipt() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, "README.md", "install orderzeta\n", &[]);
    let allow = t.put("allow.txt", "term#1\tREADME*.md\tproduct name in the install command\n");
    let (code, out) = scan(&["--git", &r, "--terms", &terms, "--allow", &allow]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("1 accepted"));
    t.put("allow.txt", "term#1\tREADME*.md\n");
    assert_eq!(scan(&["--git", &r, "--terms", &terms, "--allow", &allow]).0, 2);
    assert_eq!(scan(&["--git", &r, "--terms", &terms, "--allow", &t.at("none")]).0, 2);

    let receipt = t.at("out/history-scan.json");
    assert_eq!(scan(&["--git", &r, "--terms", &terms, "--receipt", &receipt]).0, 1);
    let text = std::fs::read_to_string(&receipt).unwrap();
    no_word(&text);
    let v = qlib::pyjson::loads(&text).unwrap();
    assert_eq!((v["result"].as_str(), v["mode"].as_str()), (Some("FAIL"), Some("git")));
    assert_eq!((v["terms"].as_i64(), v["commits"].as_i64()), (Some(2), Some(1)));
    assert_eq!(v["head"].as_str().map(str::len), Some(40));
    let inside = t.at("work/scan.json");
    assert_eq!(scan(&["--git", &r, "--terms", &terms, "--receipt", &inside]).0, 2);
    assert!(!Path::new(&inside).exists());
}

#[test]
fn git_refusals() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, "a.md", "plain\n", &[]);
    let (code, out) = scan(&["--git", &r, "--terms", &terms, "--rev=orderzeta-branch"]);
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("failed"));
    no_word(&out);
    let inside = t.put("work/words.txt", "orderzeta\n");
    for mode in ["--git", "--git-staged"] {
        let (code, out) = scan(&[mode, &r, "--terms", &inside]);
        assert_eq!(code, 2, "{out}");
        assert!(out.contains("term list is inside the repository"));
        assert_eq!(scan(&[mode, &t.at("."), "--terms", &terms]).0, 2, "not a repository");
    }
}

#[test]
fn a_missing_object_is_an_error() {
    let t = Tmp::new();
    let r = repo(&t);
    commit(&t, &r, "a.md", "plain text\n", &[]);
    let id = git(&r, &["rev-parse", "HEAD:a.md"]);
    let object = PathBuf::from(&r).join(".git/objects").join(&id[..2]).join(&id[2..]);
    let mut perms = std::fs::metadata(&object).unwrap().permissions();
    #[allow(clippy::permissions_set_readonly_false)]
    perms.set_readonly(false);
    std::fs::set_permissions(&object, perms).unwrap();
    std::fs::remove_file(&object).unwrap();
    for mode in ["--git", "--git-staged"] {
        t.put("work/b.md", "x\n");
        git(&r, &["add", "b.md"]);
        git(&r, &["update-index", "--add", "--cacheinfo", &format!("100644,{id},c.md")]);
        let (code, out) = scan(&[mode, &r, "--terms", &t.terms()]);
        assert_eq!(code, 2, "{mode}: {out}");
    }
}

// ---- staged files ----

#[test]
fn staged_reads_the_index() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, "base.md", "plain\n", &[]);
    t.put("work/staged.md", "one orderzeta\n");
    t.put("work/loose.md", "inv42\n");
    git(&r, &["add", "staged.md"]);
    t.put("work/staged.md", "clean now\n");
    let (code, out) = scan(&["--git-staged", &r, "--terms", &terms]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("staged.md:1: term#1") && !out.contains("loose.md"), "{out}");
    no_word(&out);
    // from a sub-folder the Python scans nothing of this and passes
    std::fs::create_dir_all(t.at("work/sub")).unwrap();
    assert_eq!(scan(&["--git-staged", &t.at("work/sub"), "--terms", &terms]).0, 1);
}

#[test]
fn staged_content_forms() {
    let png = [&b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR"[..], &[0; 40], b"tEXtComment\0made by orderzeta\0\x01"].concat();
    let wide: String = "ORDERZETA".chars().filter_map(|c| char::from_u32(c as u32 + 0xFEE0)).collect();
    for (name, data, want) in [
        ("notes.txt", utf16("plain\r\nthe orderzeta list\r\n", true), "notes.txt:2: term#1"),
        ("out.log", utf16("plain\nthe orderzeta list\n", false), "out.log:2: term#1"),
        ("logo.png", png, "logo.png:0: term#1"),
        ("a.md", format!("made by {wide} team\n").into_bytes(), "a.md:1: term#1"),
        ("crlf.md", b"one\r\ntwo\rorderzeta\r\n".to_vec(), "crlf.md:3: term#1"),
        ("bad.md", b"\xff\xfeorderzeta".to_vec(), "0 hit(s)"),
        ("late.md", [&b"y"[..].repeat(8200), &b"\0orderzeta"[..]].concat(), "late.md:1: term#1"),
    ] {
        let t = Tmp::new();
        let r = repo(&t);
        t.put(&format!("work/{name}"), data);
        git(&r, &["add", name]);
        let (code, out) = scan(&["--git-staged", &r, "--terms", &t.terms()]);
        assert_eq!(code, i32::from(want.contains("term")), "{out}");
        assert!(out.contains(want), "{out}");
        no_word(&out);
        if name == "logo.png" {
            assert!(out.contains("binary: logo.png: raw bytes scanned") && out.contains("1 binary"), "{out}");
        }
    }
    let t = Tmp::new();
    let r = repo(&t);
    t.put("work/data.bin", (0..=255).collect::<Vec<u8>>().repeat(4));
    git(&r, &["add", "data.bin"]);
    let (code, out) = scan(&["--git-staged", &r, "--terms", &t.terms()]);
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("binary: data.bin"), "{out}");
}

#[test]
fn staged_type_change_and_submodule() {
    let t = Tmp::new();
    let r = repo(&t);
    let id = |name: &str, data: &str| git(&r, &["hash-object", "-w", &t.put(name, data)]);
    let link = id("l", "elsewhere.md");
    git(&r, &["update-index", "--add", "--cacheinfo", &format!("120000,{link},link.md")]);
    git(&r, &["commit", "-q", "--no-verify", "-m", "add link"]);
    let file = id("f", "now a file with orderzeta\n");
    git(&r, &["update-index", "--cacheinfo", &format!("100644,{file},link.md")]);
    let head = git(&r, &["rev-parse", "HEAD"]);
    git(&r, &["update-index", "--add", "--cacheinfo", &format!("160000,{},inv42", "1".repeat(head.len()))]);
    let (code, out) = scan(&["--git-staged", &r, "--terms", &t.terms()]);
    assert_eq!(code, 1, "{out}");
    assert!(out.contains("link.md:1: term#1") && out.contains("term#2:0: term#2 [name]"), "{out}");
}

// ---- message ----

#[test]
fn message_mode() {
    let t = Tmp::new();
    let terms = t.terms();
    let m = t.put("COMMIT_EDITMSG", "fix(kb): wording\n\n# orderzeta in a git comment line\n");
    assert_eq!(scan(&["--message", &m, "--terms", &terms]).0, 0);
    t.put("COMMIT_EDITMSG", "fix(kb): orderzeta wording\n");
    let (code, out) = scan(&["--message", &m, "--terms", &terms]);
    assert_eq!(code, 1);
    assert!(out.contains("message:1: term#1"), "{out}");
}

#[test]
fn bad_use_is_exit_2() {
    let t = Tmp::new();
    let (terms, dir) = (t.terms(), t.at("."));
    for args in [
        vec![dir.as_str(), "--git", &dir, "--terms", &terms],
        vec![&dir, "--rev=HEAD", "--terms", &terms],
        vec!["--terms", &terms],
        vec![&dir],
        vec![&dir, "--terms", &dir],
        vec![&dir, "--terms", "no-such-list"],
        vec!["no-such-folder", "--terms", &terms],
        vec![&dir, "--terms", &terms, "--no-such-option"],
    ] {
        assert_eq!(scan(&args).0, 2, "{args:?}");
    }
}

// ---- folder, file, archive ----

#[test]
fn folder_names_links_and_git_data() {
    let t = Tmp::new();
    let terms = t.terms();
    t.put("tree/README.md", "clean\n");
    t.put("tree/.git/config", format!("name = {WORD}\n"));
    let tree = t.at("tree");
    let (code, out) = scan(&[&tree, "--terms", &terms]);
    assert_eq!(code, 0, "{out}");
    t.put("tree/orderzeta-notes.md", "plain\n");
    t.put("tree/sub/inv42/a.txt", "x\nhas Orderzeta\n");
    let (code, out) = scan(&[&tree, "--terms", &terms]);
    assert_eq!(code, 1);
    no_word(&out);
    for want in ["tree/term#1-notes.md:0: term#1 [name]\n", "tree/sub/term#2:0: term#2 [name]\n", "tree/sub/term#2/a.txt:2: term#1\n"] {
        assert!(out.contains(want), "{out}");
    }
    let (_, out) = scan(&[&tree, "--terms", &terms, "--exclude", "*.txt", "--exclude", "orderzeta*"]);
    assert!(out.contains("1 hit(s)"), "{out}");
    // the word list itself, when it lies in the folder
    let inside = t.put("tree/list.txt", TERMS);
    let (_, out) = scan(&[&tree, "--terms", &inside]);
    assert!(!out.contains("list.txt"), "{out}");
}

#[test]
fn cargo_build_folder_is_left_out_only_when_it_is_one() {
    const TAG: &str = "Signature: 8a477f597d28d172789f06886806bc55\n# cache\n";
    // one folder with a listed word, in a repository with the given .gitignore
    let case = |ignore: Option<&str>, folder: &str, tag: Option<&str>, info: bool| {
        let t = Tmp::new();
        let r = match ignore {
            Some(lines) => {
                let r = repo(&t);
                t.put("work/.gitignore", lines);
                r
            }
            None => t.at("work"),
        };
        t.put(&format!("work/{folder}/debug/x.txt"), "orderzeta\n");
        if let Some(tag) = tag {
            t.put(&format!("work/{folder}/CACHEDIR.TAG"), tag);
        }
        if info {
            t.put(&format!("work/{folder}/.rustc_info.json"), "{}");
        }
        scan(&[&r, "--terms", &t.terms()]).0
    };
    let ignored = Some("target/\nbuild/\n");
    assert_eq!(case(ignored, "rust/target", Some(TAG), true), 0);
    assert_eq!(case(ignored, "build", Some(TAG), true), 0, "any folder name, as CARGO_TARGET_DIR gives one");
    assert_eq!(case(Some("/rust/target/\n"), "rust/target", Some(TAG), true), 0, "an anchored pattern");
    assert_eq!(case(Some("other/\n"), "rust/target", Some(TAG), true), 1, "git does not ignore it");
    assert_eq!(case(None, "rust/target", Some(TAG), true), 1, "not in a repository");
    assert_eq!(case(ignored, "rust/target", Some(TAG), false), 1, "no .rustc_info.json");
    assert_eq!(case(ignored, "rust/target", None, true), 1, "no tag");
    assert_eq!(case(ignored, "rust/target", Some("Signature: 0\n"), true), 1, "another tag");
    assert_eq!(case(ignored, "rust/target", Some("x\nSignature: 8a477f597d28d172789f06886806bc55\n"), true), 1);

    // one tracked file below it: the whole folder is scanned
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    commit(&t, &r, ".gitignore", "target/\n", &[]);
    t.put("work/rust/target/CACHEDIR.TAG", TAG);
    t.put("work/rust/target/.rustc_info.json", "{}");
    t.put("work/rust/target/x.txt", "orderzeta\n");
    let (code, out) = scan(&[&r, "--terms", &terms]);
    assert!(code == 0 && out.contains(", 1 skipped build folder(s);"), "{out}");
    git(&r, &["add", "-f", "rust/target/CACHEDIR.TAG"]);
    assert_eq!(scan(&[&r, "--terms", &terms]).0, 1, "a tracked file");
    // the git modes read what is staged or committed there
    git(&r, &["add", "-f", "rust/target/x.txt"]);
    assert_eq!(scan(&["--git-staged", &r, "--terms", &terms]).0, 1);
    git(&r, &["commit", "-q", "--no-verify", "-m", "x"]);
    assert_eq!(scan(&["--git", &r, "--terms", &terms]).0, 1);
    assert_eq!(scan(&["--git", &r, "--terms", &terms, "--rev=HEAD", "--rev=^HEAD~1"]).0, 1);
    // named as the target itself, it is scanned
    assert_eq!(scan(&[&t.at("work/rust/target"), "--terms", &terms]).0, 1);
}

/// A checkout that runs Q Kit itself has a downloaded program in `plugins/q-core/bin/`.
#[test]
fn the_built_bin_of_a_plugin_is_left_out() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    let run = || scan(&[&r, "--terms", &terms]);
    commit(&t, &r, ".gitignore", "plugins/q-core/bin/\n", &[]);
    t.put("work/plugins/q-core/bin/linux-x64/q", "orderzeta\n");
    t.put("work/plugins/q-core/.claude-plugin/plugin.json", "{}");
    assert_eq!(run().0, 1, "no boot/: not a folder that the start program builds");
    t.put("work/plugins/q-core/boot/SHA256SUMS", "");
    let (code, out) = run();
    assert!(code == 0 && out.contains(", 1 skipped build folder(s);"), "{out}");
    // the same folder where git does not ignore it
    t.put("work/plugins/q-lab/bin/q", "orderzeta\n");
    t.put("work/plugins/q-lab/.claude-plugin/plugin.json", "{}");
    t.put("work/plugins/q-lab/boot/SHA256SUMS", "");
    assert_eq!(run().0, 1, "git does not ignore it");
    std::fs::remove_file(t.at("work/plugins/q-lab/bin/q")).unwrap();
    assert_eq!(run().0, 0);
    // tracked under another case: one folder on Windows
    let id = git(&r, &["hash-object", "-w", ".gitignore"]);
    let entry = format!("100644,{},plugins/q-core/Bin/x", id.trim());
    git(&r, &["update-index", "--add", "--cacheinfo", &entry]);
    assert_eq!(run().0, 1, "a tracked file in Bin/");
    git(&r, &["rm", "-q", "--cached", "plugins/q-core/Bin/x"]);
    assert_eq!(run().0, 0);
    git(&r, &["add", "-f", "plugins/q-core/bin/linux-x64/q"]);
    assert_eq!(run().0, 1, "a tracked file");
    assert_eq!(scan(&["--git-staged", &r, "--terms", &terms]).0, 1);
}

/// A checkout where `q kb build` ran has an index in `.qkb/cache/`.
#[test]
fn the_index_of_q_kb_is_left_out() {
    let t = Tmp::new();
    let (r, terms) = (repo(&t), t.terms());
    let run = || scan(&[&r, "--terms", &terms]);
    commit(&t, &r, ".qkb/.gitignore", "cache/\n", &[]);
    t.put("work/.qkb/cache/index.sqlite3", "orderzeta\n");
    assert_eq!(run().0, 1, "no config.json: not a folder of q kb");
    t.put("work/.qkb/config.json", "{}");
    let (code, out) = run();
    assert!(code == 0 && out.contains(", 1 skipped build folder(s);"), "{out}");
    t.put("work/.qkb/exports/graph.html", "orderzeta\n");
    assert_eq!(run().0, 1, "only the index");
    std::fs::remove_file(t.at("work/.qkb/exports/graph.html")).unwrap();
    // the same folder where git does not ignore it, and a cache of another tool
    t.put("work/sub/.qkb/config.json", "{}");
    t.put("work/sub/.qkb/cache/index.sqlite3", "orderzeta\n");
    assert_eq!(run().0, 1, "git does not ignore it");
    std::fs::remove_file(t.at("work/sub/.qkb/cache/index.sqlite3")).unwrap();
    assert_eq!(run().0, 0);
    git(&r, &["add", "-f", ".qkb/cache/index.sqlite3"]);
    assert_eq!(run().0, 1, "a tracked file");
    assert_eq!(scan(&["--git-staged", &r, "--terms", &terms]).0, 1);
}

#[test]
fn the_git_file_of_a_worktree_is_left_out() {
    let t = Tmp::new();
    let terms = t.terms();
    t.put("tree/a.txt", "clean\n");
    t.put("tree/.git", "gitdir: /somewhere/orderzeta/.git/worktrees/w\n");
    assert_eq!(scan(&[&t.at("tree"), "--terms", &terms]).0, 0);
    // another file of that name is content
    t.put("tree/.git", "orderzeta\n");
    assert_eq!(scan(&[&t.at("tree"), "--terms", &terms]).0, 1);
}

#[test]
fn archives() {
    let t = Tmp::new();
    let terms = t.terms();
    let run = |data: &[u8]| {
        let p = t.put("bundle.zip", data);
        let (code, out) = scan(&[&p, "--terms", &terms]);
        no_word(&out);
        (code, out)
    };
    let one = zip(&[("inner/readme.txt", b"first\nan orderzeta line\n")]);
    let (code, out) = run(&one);
    assert!(code == 1 && out.contains("bundle.zip!inner/readme.txt:2: term#1"), "{out}");
    // nested: three levels are opened
    let two = zip(&[("b.docx", &one)]);
    let three = zip(&[("orderzeta.zip", &two)]);
    let (code, out) = run(&three);
    assert!(code == 1 && out.contains("bundle.zip!term#1.zip!b.docx!inner/readme.txt:2: term#1"), "{out}");
    // data in front of the archive, and a text file with an archive name
    assert_eq!(run(&[b"#!/bin/sh\n", one.as_slice()].concat()).0, 1);
    let (code, out) = run(b"no archive, orderzeta\n");
    assert!(code == 1 && out.contains("bundle.zip:1: term#1"), "{out}");
    // two members with the same name: both are read (qlib::zipx keeps one)
    let mut same = zip(&[("a1.txt", b"orderzeta\n"), ("a2.txt", b"clean\n")]);
    for i in 0..same.len() - 2 {
        if same[i..].starts_with(b"a2.txt") {
            same[i + 1] = b'1';
        }
    }
    let (code, out) = run(&same);
    assert!(code == 1 && out.contains("a1.txt:1: term#1") && out.contains("2 files"), "{out}");
}

#[test]
fn an_archive_that_cannot_be_read_never_passes() {
    let t = Tmp::new();
    let terms = t.terms();
    let good = zip(&[("orderzeta.txt", b"clean clean clean clean clean\n")]);
    let at = good.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    let broken = |f: &dyn Fn(&mut Vec<u8>)| {
        let mut b = good.clone();
        f(&mut b);
        let p = t.put("b.zip", b);
        let (code, out) = scan(&[&p, "--terms", &terms, "--allow", &t.put("allow", "term#1\t*\tname only\n")]);
        no_word(&out);
        (code, out)
    };
    assert_eq!(broken(&|_| {}).0, 0);
    for (what, code, out) in [
        ("checksum", broken(&|b| b[at + 16] ^= 1)),
        ("encrypted", broken(&|b| b[at + 8] |= 1)),
        ("method", broken(&|b| b[at + 10] = 12)),
        ("content", broken(&|b| b[45] ^= 0xFF)),
        ("local name", broken(&|b| b[30] = b'x')),
        ("too short", broken(&|b| b[at + 24] = 3)),
    ]
    .map(|(w, (c, o))| (w, c, o))
    {
        assert_eq!(code, 1, "{what}: {out}");
        assert!(out.contains("cannot read b.zip!term#1.txt"), "{what}: {out}");
    }
}

#[cfg(unix)]
#[test]
fn unreadable_places_are_errors() {
    let t = Tmp::new();
    let terms = t.terms();
    t.put("tree/a.txt", "clean\n");
    std::os::unix::fs::symlink("nowhere", t.at("tree/orderzeta-link")).unwrap();
    let (code, out) = scan(&[&t.at("tree"), "--terms", &terms, "--allow", &t.put("allow", "term#1\t*\tx\n")]);
    assert_eq!(code, 1);
    assert!(out.contains("cannot read tree/term#1-link"), "{out}");
    no_word(&out);
}

#[test]
fn allow_list_from_the_environment() {
    let t = Tmp::new();
    let (terms, tree) = (t.terms(), t.put("tree/a.md", "orderzeta\n"));
    let allow = t.put("allow", "term#1\ta.*\treason\n");
    let mut c = Command::new(env!("CARGO_BIN_EXE_qdev"));
    clean_env(c.args(["scan-terms", &tree, "--terms", &terms])).env("AI_SKILLS_ALLOW", &allow);
    assert_eq!(c.output().unwrap().status.code(), Some(0));
    assert_eq!(c.env("AI_SKILLS_ALLOW", t.at("none")).output().unwrap().status.code(), Some(2));
}

// ---- built binary ----

#[test]
fn release_binary() {
    use qdev::scan_terms::release_binary_hits as hits;
    let t = Tmp::new();
    let terms = t.terms();
    let terms = Some(Path::new(&terms));
    let blob = [&b"\x7fELF\0\0"[..], b"src/lib.rsOrderZeta panicked", &utf16("x inv42 y", false), b"\0\xff"].concat();
    let got = hits(&blob, terms).unwrap();
    assert_eq!(got, ["term#1: listed term in the binary", "term#2: listed term in the binary"]);
    assert_eq!(hits(&blob, None).unwrap(), Vec::<String>::new());
    assert_eq!(hits(b"\x7fELF https://example.com/a", terms).unwrap(), Vec::<String>::new());
    assert!(hits(&blob, Some(Path::new("no-such-list"))).is_err());

    // short terms by chance, and the owner's allow list for one program
    let short = t.put("short.txt", "qx7\norderzeta\n");
    let short = Some(Path::new(&short));
    assert_eq!(hits(b"plugin-hintQX7V\0\x01QX7\0", short).unwrap(), Vec::<String>::new());
    assert_eq!(hits(b"built by QX7 (x)", short).unwrap(), ["term#1: listed term in the binary"]);
    let allow = qdev::scan_terms::load_allow(Path::new(&t.put("allow.tsv", "term#2\tq-linux-x64\ttwo strings\n"))).unwrap();
    let scan = |name| qdev::scan_terms::release_binary_scan(b"the orderzetas", short, name, &allow).unwrap().len();
    assert_eq!((scan("q-linux-x64"), scan("q.exe")), (0, 1));

    // a debug build holds the paths of the machine that built it; which form depends on that machine
    let own = std::fs::read(env!("CARGO_BIN_EXE_qdev")).unwrap();
    let here = env!("CARGO_MANIFEST_DIR");
    let found = hits(&own, None).unwrap();
    let homes = ["home", "Users", "root"].map(|h| format!("/{h}/").into_bytes());
    if homes.iter().any(|h| own.windows(h.len()).any(|w| w == h)) {
        assert!(found.iter().any(|l| l.contains("home folder path")), "{found:?}");
    }
    assert!(found.iter().all(|l| !l.contains(here)));
}
