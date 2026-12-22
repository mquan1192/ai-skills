//! `q code lang-detect`: which of Rust, Go and C++ a project uses, its version or standard, and the tools on this
//! machine. New in 4.0.0, no Python source.
//!
//! Reads the manifests only. A tool is started with its version option alone, outside the project folder, so that a
//! toolchain file of the project cannot make `cargo` or `go` download anything.

use crate::go_check::usage_error;
use qlib::args::{self, Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::re::{StaticRe, flags};
use qlib::{fs, obj, out, proc, re_static, text};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SPEC: Spec = Spec::new(
    "q code lang-detect",
    &[
        Opt::value("project").help("project folder (default: .)"),
        Opt::value("cargo").help("full path of cargo"),
        Opt::value("go").help("full path of go"),
        Opt::value("cxx").help("full path of the C++ compiler"),
        Opt::value("tidy").help("full path of clang-tidy"),
        Opt::flag("json").help("machine output"),
    ],
    &[],
);

/// Folders below the project that are searched for manifests.
const DEPTH: usize = 3;
const SKIP_DIRS: [&str; 6] = ["target", "node_modules", "vendor", "third_party", "_deps", "CMakeFiles"];
/// Manifests read per language; a tree can hold hundreds of `CMakeLists.txt`.
const MAX_FILES: usize = 40;
/// A compile database can be very large: its flags repeat, so the start is enough here.
const MAX_BYTES: u64 = 1 << 20;

re_static!(CMAKE_STD, r"\b(?:CMAKE_CXX_STANDARD|CXX_STANDARD)\s+(\d\d)\b|\bcxx_std_(\d\d)\b");
re_static!(FLAG_STD, r"[-/]std[=:](?:c|gnu)\+\+(\w+)");
re_static!(CMAKE_PROJECT, r"\bproject\s*\(([^)]*)\)", flags::I);
re_static!(CMAKE_COMMENT, r"(?m)#[^\n]*$");
re_static!(CXX_FILE, r"\.(?:cc|cpp|cxx|C)\b");
re_static!(GO_LINE, r"(?m)^go[ \t]+(\d[\w.]*)");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&CMAKE_STD, &FLAG_STD, &CMAKE_PROJECT, &CMAKE_COMMENT, &CXX_FILE, &GO_LINE]
}

/// One language of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub lang: &'static str,
    /// Manifest files relative to the project, the nearest first.
    pub manifests: Vec<String>,
    /// Lowest Rust version, Go version or C++ standard the project states.
    pub version: Option<String>,
    /// Rust edition.
    pub edition: Option<String>,
}

fn hit(re: &StaticRe, s: &str) -> bool {
    re.get().is_some_and(|r| r.is_match(s))
}

/// The start of a text file; '' when it cannot be read.
fn read_head(path: &Path) -> String {
    use std::io::Read;
    let mut buf = Vec::new();
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(MAX_BYTES).read_to_end(&mut buf);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Manifest files at most `DEPTH` folders down, the nearest first: (relative path, file name).
fn manifests(project: &Path) -> Vec<(String, String)> {
    let mut found: Vec<(usize, String, String)> = Vec::new();
    fs::walk(project, &mut |w| {
        let level = w.dir.strip_prefix(project).map_or(0, |r| r.components().count());
        for name in w.files {
            if ["Cargo.toml", "go.mod", "CMakeLists.txt", "compile_commands.json"].contains(&name.as_str()) {
                let rel = w.dir.strip_prefix(project).map_or_else(|_| PathBuf::from(name), |r| r.join(name));
                found.push((level, fs::as_posix(&rel), name.clone()));
            }
        }
        if level >= DEPTH {
            w.dirs.clear();
        }
        w.dirs.retain(|d| !d.starts_with('.') && !SKIP_DIRS.contains(&d.as_str()));
    });
    found.sort();
    found.into_iter().map(|(_, rel, name)| (rel, name)).collect()
}

/// The value of `key` in `[section]` of a TOML file, as far as manifests need it: one-line strings, and
/// `workspace` for the two forms of an inherited key.
pub(crate) fn toml_value(body: &str, section: &str, key: &str) -> Option<String> {
    let mut inside = false;
    for line in body.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let name = line.split(']').next().unwrap_or("").trim_start_matches('[').trim();
            inside = name == section;
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| inside) else { continue };
        let (k, v) = (k.trim(), v.trim());
        if k == format!("{key}.workspace") || (k == key && v.starts_with('{') && v.contains("workspace")) {
            return Some("workspace".to_owned());
        }
        if k == key {
            let quote = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
            return v.get(1..)?.split(quote).next().map(str::to_owned);
        }
    }
    None
}

/// `key` of the package, or of the workspace it inherits from.
fn cargo_value(project: &Path, rel: &str, key: &str) -> Option<String> {
    let path = project.join(rel);
    let body = read_head(&path);
    let own = toml_value(&body, "package", key).or_else(|| toml_value(&body, "workspace.package", key))?;
    if own != "workspace" {
        return Some(own);
    }
    let full = fs::abspath(&path);
    full.ancestors().skip(1).find_map(|d| toml_value(&read_head(&d.join("Cargo.toml")), "workspace.package", key))
}

/// A numbered channel of `rust-toolchain.toml` or `rust-toolchain`.
fn toolchain(project: &Path) -> Option<String> {
    let body = read_head(&project.join("rust-toolchain.toml"));
    let channel = toml_value(&body, "toolchain", "channel")
        .or_else(|| Some(read_head(&project.join("rust-toolchain")).lines().next()?.trim().to_owned()))?;
    channel.starts_with(|c: char| c.is_ascii_digit()).then_some(channel)
}

/// Does this `CMakeLists.txt` build C++? CMake turns C and C++ on when `project()` names no language.
fn cmake_is_cxx(body: &str) -> bool {
    if body.contains("CXX") || body.contains("cxx_std_") {
        return true;
    }
    let Some(m) = CMAKE_PROJECT.get().and_then(|r| r.search(body)) else { return hit(&CXX_FILE, body) };
    let words: Vec<&str> = m.group_str(1).split_whitespace().collect();
    let languages = match words.iter().position(|w| *w == "LANGUAGES") {
        Some(i) => words.get(i + 1..).unwrap_or_default(),
        // the short form `project(name C)`
        None if words.iter().any(|w| ["VERSION", "DESCRIPTION", "HOMEPAGE_URL"].contains(w)) => &[],
        None => words.get(1..).unwrap_or_default(),
    };
    languages.is_empty()
}

fn standards(re: &StaticRe, body: &str) -> Vec<String> {
    let Some(re) = re.get() else { return vec![] };
    let pick = |m: &qlib::re::Match<'_>| (1..=re.groups()).find_map(|i| m.group(i)).map(str::to_owned);
    re.find_iter(body).iter().filter_map(pick).collect()
}

fn highest(all: Vec<String>) -> Option<String> {
    all.into_iter().max_by_key(|v| crate::pack::version_key("cpp", v))
}

fn detect_cpp(project: &Path, files: &[(String, String)]) -> Option<Found> {
    let of = |want: &str| files.iter().filter(|(_, n)| n == want).map(|(r, _)| r.clone()).take(MAX_FILES).collect::<Vec<_>>();
    let mut used = Vec::new();
    let (mut from_flags, mut from_cmake) = (Vec::new(), Vec::new());
    for rel in of("CMakeLists.txt") {
        let raw = read_head(&project.join(&rel));
        let body = CMAKE_COMMENT.get().map_or_else(|| raw.clone(), |r| r.sub_fn(&raw, 0, |_| String::new()));
        if cmake_is_cxx(&body) {
            from_cmake.extend(standards(&CMAKE_STD, &body));
            from_flags.extend(standards(&FLAG_STD, &body));
            used.push(rel);
        }
    }
    for rel in of("compile_commands.json") {
        let body = read_head(&project.join(&rel));
        if hit(&CXX_FILE, &body) {
            from_flags.extend(standards(&FLAG_STD, &body));
            used.push(rel);
        }
    }
    // the flags say what the compiler is told; CMake may state a lower default
    let version = highest(from_flags).or_else(|| highest(from_cmake));
    (!used.is_empty()).then_some(Found { lang: "cpp", manifests: used, version, edition: None })
}

/// The languages of `project`, in the order Rust, Go, C++.
pub fn detect(project: &Path) -> Vec<Found> {
    let files = manifests(project);
    let of = |want: &str| files.iter().filter(|(_, n)| n == want).map(|(r, _)| r.clone()).collect::<Vec<_>>();
    let mut found = Vec::new();
    let cargo = of("Cargo.toml");
    if let Some(first) = cargo.first() {
        found.push(Found {
            lang: "rust",
            version: cargo_value(project, first, "rust-version").or_else(|| toolchain(project)),
            edition: cargo.iter().find_map(|c| cargo_value(project, c, "edition")),
            manifests: cargo,
        });
    }
    let gomod = of("go.mod");
    if let Some(first) = gomod.first() {
        let body = read_head(&project.join(first));
        let version = GO_LINE.get().and_then(|r| r.search(&body)).map(|m| m.group_str(1).to_owned());
        found.push(Found { lang: "go", version, edition: None, manifests: gomod });
    }
    found.extend(detect_cpp(project, &files));
    found
}

/// The version the pack rules are compared with; `None` = not stated.
pub fn version_of(project: &Path, lang: &str) -> Option<String> {
    detect(project).into_iter().find(|f| f.lang == lang)?.version
}

// ---------------------------------------------------------------- tools

struct Tool {
    name: &'static str,
    path: Option<PathBuf>,
    version: String,
}

/// A program given as a path or found on PATH.
pub(crate) fn find_program(word: &str) -> Option<PathBuf> {
    let p = Path::new(word);
    if p.is_file() { Some(fs::abspath(p)) } else { proc::which(word) }
}

fn first_line(program: &Path, argv: &[&str]) -> String {
    let opts = proc::Opts {
        cwd: Some(std::env::temp_dir()),
        env: vec![("GOTOOLCHAIN".into(), Some("local".into())), ("RUSTUP_AUTO_INSTALL".into(), Some("0".into()))],
        timeout: Some(Duration::from_secs(20)),
        stdin: None,
    };
    let Ok(o) = proc::run(program, argv, &opts) else { return "does not start".to_owned() };
    let all = [o.stdout, o.stderr].map(|b| String::from_utf8_lossy(&b).into_owned()).join("\n");
    let line = all.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("no version text");
    text::slice(line, 0, Some(100)).to_owned()
}

/// `given` = the path option; else the first of `names` on PATH.
fn tool(name: &'static str, given: Option<&str>, names: &[&str], argv: &[&str]) -> Tool {
    let path = match given {
        Some(g) => find_program(g),
        None => names.iter().find_map(|n| find_program(n)),
    };
    let version = path.as_ref().map_or_else(|| "not found".to_owned(), |p| first_line(p, argv));
    Tool { name, path, version }
}

/// C++ compilers to look for, `CXX` first.
pub(crate) fn compiler_names() -> Vec<String> {
    let own = std::env::var("CXX").ok().filter(|s| !s.is_empty());
    own.into_iter().chain(["c++", "g++", "clang++", "cl"].map(str::to_owned)).collect()
}

fn tools(lang: &str, a: &args::Args) -> Vec<Tool> {
    match lang {
        "rust" => vec![
            tool("cargo", a.value("cargo"), &["cargo"], &["--version"]),
            tool("clippy", a.value("cargo"), &["cargo"], &["clippy", "--version"]),
        ],
        "go" => vec![tool("go", a.value("go"), &["go"], &["version"])],
        _ => {
            let names = compiler_names();
            let names: Vec<&str> = names.iter().map(String::as_str).collect();
            vec![
                tool("compiler", a.value("cxx"), &names, &["--version"]),
                tool("clang-tidy", a.value("tidy"), &["clang-tidy"], &["--version"]),
            ]
        }
    }
}

fn version_text(f: &Found) -> String {
    match (f.lang, &f.version, &f.edition) {
        ("rust", v, e) => {
            let v = v.as_ref().map_or_else(|| "rust-version not stated".to_owned(), |v| format!("Rust {v}"));
            e.as_ref().map_or_else(|| v.clone(), |e| format!("{v}, edition {e}"))
        }
        ("go", Some(v), _) => format!("Go {v}"),
        ("cpp", Some(v), _) => format!("C++{v}"),
        ("cpp", None, _) => "standard not stated".to_owned(),
        _ => "version not stated".to_owned(),
    }
}

/// `q code lang-detect [--project DIR] …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let project = a.value("project").unwrap_or(".");
    if !Path::new(project).is_dir() {
        return Ok(usage_error(&format!("no folder {project}"), "pass the project folder with --project"));
    }
    let found = detect(Path::new(project));
    if a.flag("json") {
        let row = |f: &Found| {
            let tools: Vec<Value> = tools(f.lang, &a)
                .iter()
                .map(|t| {
                    let path = t.path.as_ref().map_or(Value::Null, |p| Value::from(p.to_string_lossy().into_owned()));
                    obj! {"name" => t.name, "path" => path, "version" => t.version.clone()}
                })
                .collect();
            let opt = |v: &Option<String>| v.clone().map_or(Value::Null, Value::from);
            obj! {
                "lang" => f.lang, "manifests" => f.manifests.clone(), "version" => opt(&f.version),
                "edition" => opt(&f.edition), "tools" => Value::Array(tools)
            }
        };
        let v = obj! {"project" => project, "languages" => Value::Array(found.iter().map(row).collect())};
        out::line(&pyjson::dumps(&v, pyjson::Opts::default()));
        return Ok(0);
    }
    if found.is_empty() {
        out::line(&format!("lang-detect: no Rust, Go or C++ project in {project}"));
        return Ok(0);
    }
    let names: Vec<&str> = found.iter().map(|f| f.lang).collect();
    out::line(&format!("lang-detect: {} in {project}", names.join(", ")));
    for f in &found {
        let more = f.manifests.len().saturating_sub(1);
        let more = if more > 0 { format!(" and {more} more") } else { String::new() };
        out::line(&format!("{}: {}{more}", f.lang, f.manifests.first().map_or("", String::as_str)));
        out::line(&format!("  version: {}", version_text(f)));
        let tools: Vec<String> = tools(f.lang, &a).iter().map(|t| format!("{}: {}", t.name, t.version)).collect();
        out::line(&format!("  tools: {}", tools.join("; ")));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Lab;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn rust_version_edition_and_workspace() {
        let lab = Lab::new(&[(
            "Cargo.toml",
            "[package]\nname = \"a\"\nedition = \"2021\" # x\nrust-version = \"1.75\"\n[dependencies]\nedition = \"no\"\n",
        )]);
        let f = &detect(lab.path())[0];
        assert_eq!((f.lang, f.version.as_deref(), f.edition.as_deref()), ("rust", Some("1.75"), Some("2021")));

        let lab = Lab::new(&[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n[workspace.package]\nrust-version = \"1.80\"\nedition = '2024'\n"),
            ("a/Cargo.toml", "[package]\nname = \"a\"\nrust-version.workspace = true\nedition = { workspace = true }\n"),
        ]);
        let f = &detect(lab.path())[0];
        assert_eq!((f.version.as_deref(), f.manifests.len()), (Some("1.80"), 2));
        let f = &detect(&lab.path().join("a"))[0];
        assert_eq!((f.version.as_deref(), f.edition.as_deref()), (Some("1.80"), Some("2024")));

        let lab = Lab::new(&[("Cargo.toml", "[package]\nname = \"a\"\n"), ("rust-toolchain.toml", "[toolchain]\nchannel = \"1.90.0\"\n")]);
        assert_eq!(version_of(lab.path(), "rust").as_deref(), Some("1.90.0"));
        lab.write("rust-toolchain.toml", "[toolchain]\nchannel = \"stable\"\n");
        assert_eq!(version_of(lab.path(), "rust"), None);
    }

    #[test]
    fn go_version_and_skipped_folders() {
        let lab = Lab::new(&[("svc/go.mod", "module x\n\ngo 1.21\n"), ("node_modules/a/go.mod", "go 1.1\n")]);
        let f = detect(lab.path());
        assert_eq!((f.len(), f[0].version.as_deref(), f[0].manifests.as_slice()), (1, Some("1.21"), &["svc/go.mod".to_owned()][..]));
    }

    #[test]
    fn cpp_standard_and_plain_c() {
        let std = |body: &str| {
            let lab = Lab::new(&[("CMakeLists.txt", body)]);
            detect(lab.path()).first().map(|f| f.version.clone())
        };
        assert_eq!(std("project(x)\nset(CMAKE_CXX_STANDARD 17)\n"), Some(Some("17".into())));
        assert_eq!(std("project(x LANGUAGES CXX)\ntarget_compile_features(x PUBLIC cxx_std_20)\n"), Some(Some("20".into())));
        assert_eq!(std("project(x VERSION 1.0)\n# set(CMAKE_CXX_STANDARD 11)\n"), Some(None));
        assert_eq!(std("project(x C)\n"), None);
        assert_eq!(std("project(x VERSION 1.0 LANGUAGES C)\n"), None);
        let lab = Lab::new(&[(
            "build/compile_commands.json",
            r#"[{"directory": "/b", "command": "g++ -std=gnu++2a -c ../a.cpp", "file": "../a.cpp"}]"#,
        )]);
        assert_eq!(version_of(lab.path(), "cpp").as_deref(), Some("2a"));
    }

    #[test]
    fn output_and_missing_tool() {
        let lab = Lab::new(&[("go.mod", "module x\ngo 1.22\n")]);
        let run = |extra: &[&str]| {
            let root = lab.path().to_string_lossy().into_owned();
            let argv: Vec<String> = ["--project", &root].iter().chain(extra).map(|s| (*s).to_owned()).collect();
            crate::testing::capture(|| qlib::err::finish(main(&argv)))
        };
        let (o, _, c) = run(&["--go", "no-such-go"]);
        let lines: Vec<&str> = o.lines().collect();
        assert_eq!((c, lines.len()), (0, 4), "{o}");
        assert!(lines[0].starts_with("lang-detect: go in "));
        assert_eq!(lines[1..], ["go: go.mod", "  version: Go 1.22", "  tools: go: not found"]);
        let v = pyjson::loads(&run(&["--json", "--go", "no-such-go"]).0).unwrap();
        assert!(v["languages"][0]["tools"][0]["path"].is_null());
        let argv = ["--project".to_owned(), lab.path().join("none").to_string_lossy().into_owned()];
        assert_eq!(crate::testing::capture(|| qlib::err::finish(main(&argv))).2, 2);
        let empty = Lab::new(&[]);
        let argv = ["--project".to_owned(), empty.path().to_string_lossy().into_owned()];
        let (o, _, c) = crate::testing::capture(|| qlib::err::finish(main(&argv)));
        assert!(o.starts_with("lang-detect: no Rust, Go or C++ project") && c == 0);
    }
}
