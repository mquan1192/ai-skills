//! `qdev package` on a small made-up repository. Source of the cases: tools/tests/test_package.py and
//! test_package_portable.py; new for 4.0: the run bit of the launcher `boot/q`, no `bin/`.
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
        put(&root, "tools/portable/install_all.py", "print('demo')\n");
        for name in ["demo-a", "q-core"] {
            let p = root.join("plugins").join(name);
            put(&p, ".claude-plugin/plugin.json", format!("{{\"name\": \"{name}\", \"version\": \"{V}\"}}"));
            put(&p, "README.md", format!("# {name}\n"));
            put(&p, "hooks/run.sh", "#!/bin/sh\n");
            put(&p, "docs/m\u{1eab}u.md", "text ".repeat(200));
        }
        let core = "QEXE_SHA256 = {\n    \"HERE\": \"test\",\n}\n".replace("HERE", &sha256_hex(b"router build"));
        put(&root, "plugins/q-core/lib/aiskills/gorouter.py", core);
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
    fn embed(&self, entries: &[(&str, &[u8])]) -> (String, String) {
        let member = |(n, d): &(&str, &[u8])| Member { name: (*n).into(), data: d.to_vec(), deflate: false, mode: None };
        let bytes = zipx::to_bytes(&entries.iter().map(member).collect::<Vec<_>>()).unwrap();
        put(&self.tmp, "embed.zip", &bytes);
        (self.tmp.join("embed.zip").to_string_lossy().into_owned(), sha256_hex(&bytes))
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
    for need in ["README.md", "tools/portable/install_all.py", "plugins/demo-a/MANIFEST.json"] {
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
    for bad in [&["--plugin", "nope"][..], &["--portable-sha256", "00"], &["--portable", "x"], &["--no-such"]] {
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
fn go_router_build() {
    let r = Repo::new();
    put(&r.tmp, "q.exe", "router build");
    let exe = r.tmp.join("q.exe").to_string_lossy().into_owned();
    r.ok(&["--all", "--qexe", &exe]);
    assert_eq!(r.zip("q-core").read(&format!("q-core-v{V}/go/bin/q.exe")).unwrap(), b"router build");
    assert!(r.zip("qkit").names().contains(&format!("qkit-v{V}/plugins/q-core/go/bin/q.exe")));
    assert!(!r.zip("demo-a").names().iter().any(|n| n.ends_with("q.exe")));
    assert_eq!(r.sums().last(), Some(&format!("{}  q-core-v{V}/go/bin/q.exe", sha256_hex(b"router build"))));

    let r = Repo::new();
    put(&r.tmp, "q.exe", "another build");
    r.refused(&["--qexe", &r.tmp.join("none.exe").to_string_lossy()], "--qexe: cannot read");
    let exe = r.tmp.join("q.exe").to_string_lossy().into_owned();
    r.refused(&["--qexe", &exe], "is not in QEXE_SHA256 of q-core lib/aiskills/gorouter.py");
    r.refused(&["--qexe", &exe, "--plugin", "demo-a"], "--qexe: the q-core plugin is not part of this run");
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

const GOOD: [(&str, &[u8]); 7] = [
    ("LICENSE.txt", b"license"),
    ("_sqlite3.pyd", b"MZ pyd"),
    ("python.exe", b"MZ exe"),
    ("python312._pth", b"python312.zip\r\n.\r\n"),
    ("python312.dll", b"MZ dll"),
    ("python312.zip", b"PK stdlib"),
    ("sqlite3.dll", b"MZ sqlite"),
];

/// On Windows the python.exe of the stand-in would be started and does not run: the good case needs another system.
#[cfg(not(windows))]
#[test]
fn portable_bundle() {
    let r = Repo::new();
    let (path, sha) = r.embed(&GOOD);
    let text = r.ok(&["--portable", &path, "--portable-sha256", &sha.to_uppercase()]);
    assert!(text.starts_with("package: --portable: Python version and FTS5 not checked"), "{text}");
    let singles = [format!("demo-a-v{V}.zip"), format!("q-core-v{V}.zip")];
    let bundle = format!("qkit-v{V}-portable");
    let mut z = Archive::open(&r.out.join(format!("{bundle}.zip"))).unwrap();
    let mut read = |rel: &str| z.read(&format!("{bundle}/{rel}")).unwrap();
    for (n, data) in GOOD {
        assert_eq!(read(&format!("python/{n}")), data, "{n}");
    }
    let mut sums = String::new();
    for n in &singles {
        let data = std::fs::read(r.out.join(n)).unwrap();
        assert_eq!(read(n), data, "same bytes as the single zip");
        sums += &format!("{}  {n}\n", sha256_hex(&data));
    }
    assert_eq!(String::from_utf8(read("SHA256SUMS.txt")).unwrap(), sums);
    assert_eq!(read("install_all.py"), b"print('demo')\n");
    assert!(String::from_utf8(read("install-all.cmd")).unwrap().contains(r#""%~dp0python\python.exe" -I -B "%~dp0install_all.py" %*"#));
    for n in ["PORTABLE.txt", "THIRD-PARTY-NOTICES.txt"] {
        assert!(String::from_utf8(read(n)).unwrap().contains(&sha), "{n}");
    }
    assert_eq!(z.names().len(), GOOD.len() + singles.len() + 5);
    assert_eq!(r.sums().len(), 3);
    // the plugin zips do not change with --portable, the bundle does not change with a second run
    let two = r.tmp.join("dist2");
    assert_eq!(r.run_to(&two, &["--portable", &path, "--portable-sha256", &sha]).0, 0);
    let three = r.tmp.join("dist3");
    assert_eq!(r.run_to(&three, &[]).0, 0);
    for n in &singles {
        assert_eq!(std::fs::read(r.out.join(n)).unwrap(), std::fs::read(three.join(n)).unwrap());
    }
    let name = format!("{bundle}.zip");
    assert_eq!(std::fs::read(r.out.join(&name)).unwrap(), std::fs::read(two.join(&name)).unwrap());
}

#[test]
fn red_portable() {
    let with = |extra: &[(&'static str, &'static [u8])]| [&GOOD[..], extra].concat();
    let without = |name: &str| GOOD.iter().filter(|(n, _)| *n != name).copied().collect::<Vec<_>>();
    let old = [("LICENSE.txt", GOOD[0].1), ("_sqlite3.pyd", b""), ("python.exe", b""), ("python39._pth", b""), ("python39.dll", b""), ("sqlite3.dll", b"")];
    let cases = [
        (without("_sqlite3.pyd"), "--portable: _sqlite3.pyd missing in the embeddable zip"),
        (without("python312._pth"), "--portable: python312._pth missing"),
        (without("python312.dll"), "--portable: expected one python3NN.dll"),
        (old.to_vec(), "--portable: Python 3.9 is too old; 3.10 or later is needed"),
        (with(&[("../evil.txt", b"x")]), "--portable: unsafe name in the embeddable zip: '../evil.txt'"),
        (with(&[("secret.pem", b"x")]), "--portable: forbidden file in the embeddable zip: 'secret.pem'"),
    ];
    for (entries, needle) in cases {
        let r = Repo::new();
        let (path, sha) = r.embed(&entries);
        r.refused(&["--portable", &path, "--portable-sha256", &sha], needle);
    }
    let r = Repo::new();
    let (path, sha) = r.embed(&GOOD);
    r.refused(&["--portable", &path, "--portable-sha256", &"0".repeat(64)], "not the --portable-sha256 value; nothing used");
    r.refused(&["--portable", &format!("{path}x"), "--portable-sha256", &sha], "--portable: cannot read ");
    std::fs::remove_file(r.root.join("tools/portable/install_all.py")).unwrap();
    r.refused(&["--portable", &path, "--portable-sha256", &sha], "tools/portable/install_all.py missing");
    put(&r.tmp, "embed.zip", "no zip");
    r.refused(&["--portable", &path, "--portable-sha256", &sha256_hex(b"no zip")], "is not a readable zip (BadZipFile)");
}
