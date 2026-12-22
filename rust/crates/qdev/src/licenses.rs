//! `qdev licenses --out <file>`: the licence texts that go with the programs `q-windows-x64.exe` and `q-linux-x64`.
//!
//! Reads `cargo metadata` for both release targets, walks the normal dependencies of the crate `q` and takes the
//! licence files out of the crate sources that cargo has on this machine (no network). Equal texts are written once,
//! with every crate they belong to. A crate without a licence file is an error: its text must be found by hand first.
//! The standard library's own list comes from the Rust toolchain. The file holds e-mail addresses of authors, so it is
//! a release asset and never part of the repository.

use crate::repo_lib;
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{out, proc};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

pub const TARGETS: [&str; 2] = ["x86_64-unknown-linux-musl", "x86_64-pc-windows-msvc"];
const NAMES: [&str; 6] = ["license", "licence", "copying", "notice", "unlicense", "copyright"];

static OPTS: &[Opt] = &[
    Opt::value("root").help("repository root"),
    Opt::value("out").help("file to write, outside the repository"),
];
static SPEC: Spec = Spec::new("qdev licenses", OPTS, &[]);

const MUSL: &str = "The Linux program contains musl libc.

Copyright © 2005-2020 Rich Felker, et al.

Permission is hereby granted, free of charge, to any person obtaining
a copy of this software and associated documentation files (the
\"Software\"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to
permit persons to whom the Software is furnished to do so, subject to
the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT.
IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT,
TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
";
const SQLITE: &str = "Both programs contain SQLite (https://sqlite.org/copyright.html): the authors have dedicated the code to the
public domain.
";

struct Crate {
    name: String,
    license: String,
    folder: PathBuf,
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

fn cargo(root: &Path, program: &str, args: &[&str]) -> Result<String, QErr> {
    let found = proc::which(program).ok_or_else(|| QErr::failed(format!("licenses: {program} is not on PATH")))?;
    let run = proc::run(&found, args, &proc::Opts { cwd: Some(root.to_path_buf()), ..proc::Opts::default() })?;
    if run.code != Some(0) {
        let why = String::from_utf8_lossy(&run.stderr).into_owned();
        return Err(QErr::failed(format!("licenses: {program} failed: {}", why.trim())));
    }
    Ok(String::from_utf8_lossy(&run.stdout).into_owned())
}

/// The crates linked into `q`: normal dependencies only, without build tools and tests.
fn linked(meta: &Value) -> Vec<Crate> {
    let nodes = meta.get("resolve").map_or(&[][..], |r| list(r, "nodes"));
    let next = |id: &str| -> Vec<String> {
        let Some(node) = nodes.iter().find(|n| text(n, "id") == id) else { return Vec::new() };
        let normal = |d: &&Value| list(d, "dep_kinds").iter().any(|k| k.get("kind").is_none_or(Value::is_null));
        list(node, "deps").iter().filter(normal).map(|d| text(d, "pkg").to_owned()).collect()
    };
    let packages = list(meta, "packages");
    let start = packages.iter().find(|p| text(p, "name") == "q").map(|p| text(p, "id").to_owned());
    let mut todo: Vec<String> = start.into_iter().collect();
    let mut seen = BTreeSet::new();
    while let Some(id) = todo.pop() {
        if seen.insert(id.clone()) {
            todo.extend(next(&id));
        }
    }
    let foreign = packages.iter().filter(|p| seen.contains(text(p, "id")) && p.get("source").is_some_and(|s| !s.is_null()));
    foreign
        .map(|p| Crate {
            name: format!("{} {}", text(p, "name"), text(p, "version")),
            license: text(p, "license").to_owned(),
            folder: Path::new(text(p, "manifest_path")).parent().map(Path::to_path_buf).unwrap_or_default(),
        })
        .collect()
}

fn licence_files(folder: &Path) -> Vec<PathBuf> {
    let names = repo_lib::list_dir(folder);
    let wanted = names.iter().filter(|n| NAMES.iter().any(|w| n.to_lowercase().starts_with(w)));
    wanted.map(|n| folder.join(n)).filter(|p| p.is_file()).collect()
}

fn read(path: &Path) -> Result<String, QErr> {
    let bytes = std::fs::read(path).map_err(|e| QErr::failed(format!("licenses: cannot read a licence file: {e}")))?;
    Ok(String::from_utf8_lossy(&bytes).replace("\r\n", "\n").trim_end().to_owned() + "\n")
}

/// The visible text of a page of the Rust toolchain.
fn plain(html: &str) -> String {
    let body = html.split_once("<body").map_or(html, |(_, b)| b);
    let mut text = String::new();
    let mut inside = false;
    for c in format!("<body{body}").chars() {
        match c {
            '<' => inside = true,
            '>' if inside => inside = false,
            _ if !inside => text.push(c),
            _ => {}
        }
    }
    let text = text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    let mut lines: Vec<&str> = Vec::new();
    for line in text.lines().map(str::trim_end) {
        if !line.trim().is_empty() || lines.last().is_some_and(|l| !l.is_empty()) {
            lines.push(if line.trim().is_empty() { "" } else { line });
        }
    }
    lines.join("\n")
}

pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(args) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    let Some(target) = args.value("out").filter(|p| !p.is_empty()) else {
        return Err(QErr::usage("licenses: --out <file> is needed"));
    };
    let root = repo_lib::repo_root(args.value("root"));
    let mut crates: BTreeMap<String, Crate> = BTreeMap::new();
    for system in TARGETS {
        let words = ["metadata", "--format-version", "1", "--locked", "--manifest-path", "rust/Cargo.toml", "--filter-platform", system];
        let meta = pyjson::loads(&cargo(&root, "cargo", &words)?)?;
        crates.extend(linked(&meta).into_iter().map(|c| (c.name.clone(), c)));
    }
    if crates.is_empty() {
        return Err(QErr::failed("licenses: no crate found"));
    }
    let mut texts: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for c in crates.values() {
        let files = licence_files(&c.folder);
        if files.is_empty() {
            return Err(QErr::failed(format!("licenses: {} has no licence file in its source", c.name)));
        }
        for file in files {
            let owners = texts.entry(read(&file)?).or_default();
            if !owners.contains(&c.name.as_str()) {
                owners.push(&c.name);
            }
        }
    }
    let sysroot = cargo(&root, "rustc", &["--print", "sysroot"])?;
    let docs = Path::new(sysroot.trim()).join("share").join("doc").join("rust");
    let std_page = ["COPYRIGHT-library.html", "COPYRIGHT.html"].iter().map(|n| docs.join(n)).find(|p| p.is_file());
    let std_page = std_page.ok_or_else(|| QErr::failed("licenses: the toolchain has no COPYRIGHT-library.html"))?;

    let line = "=".repeat(100);
    let mut doc = format!(
        "Third-party licences of the program q (Q Kit)\n\nQ Kit itself: Apache License 2.0, https://github.com/mquan1192/ai-skills\n\
         The programs q-windows-x64.exe and q-linux-x64 are linked from the {} crates below, SQLite, the Rust standard\n\
         library and, on Linux, musl libc.\n\n",
        crates.len()
    );
    for c in crates.values() {
        doc.push_str(&format!("{:<40} {}\n", c.name, c.license));
    }
    doc.push_str(&format!("\n{line}\n{SQLITE}\n{line}\n{MUSL}"));
    for (body, owners) in &texts {
        doc.push_str(&format!("\n{line}\n{}\n\n{body}", owners.join(", ")));
    }
    doc.push_str(&format!("\n{line}\nThe Rust standard library\n\n{}\n", plain(&read(&std_page)?)));
    std::fs::write(target, doc.as_bytes()).map_err(|e| QErr::failed(format!("licenses: cannot write {target}: {e}")))?;
    out::line(&format!("licenses: OK - {} crate(s), {} text(s), {} bytes", crates.len(), texts.len(), doc.len()));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_normal_dependencies_count() {
        let meta = pyjson::loads(
            r#"{"packages": [
              {"name": "q", "version": "1", "id": "q", "source": null, "license": "x", "manifest_path": "/a/q/Cargo.toml"},
              {"name": "in", "version": "2", "id": "in", "source": "reg", "license": "MIT", "manifest_path": "/a/in/Cargo.toml"},
              {"name": "tool", "version": "3", "id": "tool", "source": "reg", "license": "MIT", "manifest_path": "/a/t/Cargo.toml"}],
             "resolve": {"nodes": [{"id": "q", "deps": [
               {"pkg": "in", "dep_kinds": [{"kind": null}]}, {"pkg": "tool", "dep_kinds": [{"kind": "build"}]}]},
               {"id": "in", "deps": []}, {"id": "tool", "deps": []}]}}"#,
        )
        .unwrap();
        let names: Vec<String> = linked(&meta).into_iter().map(|c| c.name).collect();
        assert_eq!(names, ["in 2"]);
    }

    #[test]
    fn page_text() {
        assert_eq!(plain("<head><title>x</title></head><body>\n<p>A &amp; B</p>\n\n\n<b>c</b> &lt;d&gt;</body>"), "A & B\n\nc <d>");
    }
}
