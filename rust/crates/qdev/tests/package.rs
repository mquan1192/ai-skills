//! `qdev package` on a small made-up repository. Source of the cases: tools/tests/test_package.py; new for
//! 4.0: the run bit of the launcher `boot/q`, no `bin/`.
#![allow(clippy::unwrap_used)] // the helpers below; clippy.toml covers only the test functions themselves

use qlib::hash::sha256_hex;
use qlib::pyjson::{self, Value};
use qlib::zipx::{self, Archive, Member};
use std::path::{Path, PathBuf};
use std::process::Command;

/// No repository variables of a git hook: the tests work only in their own temporary folders.
fn no_git(c: &mut Command) -> &mut Command {
    for k in qdev::repo_lib::GIT_LOCAL_VARS {
        c.env_remove(k);
    }
    c
}

const V: &str = "1.2.3";
const SECRET: &str = "ZQXV-not-a-real-value-7731";
const LAUNCHER: &[u8] = b"#!/bin/sh\necho launcher\n";

/// A repository in its own temporary folder, removed at the end of the test.
struct Repo {
    tmp: PathBuf,
    root: PathBuf,
    out: PathBuf,
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.tmp);
    }
}

fn put(base: &Path, rel: &str, data: impl AsRef<[u8]>) {
    let path = rel.split('/').fold(base.to_path_buf(), |p, x| p.join(x));
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, data).unwrap();
}

fn files(folder: &Path) -> Vec<String> {
    qdev::repo_lib::walk_files(folder)
}

/// MANIFEST.json of one plugin from the files on disk.
fn manifest(folder: &Path, version: &str) {
    let mut rows = pyjson::Map::new();
    for rel in files(folder).into_iter().filter(|f| f != "MANIFEST.json") {
        let sha = sha256_hex(&std::fs::read(folder.join(&rel)).unwrap());
        rows.insert(rel, qlib::obj! {"sha256" => sha});
    }
    let m = qlib::obj! {"version" => version, "files" => Value::Object(rows)};
    put(folder, "MANIFEST.json", pyjson::dumps(&m, pyjson::Opts::utf8()));
}

impl Repo {
    fn new() -> Repo {
        let tmp = qlib::fs::temp_dir("qdev-package-").unwrap();
        let (root, out) = (tmp.join("repo"), tmp.join("dist"));
        put(&root, "LICENSE", "licence text\n");
        put(&root, "README.md", "# Demo\n");
        put(&root, ".claude-plugin/marketplace.json", "{}");
        put(&root, "tools/brand/make.sh", "echo demo\n");
        for name in ["demo-a", "q-core"] {
            let p = root.join("plugins").join(name);
            put(&p, ".claude-plugin/plugin.json", format!("{{\"name\": \"{name}\", \"version\": \"{V}\"}}"));
            put(&p, "README.md", format!("# {name}\n"));
            put(&p, "hooks/run.sh", "#!/bin/sh\n");
            put(&p, "docs/m\u{1eab}u.md", "text ".repeat(200));
        }
        let r = Repo { tmp, root, out };
        r.manifests();
        r
    }
    fn plugin(&self, name: &str) -> PathBuf {
        self.root.join("plugins").join(name)
    }
    fn manifests(&self) {
        for name in ["demo-a", "q-core"] {
            manifest(&self.plugin(name), V);
        }
    }
    fn run_to(&self, out: &Path, extra: &[&str]) -> (i32, String) {
        let o = no_git(&mut Command::new(env!("CARGO_BIN_EXE_qdev")))
            .args(["package", "--root", &self.root.to_string_lossy(), "--out", &out.to_string_lossy()])
            .args(extra)
            .output()
            .unwrap();
        (o.status.code().unwrap(), String::from_utf8([o.stdout, o.stderr].concat()).unwrap())
    }
    fn run(&self, extra: &[&str]) -> (i32, String) {
        self.run_to(&self.out, extra)
    }
    fn ok(&self, extra: &[&str]) -> String {
        let (code, text) = self.run(extra);
        assert_eq!(code, 0, "{text}");
        text
    }
    /// Exit 1, the text, nothing written, no file content in the output.
    fn refused(&self, extra: &[&str], needle: &str) {
        let (code, text) = self.run(extra);
        assert_eq!(code, 1, "{text}");
        assert!(text.contains(needle), "{needle:?} not in {text}");
        assert!(text.contains("nothing written") && !text.contains(SECRET), "{text}");
        assert!(!self.out.exists(), "the output folder must not be created");
    }
    fn zip(&self, name: &str) -> Archive {
        Archive::open(&self.out.join(format!("{name}-v{V}.zip"))).unwrap()
    }
    fn sums(&self) -> Vec<String> {
        std::fs::read_to_string(self.out.join("SHA256SUMS.txt")).unwrap().lines().map(str::to_owned).collect()
    }
    fn zips(&self) -> Vec<String> {
        qdev::repo_lib::list_dir(&self.out).into_iter().filter(|n| n.ends_with(".zip")).collect()
    }
    /// The start files of q-core as they are in git, and the `bin/` that a developer built from them.
    fn boot_and_bin(&self) {
        let p = self.plugin("q-core");
        put(&p, "boot/q", LAUNCHER);
        put(&p, "boot/SHA256SUMS", format!("{}  q\n", sha256_hex(LAUNCHER)));
        put(&p, "boot/q-boot.sh", "#!/bin/sh\n");
        self.manifests();
        put(&p, "bin/q", LAUNCHER);
        put(&p, "bin/linux-x64/q", SECRET);
        put(&p, "bin/setup.log", SECRET); // a forbidden name must not stop the run either
    }
}

fn modes(a: &mut Archive) -> Vec<(String, u32)> {
    a.infos().unwrap().into_iter().map(|i| (i.name, i.mode.unwrap())).collect()
}

#[test]
fn one_zip_per_plugin_with_its_files_and_the_licence() {
    let r = Repo::new();
    r.ok(&[]);
    assert_eq!(r.zips(), [format!("demo-a-v{V}.zip"), format!("q-core-v{V}.zip")]);
    for name in ["demo-a", "q-core"] {
        let mut z = r.zip(name);
        let mut want = files(&r.plugin(name));
        want.push("LICENSE".to_owned());
        want.sort();
        let prefix = format!("{name}-v{V}/");
        assert_eq!(z.names(), want.iter().map(|f| format!("{prefix}{f}")).collect::<Vec<_>>());
        for rel in files(&r.plugin(name)) {
            assert_eq!(z.read(&format!("{prefix}{rel}")).unwrap(), std::fs::read(r.plugin(name).join(&rel)).unwrap());
        }
        assert_eq!(z.read(&format!("{prefix}LICENSE")).unwrap(), b"licence text\n");
        assert!(modes(&mut z).iter().all(|(_, m)| *m == 0o100_644), "no boot/ in the tree: every entry as before");
        assert_eq!(qdev::package::check_run_bits(&r.out.join(format!("{name}-v{V}.zip"))).unwrap(), Vec::<String>::new());
    }
    let want: Vec<String> =
        r.zips().iter().map(|z| format!("{}  {z}", sha256_hex(&std::fs::read(r.out.join(z)).unwrap()))).collect();
    assert_eq!(r.sums(), want);
}

#[test]
fn second_run_gives_the_same_bytes() {
    let r = Repo::new();
    r.boot_and_bin();
    let two = r.tmp.join("dist2");
    r.ok(&["--all"]);
    assert_eq!(r.run_to(&two, &["--all"]).0, 0);
    let names = qdev::repo_lib::list_dir(&r.out);
    assert_eq!(names, qdev::repo_lib::list_dir(&two));
    assert_eq!(names.len(), 4);
    for n in names {
        assert_eq!(std::fs::read(r.out.join(&n)).unwrap(), std::fs::read(two.join(&n)).unwrap(), "{n}");
    }
}

#[test]
fn all_zips_the_repository_without_git_dist_cache_or_probe() {
    let r = Repo::new();
    let left_out = [".git/config", "dist/old.zip", ".probe/runs.log", "tools/__pycache__/x.pyc", "tools/y.pyc"];
    for f in left_out {
        put(&r.root, f, "x\n");
    }
    r.ok(&["--all"]);
    let inside = r.zip("qkit").names();
    for need in ["README.md", "tools/brand/make.sh", "plugins/demo-a/MANIFEST.json"] {
        assert!(inside.contains(&format!("qkit-v{V}/{need}")), "{need}");
    }
    for bad in left_out {
        assert!(!inside.contains(&format!("qkit-v{V}/{bad}")), "{bad}");
    }
    // an output folder inside the repository is left out too
    let out = r.root.join("build");
    assert_eq!(r.run_to(&out, &["--all"]).0, 0);
    assert_eq!(r.run_to(&out, &["--all"]).0, 0);
    let again = zipx::list(&out.join(format!("qkit-v{V}.zip"))).unwrap();
    assert_eq!(again, inside);
}

/// In a git worktree or a submodule `.git` is a file that holds a path of this machine.
#[test]
fn a_git_file_is_never_packed() {
    let r = Repo::new();
    put(&r.root, ".git", format!("gitdir: {SECRET}\n"));
    put(&r.root, "tools/brand/.git", format!("gitdir: {SECRET}\n"));
    put(&r.root, ".gitignore", "dist/\n");
    put(&r.plugin("demo-a"), "docs/.git", format!("gitdir: {SECRET}\n"));
    r.ok(&["--all"]);
    for name in ["demo-a", "q-core", "qkit"] {
        let bad: Vec<String> = r.zip(name).names().into_iter().filter(|n| n.ends_with("/.git")).collect();
        assert!(bad.is_empty(), "{name}: {bad:?}");
    }
    assert!(r.zip("qkit").names().contains(&format!("qkit-v{V}/.gitignore")));
}

/// The search index of the repository is for its maintainers, and holds a path of this machine.
#[test]
fn the_q_kb_folder_of_the_repository_is_never_packed() {
    let r = Repo::new();
    put(&r.root, ".qkb/config.json", "{}\n");
    put(&r.root, ".qkb/cache/index.sqlite3", format!("{SECRET}\n"));
    r.ok(&["--all"]);
    let bad: Vec<String> = r.zip("qkit").names().into_iter().filter(|n| n.contains("/.qkb/")).collect();
    assert!(bad.is_empty(), "{bad:?}");
}

/// Developers build inside the tree: no cargo target folder (`target` next to a `Cargo.toml`) in any zip.
#[test]
fn cargo_target_folders_are_never_packed() {
    let r = Repo::new();
    put(&r.plugin("demo-a"), "tool/Cargo.toml", "[package]\n");
    put(&r.root, "rust/Cargo.toml", "[workspace]\n");
    put(&r.root, "rust/crates/x/Cargo.toml", "[package]\n");
    put(&r.root, "docs/target/kept.md", "no Cargo.toml next to this folder\n");
    r.manifests();
    for dir in ["rust", "rust/crates/x", "plugins/demo-a/tool"] {
        put(&r.root, &format!("{dir}/target/debug/q"), "built");
        put(&r.root, &format!("{dir}/target/debug/build.log"), SECRET); // a forbidden name must not stop the run either
    }
    r.ok(&["--all"]);
    for zip in ["demo-a", "q-core", "qkit"] {
        let names = r.zip(zip).names();
        let bad: Vec<_> = names.iter().filter(|n| n.contains("/target/") && !n.ends_with("docs/target/kept.md")).collect();
        assert!(bad.is_empty(), "{zip}: {bad:?}");
    }
    let names = r.zip("qkit").names();
    for need in ["docs/target/kept.md", "rust/Cargo.toml", "rust/crates/x/Cargo.toml", "plugins/demo-a/tool/Cargo.toml"] {
        assert!(names.contains(&format!("qkit-v{V}/{need}")), "{need}");
    }
}

#[test]
fn named_plugin_and_usage_errors() {
    let r = Repo::new();
    for bad in [&["--plugin", "nope"][..], &["--portable", "x"], &["--qexe", "x"], &["--no-such"]] {
        let (code, text) = r.run(bad);
        assert_eq!(code, 2, "{bad:?} {text}");
        assert!(!r.out.exists());
    }
    assert!(r.run(&["--plugin", "nope"]).1.contains("package: unknown plugin 'nope' (have: demo-a, q-core)"));
    r.ok(&["--plugin", "demo-a", "--plugin", "demo-a"]);
    assert_eq!(r.zips(), [format!("demo-a-v{V}.zip")]);
    let o = no_git(&mut Command::new(env!("CARGO_BIN_EXE_qdev"))).args(["package", "--root", &r.tmp.to_string_lossy()]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert!(String::from_utf8(o.stdout).unwrap().starts_with("package: no plugins/ folder in "));
}

#[test]
fn red_problems_of_a_plugin() {
    type Break = fn(&Repo, &Path);
    let cases: [(&str, Break); 11] = [
        ("repository: LICENSE missing", |r, _| std::fs::remove_file(r.root.join("LICENSE")).unwrap()),
        ("demo-a: setup/.env: forbidden file (.env)", |_, p| put(p, "setup/.env", SECRET)),
        ("demo-a: words.local.txt: forbidden file (*.local.txt)", |_, p| put(p, "words.local.txt", SECRET)),
        ("demo-a: docs/notes.md: not in MANIFEST.json", |_, p| put(p, "docs/notes.md", SECRET)),
        ("demo-a: README.md: changed since MANIFEST.json", |_, p| put(p, "README.md", SECRET)),
        ("demo-a: README.md: listed in MANIFEST.json but missing", |_, p| {
            std::fs::remove_file(p.join("README.md")).unwrap();
        }),
        ("demo-a: MANIFEST.json missing or unreadable (FileNotFoundError)", |_, p| {
            std::fs::remove_file(p.join("MANIFEST.json")).unwrap();
        }),
        ("demo-a: MANIFEST.json missing or unreadable (JSONDecodeError)", |_, p| put(p, "MANIFEST.json", SECRET)),
        ("demo-a: .claude-plugin/plugin.json missing or unreadable (FileNotFoundError)", |_, p| {
            std::fs::remove_file(p.join(".claude-plugin/plugin.json")).unwrap();
            manifest(p, V);
        }),
        ("demo-a: MANIFEST.json version 9.9.9 differs from plugin.json 1.2.3", |_, p| manifest(p, "9.9.9")),
        ("demo-a: MANIFEST.json has no version", |_, p| manifest(p, "")),
    ];
    for (needle, break_it) in cases {
        let r = Repo::new();
        break_it(&r, &r.plugin("demo-a"));
        r.refused(&[], needle);
    }
}

#[test]
fn red_problems_of_the_repository() {
    let r = Repo::new();
    put(&r.root, "docs/server.pem", SECRET);
    r.refused(&["--all"], "repository: docs/server.pem: forbidden file (*.pem)");
    r.ok(&[]); // without --all that file is not shipped
    let r = Repo::new();
    put(&r.plugin("demo-a"), ".claude-plugin/plugin.json", "{\"version\": \"2.0.0\"}");
    manifest(&r.plugin("demo-a"), "2.0.0");
    r.refused(&["--all"], "--all: plugins have different versions (1.2.3, 2.0.0); one repository version is needed");
}

#[test]
fn launcher_has_the_run_bit_and_bin_stays_out() {
    let r = Repo::new();
    r.boot_and_bin();
    r.ok(&["--all"]);
    for (zip, base) in [("q-core", format!("q-core-v{V}")), ("qkit", format!("qkit-v{V}/plugins/q-core"))] {
        let mut z = r.zip(zip);
        let (run, plain): (Vec<_>, Vec<_>) = modes(&mut z).into_iter().partition(|(_, m)| *m == 0o100_755);
        assert_eq!(run, [(format!("{base}/boot/q"), 0o100_755)]);
        assert!(plain.iter().all(|(_, m)| *m == 0o100_644));
        assert_eq!(z.read(&format!("{base}/boot/q")).unwrap(), LAUNCHER);
        let names = z.names();
        assert!(names.contains(&format!("{base}/boot/SHA256SUMS")));
        assert!(!names.iter().any(|n| n.contains("/bin/")), "{names:?}");
        assert!(qdev::package::check_run_bits(&r.out.join(format!("{zip}-v{V}.zip"))).unwrap().is_empty());
    }
}

/// Only the top `bin/` of a plugin with a `boot/` folder is left out.
#[test]
fn other_bin_folders_are_packed_as_before() {
    let r = Repo::new();
    put(&r.plugin("demo-a"), "bin/tool", "x");
    put(&r.plugin("q-core"), "boot/q", LAUNCHER);
    put(&r.plugin("q-core"), "docs/bin/a.md", "x");
    put(&r.root, "bin/a.md", "x");
    put(&r.root, "boot/a.md", "x");
    r.manifests();
    r.ok(&["--all"]);
    let names = r.zip("qkit").names();
    for need in ["plugins/demo-a/bin/tool", "plugins/q-core/docs/bin/a.md", "bin/a.md"] {
        assert!(names.contains(&format!("qkit-v{V}/{need}")), "{need}");
    }
    assert!(r.zip("demo-a").names().contains(&format!("demo-a-v{V}/bin/tool")));
}

#[test]
fn red_bin_file_in_the_manifest() {
    let r = Repo::new();
    r.boot_and_bin();
    std::fs::remove_file(r.plugin("q-core").join("bin/setup.log")).unwrap();
    r.manifests(); // lists bin/ too
    r.refused(&[], "q-core: bin/q: listed in MANIFEST.json but never packed");
}

#[test]
fn check_run_bits_reports_each_entry() {
    let r = Repo::new();
    let m = |name: &str, mode| Member { name: name.into(), data: b"x".to_vec(), deflate: true, mode: Some(mode) };
    let zip = r.tmp.join("bad.zip");
    zipx::write(&zip, &[m("k/plugins/a/boot/q", 0o100_644), m("k/plugins/b/boot/q", 0o100_755), m("k/plugins/a/bin/q", 0o100_644)]).unwrap();
    let got = qdev::package::check_run_bits(&zip).unwrap();
    assert_eq!(got, ["k/plugins/a/boot/q: run bit missing (mode 0100644, not 0100755)"]);
    put(&r.tmp, "no.zip", "no zip");
    assert!(qdev::package::check_run_bits(&r.tmp.join("no.zip")).is_err());
    assert!(qdev::package::check_run_bits(&r.tmp.join("none.zip")).is_err());
}
