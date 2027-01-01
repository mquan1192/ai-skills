//! Which parts a project has: the packages that its manifests name; where there are none, or one holds nearly everything,
//! the folders that hold the most files.

use crate::core::{Store, safe_path};
use crate::rx;
use qlib::pyjson::{self, Value};
use qlib::xml;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// Files that name a package. In one folder the first of them counts.
const MANIFESTS: [&str; 8] = ["Cargo.toml", "package.json", "go.mod", "pom.xml", "build.gradle", "build.gradle.kts", "pyproject.toml", "composer.json"];
/// A manifest beyond this size is none.
const MAX_MANIFEST: u64 = 1 << 20;
/// A part with fewer files is not divided.
const DIVIDE_FROM: usize = 4;
/// Parts that a map can hold; the smallest beyond it are one part.
const MOST: usize = 80;

/// What a manifest says about its folder.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Manifest {
    pub file: String,
    pub name: String,
    pub about: String,
    /// Names of packages that this one asks for, inside and outside of the project.
    pub needs: Vec<String>,
    /// The same, for its tests only.
    pub tests_need: Vec<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Part {
    /// Its folder, `.` for the project itself.
    pub dir: String,
    /// The folder below which its files differ.
    base: String,
    /// Places in the list of files.
    pub files: Vec<usize>,
    pub manifest: Option<Manifest>,
}

/// The text between the first pair of quotes.
fn quoted(text: &str) -> Option<&str> {
    let at = text.find(['"', '\''])?;
    let mark = text.get(at..)?.chars().next()?;
    text.get(at + 1..)?.split(mark).next()
}

/// `Cargo.toml` and `pyproject.toml`, as far as names go.
fn toml(text: &str) -> Manifest {
    let mut out = Manifest::default();
    let mut section = "";
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.split('#').next().unwrap_or("").trim().trim_matches(['[', ']', ' ']);
            // `[dependencies.core]`
            if let Some((list, name)) = section.rsplit_once('.').and_then(|(t, name)| Some((asked(&mut out, t)?, name))) {
                list.push(name.trim_matches(['"', '\'']).to_owned());
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=').filter(|_| !line.starts_with('#')) else { continue };
        let key = key.trim().trim_matches(['"', '\'']);
        match (section, key) {
            ("package" | "project" | "tool.poetry", "name") => out.name = quoted(value).unwrap_or("").to_owned(),
            ("package" | "project" | "tool.poetry", "description") => out.about = quoted(value).unwrap_or("").to_owned(),
            (section, key) => {
                if let Some(list) = asked(&mut out, section) {
                    list.push(renamed(value).unwrap_or_else(|| key.split('.').next().unwrap_or(key)).to_owned());
                }
            }
        }
    }
    out
}

/// The list that a section of `Cargo.toml` fills.
fn asked<'a>(m: &'a mut Manifest, section: &str) -> Option<&'a mut Vec<String>> {
    let named = section.ends_with("dependencies") && !section.starts_with("workspace");
    named.then_some(if section.ends_with("dev-dependencies") { &mut m.tests_need } else { &mut m.needs })
}

/// `core = { package = "app-core", path = "…" }`: the real name.
fn renamed(value: &str) -> Option<&str> {
    value.split_once("package").and_then(|(_, rest)| quoted(rest.trim_start().strip_prefix('=')?))
}

/// The names that a workspace gives to packages of another name; its members ask with `core.workspace = true`.
fn workspace_names(text: &str) -> Vec<(String, String)> {
    let inside = text.lines().map(str::trim).skip_while(|l| *l != "[workspace.dependencies]").skip(1).take_while(|l| !l.starts_with('['));
    let named = |line: &str| line.split_once('=').and_then(|(key, value)| Some((key.trim().to_owned(), renamed(value)?.to_owned())));
    inside.filter(|l| !l.starts_with('#')).filter_map(named).collect()
}

fn json(text: &str) -> Manifest {
    let Some(Value::Object(m)) = pyjson::loads(text.trim_start_matches('\u{feff}')).ok() else { return Manifest::default() };
    let word = |key: &str| m.get(key).and_then(Value::as_str).unwrap_or("").to_owned();
    let needs = ["dependencies", "peerDependencies", "optionalDependencies", "require"];
    let needs = needs.iter().filter_map(|k| m.get(*k)?.as_object()).flat_map(|d| d.keys().cloned()).collect();
    Manifest { name: word("name"), about: word("description"), needs, ..Manifest::default() }
}

fn go(text: &str) -> Manifest {
    let words = |line: &str| line.trim().trim_start_matches("require ").split_whitespace().next().unwrap_or("").to_owned();
    let name = text.lines().find_map(|l| l.trim().strip_prefix("module ")).map(|m| m.trim().trim_matches('"').to_owned());
    Manifest { name: name.unwrap_or_default(), needs: text.lines().map(words).filter(|w| w.contains('/')).collect(), ..Manifest::default() }
}

fn pom(text: &str) -> Manifest {
    let Ok(doc) = xml::parse(text) else { return Manifest::default() };
    let root = doc.root_element();
    let child = |of: roxmltree::Node<'_, '_>, name: &str| {
        let found = of.children().find(|c| c.tag_name().name() == name);
        found.and_then(|c| c.text()).unwrap_or("").trim().to_owned()
    };
    let needs = root.children().filter(|c| c.tag_name().name() == "dependencies").flat_map(|d| d.children()).filter(|d| d.is_element());
    Manifest { name: child(root, "artifactId"), about: child(root, "description"), needs: needs.map(|d| child(d, "artifactId")).collect(), ..Manifest::default() }
}

/// `project(":app:core")` of a Gradle file, as the folder `app/core`.
fn gradle(text: &str, dir: &str) -> Manifest {
    let needs = text.split("project(").skip(1).filter_map(|rest| quoted(rest.split(')').next()?));
    let needs = needs.filter(|n| n.starts_with(':')).map(|n| n.trim_matches(':').replace(':', "/")).collect();
    Manifest { name: rx::basename(dir).to_owned(), needs, ..Manifest::default() }
}

/// `<ProjectReference Include="..\Core\Core.csproj" />`
fn csproj(text: &str, path: &str) -> Manifest {
    let needs = text.split("<ProjectReference").skip(1).filter_map(|rest| quoted(rest.split_once("Include")?.1));
    Manifest { name: rx::stem(path).to_owned(), needs: needs.map(|n| rx::stem(&rx::slashes(n)).to_owned()).collect(), ..Manifest::default() }
}

fn read(store: &Store, dir: &str, file: &str) -> Option<String> {
    let path = safe_path(&store.root, &rx::join(dir, file)).ok()?;
    std::fs::metadata(&path).ok().filter(|m| m.is_file() && m.len() <= MAX_MANIFEST)?;
    std::fs::read_to_string(path).ok()
}

/// The manifest of a folder. One without a name (a list of members, a list of tools) makes no part.
fn manifest(store: &Store, dir: &str, dotnet: bool) -> Option<Manifest> {
    let read = |file: &str| read(store, dir, file);
    let named = |file: &str, text: &str| {
        let found = match file {
            "Cargo.toml" | "pyproject.toml" => toml(text),
            "go.mod" => go(text),
            "pom.xml" => pom(text),
            f if f.starts_with("build.gradle") => gradle(text, dir),
            f if rx::suffix_fold(f) == ".csproj" => csproj(text, f),
            _ => json(text),
        };
        (!found.name.is_empty() && found.name != ".").then(|| Manifest { file: file.to_owned(), ..found })
    };
    let project = || {
        let mut names: Vec<String> = std::fs::read_dir(store.root.join(dir)).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.retain(|n| rx::suffix_fold(n) == ".csproj");
        names.sort();
        names.into_iter().next()
    };
    let found = MANIFESTS.iter().find_map(|f| named(f, &read(f)?));
    found.or_else(|| project().filter(|_| dotnet).and_then(|f| named(&f, &read(&f)?)))
}

/// The manifests in the folders above these files.
pub fn manifests(store: &Store, files: &[String]) -> BTreeMap<String, Manifest> {
    let mut dirs: BTreeMap<String, bool> = BTreeMap::new();
    for path in files {
        let mut dir = rx::parent(path);
        *dirs.entry(dir.clone()).or_default() |= rx::suffix_fold(path) == ".cs";
        while dir != "." {
            dir = rx::parent(&dir);
            dirs.entry(dir.clone()).or_default();
        }
    }
    let other: Vec<(String, String)> = dirs.keys().filter_map(|dir| read(store, dir, "Cargo.toml")).flat_map(|text| workspace_names(&text)).collect();
    let mut found: BTreeMap<String, Manifest> = dirs.into_iter().filter_map(|(dir, dotnet)| manifest(store, &dir, dotnet).map(|m| (dir, m))).collect();
    for m in found.values_mut().filter(|m| m.file == "Cargo.toml") {
        for (name, real) in &other {
            for list in [&mut m.needs, &mut m.tests_need] {
                if list.contains(name) {
                    list.push(real.clone());
                }
            }
        }
    }
    found
}

/// The folder among `dirs` that holds a file, the deepest one. A path of another place (`/etc/x`) has none.
pub fn owner<'a>(path: &str, dirs: &'a BTreeSet<String>) -> Option<&'a String> {
    let mut dir = rx::parent(path);
    loop {
        if let Some(found) = dirs.get(&dir) {
            return Some(found);
        }
        let above = rx::parent(&dir);
        if above == dir {
            return None;
        }
        dir = above;
    }
}

/// The folder directly below `base` that holds a file; nothing for a file in `base` itself.
fn child(base: &str, path: &str) -> Option<String> {
    let rest = if base == "." { path } else { path.strip_prefix(base)?.strip_prefix('/')? };
    rest.split_once('/').map(|(first, _)| rx::join(base, first))
}

/// The deepest folder that holds all these files.
fn common<'a>(mut files: impl Iterator<Item = &'a String>) -> String {
    let mut out = files.next().map_or_else(|| ".".to_owned(), |f| rx::parent(f));
    for path in files {
        while out != "." && !path.strip_prefix(out.as_str()).is_some_and(|rest| rest.starts_with('/')) {
            out = rx::parent(&out);
        }
    }
    out
}

/// The parts of a list of files. A part that holds too much of it is divided by its folders, up to `most` parts.
pub fn divide(files: &[String], mut manifests: BTreeMap<String, Manifest>, most: usize) -> Vec<Part> {
    let mut bounds: BTreeSet<String> = manifests.keys().cloned().collect();
    bounds.insert(".".into());
    let mut found: BTreeMap<String, Part> = BTreeMap::new();
    for (i, path) in files.iter().enumerate() {
        let Some(dir) = owner(path, &bounds) else { continue };
        let new = || Part { dir: dir.clone(), base: dir.clone(), files: Vec::new(), manifest: manifests.remove(dir) };
        found.entry(dir.clone()).or_insert_with(new).files.push(i);
    }
    let mut parts: Vec<Part> = found.into_values().collect();
    let mut whole: HashSet<String> = HashSet::new();
    loop {
        // with many parts already, only one that is half of the project hides something
        let share = if parts.len() < 6 { 30 } else { 50 };
        let large = |p: &&mut Part| p.files.len() >= DIVIDE_FROM && p.files.len() * 100 > files.len() * share && !whole.contains(&p.dir);
        let room = most.saturating_sub(parts.len());
        let Some(part) = parts.iter_mut().filter(large).max_by_key(|p| (p.files.len(), Reverse(p.dir.clone()))) else { break };
        let (mut below, mut rest): (BTreeMap<String, Vec<usize>>, Vec<usize>) = Default::default();
        for i in std::mem::take(&mut part.files) {
            match files.get(i).and_then(|path| child(&part.base, path)) {
                Some(dir) => below.entry(dir).or_default().push(i),
                None => rest.push(i),
            }
        }
        if rest.is_empty() && below.len() == 1 {
            // `src/main/java/com/…`: nothing to choose from on the way
            if let Some((dir, list)) = below.pop_first() {
                part.base.clone_from(&dir);
                part.files = list;
                if part.manifest.is_none() {
                    part.dir = dir;
                }
            }
            continue;
        }
        let mut list: Vec<(String, Vec<usize>)> = below.into_iter().collect();
        list.sort_by_key(|x| (Reverse(x.1.len()), x.0.clone()));
        let keep = list.iter().take(room).take_while(|x| x.1.len() * 50 >= files.len()).count();
        rest.extend(list.split_off(keep).into_iter().flat_map(|x| x.1));
        // a package with nothing in its own folder is the folder that holds most of its code (`src`)
        let heir = list.first().filter(|x| rest.is_empty() && x.1.len() * 2 > list.iter().map(|y| y.1.len()).sum());
        let mut heir = heir.and_then(|x| Some((x.0.clone(), part.manifest.take()?)));
        part.files = rest;
        whole.insert(part.dir.clone());
        let mut named = |dir: &str| heir.take_if(|h| h.0 == dir).map(|h| h.1);
        parts.extend(list.into_iter().map(|(dir, files)| Part { base: dir.clone(), manifest: named(&dir), dir, files }));
        parts.retain(|p| !p.files.is_empty());
    }
    let taken: HashSet<String> = parts.iter().map(|p| p.dir.clone()).collect();
    for part in parts.iter_mut().filter(|p| p.manifest.is_none()) {
        // what is left of the project in one folder is that folder
        let common = common(part.files.iter().filter_map(|i| files.get(*i)));
        if !taken.contains(&common) {
            part.dir = common;
        }
    }
    if parts.len() > MOST {
        parts.sort_by_key(|p| (Reverse(p.files.len()), p.dir.clone()));
        let small: Vec<usize> = parts.split_off(MOST - 1).into_iter().flat_map(|p| p.files).collect();
        match parts.iter_mut().find(|p| p.dir == ".") {
            Some(root) => root.files.extend(small),
            None => parts.push(Part { dir: ".".into(), base: ".".into(), files: small, manifest: None }),
        }
    }
    parts.sort_by(|a, b| a.dir.cmp(&b.dir));
    parts
}

/// What to call each part: the name of its package, else its folder; the whole path when two would be called the same.
pub fn names(parts: &[Part], project: &str) -> Vec<String> {
    let short = |p: &Part| match &p.manifest {
        Some(m) => m.name.clone(),
        None if p.dir == "." => project.to_owned(),
        None => rx::basename(&p.dir).to_owned(),
    };
    let all: Vec<String> = parts.iter().map(short).collect();
    let twice = |name: &String| all.iter().filter(|n| *n == name).count() > 1;
    all.iter().zip(parts).map(|(name, p)| if twice(name) && p.dir != "." { p.dir.clone() } else { name.clone() }).collect()
}

/// What the manifests say about one part using another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    Yes,
    /// Only for its tests.
    Tests,
    /// They could say so and do not. Code can still reach over by a path.
    No,
    /// They do not say so, and without that the code would not build.
    Never,
    /// They say nothing about such a pair.
    Silent,
}

pub fn asks(part: &Part, other: &Part) -> Asks {
    let (Some(a), Some(b)) = (&part.manifest, &other.manifest) else { return Asks::Silent };
    if !same_kind(a, b) {
        return Asks::Silent;
    }
    let plain = |n: &str| n.replace('-', "_");
    let folder = |n: &String| a.file.starts_with("build.gradle") && (other.dir == *n || other.dir.ends_with(&format!("/{n}")));
    let names = |list: &[String]| list.iter().any(|n| plain(n) == plain(&b.name) || folder(n));
    match a.file.as_str() {
        _ if names(&a.needs) => Asks::Yes,
        _ if names(&a.tests_need) => Asks::Tests,
        "Cargo.toml" => Asks::Never,
        _ => Asks::No,
    }
}

/// Would the manifest of `a` name `b` if it used it?
fn same_kind(a: &Manifest, b: &Manifest) -> bool {
    let kind = |m: &Manifest| if m.file.starts_with("build.gradle") { "gradle".to_owned() } else { rx::suffix_fold(&m.file) + rx::stem(&m.file) };
    let dotnet = |m: &Manifest| rx::suffix_fold(&m.file) == ".csproj";
    kind(a) == kind(b) || dotnet(a) && dotnet(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(list: &[(&str, usize)]) -> Vec<String> {
        list.iter().flat_map(|(dir, n)| (0..*n).map(move |i| format!("{dir}/f{i}.py"))).collect()
    }

    fn dirs(parts: &[Part]) -> Vec<(&str, usize)> {
        parts.iter().map(|p| (p.dir.as_str(), p.files.len())).collect()
    }

    fn named(name: &str, file: &str, needs: &[&str]) -> Manifest {
        Manifest { file: file.into(), name: name.into(), needs: needs.iter().map(|n| (*n).to_owned()).collect(), ..Manifest::default() }
    }

    #[test]
    fn manifests_say_what_they_hold() {
        let cargo = toml("[package]\nname = \"app-core\" # x\ndescription = 'Rules'\n[dependencies]\nlog.workspace = true\nbase = { package = \"app-base\", path = \"..\" }\n\
                          [dependencies.net]\nversion = \"1\"\n[dev-dependencies]\nprobe = \"1\"\n[workspace.dependencies]\nfar = \"1\"\n");
        assert_eq!((cargo.name.as_str(), cargo.about.as_str()), ("app-core", "Rules"));
        assert_eq!((cargo.needs, cargo.tests_need), (vec!["log".to_owned(), "app-base".to_owned(), "net".to_owned()], vec!["probe".to_owned()]));
        let shared = "[workspace]\n[workspace.dependencies]\nlog = \"1\"\ncore = { package = \"app-core\", path = \"core\" }\n[profile.release]\nlto = true\n";
        assert_eq!(workspace_names(shared), [("core".to_owned(), "app-core".to_owned())]);
        assert_eq!(toml("[workspace]\nmembers = [\"a\"]\n").name, "");
        let package = json(r#"{"name": "@shop/api", "description": "API", "dependencies": {"@shop/core": "*"}, "devDependencies": {"lint": "1"}}"#);
        assert_eq!((package.name.as_str(), package.needs.as_slice()), ("@shop/api", ["@shop/core".to_owned()].as_slice()));
        assert_eq!(json("not json").name, "");
        let go = go("module example.com/shop\n\ngo 1.25\n\nrequire (\n\texample.com/core v1.0.0\n)\nrequire example.com/log v1\n");
        assert_eq!((go.name.as_str(), go.needs), ("example.com/shop", vec!["example.com/core".to_owned(), "example.com/log".to_owned()]));
        let pom = pom("<project><artifactId>web</artifactId><description>Site</description><dependencies><dependency><artifactId>core</artifactId></dependency></dependencies></project>");
        assert_eq!((pom.name.as_str(), pom.about.as_str(), pom.needs), ("web", "Site", vec!["core".to_owned()]));
        assert_eq!(gradle("implementation(project(\":app:core\"))\nimplementation(\"x:y:1\")", "app/web").needs, ["app/core"]);
        assert_eq!(csproj("<ProjectReference Include=\"..\\Core\\Core.csproj\" />", "Web.csproj").needs, ["Core"]);
    }

    #[test]
    fn one_large_folder_is_divided_and_a_long_way_down_is_skipped() {
        let files = paths(&[("src/main/app/orders", 5), ("src/main/app/stock", 4), ("src/main/app", 2)]);
        assert_eq!(dirs(&divide(&files, BTreeMap::new(), 24)), [("src/main/app", 2), ("src/main/app/orders", 5), ("src/main/app/stock", 4)]);
        // nothing to divide
        assert_eq!(dirs(&divide(&paths(&[("src", 30)]), BTreeMap::new(), 24)), [("src", 30)]);
        assert!(divide(&[], BTreeMap::new(), 24).is_empty());
    }

    #[test]
    fn packages_are_parts_and_every_file_has_one() {
        let files = paths(&[("crates/a/src", 6), ("crates/b/src", 5), ("crates/c/src", 5), ("crates/c/src/deep", 4), ("tools", 3)]);
        let found = ["a", "b", "c"].map(|n| (format!("crates/{n}"), named(n, "Cargo.toml", &[])));
        let parts = divide(&files, BTreeMap::from(found), 24);
        assert_eq!(parts.iter().map(|p| p.files.len()).sum::<usize>(), files.len());
        assert_eq!(names(&parts, "shop"), ["a", "b", "c", "deep", "tools"]);
    }

    #[test]
    fn a_package_keeps_its_name_when_its_code_is_in_one_folder() {
        let files = paths(&[("src", 6), ("tools/icon", 3)]);
        let parts = divide(&files, BTreeMap::from([(".".to_owned(), named("shop", "Cargo.toml", &[]))]), 24);
        assert_eq!((dirs(&parts), names(&parts, "x")), (vec![("src", 6), ("tools/icon", 3)], vec!["shop".to_owned(), "icon".to_owned()]));
    }

    #[test]
    fn too_many_folders_leave_the_rest_together() {
        let many: Vec<String> = (0..200).flat_map(|i| (0..3).map(move |k| format!("pkg/p{i:03}/f{k}.py"))).collect();
        let parts = divide(&many, BTreeMap::new(), 24);
        assert!(parts.len() <= 24, "{}", parts.len());
        assert_eq!(parts.iter().map(|p| p.files.len()).sum::<usize>(), 600);
        let found = (0..200).map(|i| (format!("pkg/p{i:03}"), named(&format!("p{i:03}"), "package.json", &[]))).collect();
        let parts = divide(&many, found, 24);
        assert_eq!((parts.len(), parts.iter().map(|p| p.files.len()).sum::<usize>()), (MOST, 600));
    }

    #[test]
    fn a_manifest_asks_for_a_part_of_its_own_kind() {
        let part = |dir: &str, m: Manifest| Part { dir: dir.into(), manifest: Some(m), ..Part::default() };
        let web = part("web", named("web", "Cargo.toml", &["app_core"]));
        let core = part("core", named("app-core", "Cargo.toml", &[]));
        assert_eq!((asks(&web, &core), asks(&core, &web)), (Asks::Yes, Asks::Never));
        assert_eq!(asks(&web, &part("core", named("app-core", "package.json", &[]))), Asks::Silent);
        let probe = Manifest { tests_need: vec!["app-core".into()], ..named("probe", "Cargo.toml", &[]) };
        assert_eq!(asks(&part("probe", probe), &core), Asks::Tests);
        let site = |name: &str| part(name, named(name, "package.json", &[]));
        assert_eq!(asks(&site("a"), &site("b")), Asks::No);
        let app = part("app/web", named("web", "build.gradle.kts", &["app/core"]));
        assert_eq!(asks(&app, &part("app/core", named("core", "build.gradle", &[]))), Asks::Yes);
    }

    #[test]
    fn a_path_of_another_place_has_no_part() {
        let dirs = BTreeSet::from([".".to_owned(), "src".to_owned()]);
        assert_eq!(owner("src/a/b.py", &dirs), Some(&"src".to_owned()));
        assert_eq!(owner("b.py", &dirs), Some(&".".to_owned()));
        assert_eq!((owner("/etc/app/x", &dirs), owner("/", &dirs)), (None, None));
    }

    #[test]
    fn two_parts_of_one_name_show_their_folder() {
        let parts: Vec<Part> = ["a/api", "b/api", "."].iter().map(|d| Part { dir: (*d).into(), ..Part::default() }).collect();
        assert_eq!(names(&parts, "shop"), ["a/api", "b/api", "shop"]);
    }
}
