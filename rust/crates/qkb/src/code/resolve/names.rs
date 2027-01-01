//! Names that only a manifest or an `export` line tells: how a package of the project is called when it is imported, which
//! packages are libraries, and what a file gives as its default.

use super::*;
use qlib::pyjson::Value;
use std::collections::BTreeSet;

/// The crates of the project by the name that code uses.
#[derive(Default)]
pub struct Crates {
    /// `app_core` → the first part of the module path of its files.
    pub names: HashMap<String, String>,
    /// A crate without a readable `Cargo.toml`: its name is a guess, so an unknown name proves nothing.
    guessed: bool,
}

impl Crates {
    /// Is a path that starts like this certainly not of the project?
    pub fn outside(&self, first: &str) -> bool {
        !self.names.contains_key(first) && (!self.guessed || matches!(first, "std" | "core" | "alloc" | "proc_macro" | "test"))
    }
}

/// `name = "x"` of `[package]` and `[lib]`, and dependencies that get another name: `x = { package = "y" }`.
#[derive(Debug, Default, PartialEq, Eq)]
struct CargoNames {
    package: String,
    lib: String,
    renamed: Vec<(String, String)>,
    /// The same in `[workspace.dependencies]`, for the crates below.
    shared: Vec<(String, String)>,
}

/// The value of the key `package` in `{ path = "../packages/core", package = "app-core" }`.
fn package_key(table: &str) -> Option<&str> {
    let mut quoted = None;
    for (i, c) in table.char_indices() {
        match (quoted, c) {
            (Some(q), _) => quoted = Some(q).filter(|q| *q != c),
            (None, '"' | '\'') => quoted = Some(c),
            (None, '=') if table.get(..i).and_then(|h| h.rsplit(['{', ',']).next()).is_some_and(|key| key.trim() == "package") => return table.get(i + 1..),
            _ => {}
        }
    }
    None
}

fn cargo_names(text: &str) -> CargoNames {
    let mut out = CargoNames::default();
    let mut section = "";
    let value = |text: &str| text.trim().split(['"', '\'']).nth(1).unwrap_or("").replace('-', "_");
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line.trim_matches(['[', ']', ' ']);
            continue;
        }
        let Some((key, rest)) = line.split_once('=') else { continue };
        let key = key.trim().trim_matches('"');
        if section == "package" && key == "name" {
            out.package = value(rest);
        } else if section == "lib" && key == "name" {
            out.lib = value(rest);
        } else {
            // `x = { package = "y" }`, or `package = "y"` below `[dependencies.x]`
            let (table, name, of) = match section.rsplit_once('.') {
                Some((table, name)) if table.ends_with("dependencies") && key == "package" => (table, name.trim_matches('"'), Some(rest)),
                _ if section.ends_with("dependencies") => (section, key, package_key(rest)),
                _ => continue,
            };
            let list = if table.starts_with("workspace.") { &mut out.shared } else { &mut out.renamed };
            list.extend(of.map(|of| (name.replace('-', "_"), value(of))));
        }
    }
    out
}

/// The packages of a JavaScript or TypeScript project.
#[derive(Default)]
pub struct JsNames {
    /// `(name, folder)`
    own: Vec<(String, String)>,
    libraries: HashSet<String>,
    /// Folders and files of the project by name.
    parts: HashSet<String>,
}

/// `@acme/shared` of `@acme/shared/dates`
fn package_of(module: &str) -> &str {
    let cut = module.match_indices('/').nth(usize::from(module.starts_with('@'))).map_or(module.len(), |x| x.0);
    module.get(..cut).unwrap_or(module)
}

impl JsNames {
    /// The folder of a package of the project, and what the import names below it.
    pub fn package<'m>(&self, module: &'m str) -> Option<(&str, &'m str)> {
        let name = package_of(module);
        let dir = self.own.iter().find(|p| p.0 == name)?;
        Some((&dir.1, module.get(name.len()..).unwrap_or("").trim_start_matches('/')))
    }

    /// Does a `package.json` ask for it, as something from outside of the project?
    pub fn library(&self, module: &str) -> bool {
        module.starts_with("node:") || self.libraries.contains(package_of(module))
    }
}

/// What the files give as their default, and who imports it.
#[derive(Default)]
pub struct Defaults {
    exports: List,
    /// File, the name given to it there, and the module.
    imports: Vec<(i64, String, String)>,
    /// The places in this list by the name.
    named: HashMap<String, Vec<usize>>,
}

/// The row that `export default Order;`, `export default class Order` or `module.exports = Order;` leaves among the imports of a file.
pub fn is_default_mark(i: &Import) -> bool {
    i.alias == "default" && i.module.is_empty()
}

impl Resolver<'_> {
    pub(super) fn roots(&self) -> Res<Rc<Roots>> {
        if let Some(r) = &*self.roots.borrow() {
            return Ok(r.clone());
        }
        let named = |dir: &String| std::fs::read_to_string(self.store.root.join(dir).join("Cargo.toml")).is_ok_and(|t| !cargo_names(&t).package.is_empty());
        let packages = self.dirs_above(Lang::Rust)?.into_iter().filter(named).collect();
        let programs = self.paths(Lang::Rust)?.iter().filter_map(|p| p.strip_suffix("/main.rs")).map(str::to_owned).collect();
        let out = Rc::new(Roots { packages, programs });
        *self.roots.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    pub(super) fn crates(&self) -> Res<Rc<Crates>> {
        if let Some(c) = &*self.crates.borrow() {
            return Ok(c.clone());
        }
        // (no manifest, folder of the crate, first part of the module path): those that a manifest names come first
        let known = self.roots()?;
        let mut roots: BTreeSet<(bool, String, String)> = BTreeSet::new();
        for path in self.paths(Lang::Rust)? {
            if let (Some(dir), declared) = known.crate_of(&path) {
                roots.insert((!declared, dir, known.module(&path).0.into_iter().next().unwrap_or_default()));
            }
        }
        let mut out = Crates::default();
        let mut renamed = Vec::new();
        let mut above: HashSet<String> = HashSet::from([String::new()]);
        for (guess, dir, key) in roots {
            above.extend(dir.match_indices('/').filter_map(|x| dir.get(..x.0)).map(str::to_owned));
            above.insert(dir.clone());
            if guess {
                out.guessed = true;
                // a guess never takes the name of a package that is known
                out.names.entry(key.clone()).or_insert(key);
                continue;
            }
            let found = std::fs::read_to_string(self.store.root.join(&dir).join("Cargo.toml")).map(|t| cargo_names(&t)).unwrap_or_default();
            renamed.extend(found.renamed);
            out.names.insert(if found.lib.is_empty() { found.package } else { found.lib }, key);
        }
        // a workspace can name a crate for all its members
        for dir in above {
            renamed.extend(std::fs::read_to_string(self.store.root.join(&dir).join("Cargo.toml")).map(|t| cargo_names(&t).shared).unwrap_or_default());
        }
        for (local, real) in renamed {
            if let Some(key) = out.names.get(&real).cloned() {
                out.names.entry(local).or_insert(key);
            }
        }
        let out = Rc::new(out);
        *self.crates.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    pub(super) fn js_names(&self) -> Res<Rc<JsNames>> {
        if let Some(n) = &*self.js.borrow() {
            return Ok(n.clone());
        }
        let mut out = JsNames::default();
        for dir in self.dirs_above(Lang::Js)? {
            let Some(Value::Object(package)) = std::fs::read_to_string(self.store.root.join(&dir).join("package.json")).ok().and_then(|t| pyjson::loads(&t).ok()) else { continue };
            if let Some(name) = package.get("name").and_then(Value::as_str).filter(|n| !n.is_empty()) {
                out.own.push((name.to_owned(), if dir == "." { String::new() } else { dir }));
            }
            for key in ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"] {
                out.libraries.extend(package.get(key).and_then(Value::as_object).into_iter().flat_map(|d| d.keys().cloned()));
            }
        }
        out.own.sort();
        for (name, _) in &out.own {
            out.libraries.remove(name);
        }
        for path in self.paths(Lang::Js)? {
            out.parts.extend(module_of(&path, Lang::Js));
        }
        let out = Rc::new(out);
        *self.js.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    /// Is this module certainly not a part of the project?
    pub(super) fn js_outside(&self, module: &str) -> Res<bool> {
        if module.starts_with('.') {
            return Ok(false);
        }
        let names = self.js_names()?;
        if names.package(module).is_some() {
            return Ok(false);
        }
        // a name without a folder is a library, unless something in the project has this name
        Ok(names.library(module) || !module.starts_with(['@', '~', '#']) && !module.contains('/') && !names.parts.contains(module))
    }

    /// Is the default of this file one value, and no list of its functions as in `export default { get, post }`?
    pub(super) fn gives_value(&self, file: &File) -> Res<bool> {
        Ok(file.imports.iter().any(is_default_mark) || self.of_file(file.id)?.iter().any(|s| s.name == "default" && s.sig.trim() != "export default"))
    }

    fn defaults(&self) -> Res<Rc<Defaults>> {
        if let Some(d) = &*self.defaults.borrow() {
            return Ok(d.clone());
        }
        let (mut exports, mut imports) = (Vec::new(), Vec::new());
        let mut stmt = self.store.db.prepare_cached("SELECT id FROM code_files WHERE lang=?1 AND instr(imports,'\"default\"')>0")?;
        for id in stmt.query_map(params![Lang::Js.key()], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()? {
            let file = self.file(id)?;
            for i in &file.imports {
                if is_default_mark(i) {
                    exports.extend(self.of_file(id)?.iter().filter(|s| s.name == i.name).cloned());
                } else if i.name == "default" {
                    imports.push((id, i.alias.clone(), i.module.clone()));
                }
            }
        }
        // only the symbol itself, not a function inside it
        exports.retain(|s| s.container().is_empty());
        let mut named: HashMap<String, Vec<usize>> = HashMap::new();
        for (k, i) in imports.iter().enumerate() {
            named.entry(i.1.clone()).or_default().push(k);
        }
        let out = Rc::new(Defaults { exports: exports.into(), imports, named });
        *self.defaults.borrow_mut() = Some(out.clone());
        Ok(out)
    }

    /// The files that import a symbol as the default of its file, and the name that it has there.
    pub(super) fn default_users(&self, target: &Symbol) -> Res<Vec<(i64, String)>> {
        if target.file.lang != Lang::Js || !target.container().is_empty() || !self.defaults()?.exports.iter().any(|s| s.id == target.id) {
            return Ok(Vec::new());
        }
        self.default_importers(&target.file)
    }

    /// The files that import the default of a file.
    fn default_importers(&self, target: &File) -> Res<Vec<(i64, String)>> {
        let names = self.js_names()?;
        let mut out = Vec::new();
        let mut stmt = self.store.db.prepare_cached("SELECT DISTINCT file FROM code_imports WHERE name=?")?;
        for (id, alias, module) in &self.defaults()?.imports {
            let file = self.file(*id)?;
            if *id == target.id || fit_js(module, &file, target, &names) != Fit::Exact {
                continue;
            }
            out.push((*id, alias.clone()));
            // `export { default as Card } from "./card"`: others import `Card` from this file
            for other in stmt.query_map(params![alias], |r| r.get::<_, i64>(0))?.collect::<Result<Vec<_>, _>>()? {
                let from = self.file(other)?;
                if other != *id && from.lang == Lang::Js {
                    let given = from.imports.iter().filter(|i| i.name == *alias && fit_js(&i.module, &from, &file, &names) == Fit::Exact);
                    out.extend(given.map(|i| (other, i.alias.clone())));
                }
            }
        }
        Ok(out)
    }

    /// The same for a file that is not in the index any more: `(path, name)`.
    pub fn default_importers_of(&self, path: &str) -> Res<Vec<(String, String)>> {
        let file = File::new(0, path.to_owned(), Lang::Js, false, false, "[]", &Roots::default());
        self.default_importers(&file)?.into_iter().map(|(id, name)| Ok((self.file(id)?.path.clone(), name))).collect()
    }

    /// `store(1)` after `import store from "./s"`: the default of that file, whatever its name is.
    pub(super) fn default_import(&self, site: &Site, from: &File) -> Res<Option<Found>> {
        if from.lang != Lang::Js || !site.qual.is_empty() || !matches!(site.form, Form::Free | Form::New | Form::Value) {
            return Ok(None);
        }
        let Some(i) = from.imports.iter().find(|i| i.alias == site.name && !is_default_mark(i)) else { return Ok(None) };
        let (names, defaults) = (self.js_names()?, self.defaults()?);
        let of = |module: &str, from: &File| defaults.exports.iter().filter(|s| fit_js(module, from, &s.file, &names) == Fit::Exact).cloned().collect::<Vec<_>>();
        let mut hits: Vec<Rc<Symbol>> = Vec::new();
        if i.name == "default" {
            hits = of(&i.module, from);
        }
        // a file between them that gives the default a name
        for (id, _, module) in defaults.named.get(&i.name).into_iter().flatten().filter_map(|k| defaults.imports.get(*k)).filter(|_| i.name != "default") {
            let between = self.file(*id)?;
            if between.id != from.id && fit_js(&i.module, from, &between, &names) == Fit::Exact {
                hits.extend(of(module, &between));
            }
        }
        let tier = if site.form == Form::Value { Tier::Likely } else { Tier::Sure };
        Ok(if Ask::one(&hits) { Some(Some((tier, hits.into()))) } else { None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_gives_the_name_of_a_crate() {
        let text = "[package]\nname = \"app-core\" # x\nversion = \"1.0.0\"\n\n[[bin]]\nname = \"tool\"\n\n[lib]\nname = \"core_lib\"\n\n[dependencies]\nserde = \"1\"\nstore-x = { path = \"../store\", package = \"app-store\" }\n";
        let want = CargoNames { package: "app_core".into(), lib: "core_lib".into(), renamed: vec![("store_x".into(), "app_store".into())], shared: Vec::new() };
        assert_eq!(cargo_names(text), want);
        let text = "[workspace.dependencies]\nbase = { path = \"packages/core\", package = \"app-core\" }\nplain = { path = \"packages/plain\" }\n\n[dependencies.store]\npath = \"../package\"\npackage = 'app-store'\n\n[target.'cfg(unix)'.dependencies]\nx = {package=\"y\"}\n";
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        let want = CargoNames { renamed: vec![pair("store", "app_store"), pair("x", "y")], shared: vec![pair("base", "app_core")], ..CargoNames::default() };
        assert_eq!(cargo_names(text), want);
        assert_eq!(cargo_names("[workspace]\nmembers = [\"a\"]\n"), CargoNames::default());
    }

    #[test]
    fn a_file_or_folder_named_tests_stays_in_its_crate() {
        let set = |list: &[&str]| list.iter().map(|d| (*d).to_owned()).collect::<HashSet<_>>();
        let guess = Roots::default();
        for (path, want) in [
            ("crates/app/src/map/tests.rs", vec!["app", "map", "tests"]),
            ("crates/app/src/tests/orders.rs", vec!["app", "tests", "orders"]),
            ("crates/app/src/map/tests/orders.rs", vec!["app", "map", "tests", "orders"]),
            ("crates/app/tests/orders.rs", vec!["app", "orders"]),
            ("crates/my-app/src/lib.rs", vec!["my_app"]),
            ("src/a/src/b.rs", vec!["a", "b"]),
            ("src/map/tests/b.rs", vec!["crate", "map", "tests", "b"]),
            ("tools/b.rs", vec!["crate", "tools", "b"]),
        ] {
            assert_eq!(guess.module(path), (want.into_iter().map(str::to_owned).collect(), 1), "{path}");
        }
        // the manifests know better, and a folder of tests with a `main.rs` is a program of its own
        let roots = Roots { packages: set(&["src/a", "app"]), programs: set(&["app/tests/all", "app/src/bin/x"]) };
        for (path, want, own) in [
            ("src/a/tests/b.rs", vec!["a", "b"], 1),
            ("app/build.rs", vec!["app", "build"], 1),
            ("app/src/deep/src/b.rs", vec!["app", "deep", "src", "b"], 1),
            ("app/tests/all/main.rs", vec!["app", "all"], 2),
            ("app/tests/all/help.rs", vec!["app", "all", "help"], 2),
            ("app/tests/common/mod.rs", vec!["app", "common"], 1),
            ("app/src/bin/x/main.rs", vec!["app", "bin", "x"], 3),
            ("app/src/bin/x/deep.rs", vec!["app", "bin", "x", "deep"], 3),
            ("app/src/bin/y.rs", vec!["app", "bin", "y"], 1),
            ("app/src/bin/mod.rs", vec!["app", "bin"], 1),
        ] {
            assert_eq!(roots.module(path), (want.into_iter().map(str::to_owned).collect(), own), "{path}");
        }
        assert_eq!((roots.crate_of("app/src/x/tests/y.rs"), roots.crate_of("b/src/x/tests/y.rs")), ((Some("app".to_owned()), true), (Some("b".to_owned()), false)));
    }

    #[test]
    fn the_package_of_an_import() {
        for (module, want) in [("a", "a"), ("a/b/c", "a"), ("@a/b", "@a/b"), ("@a/b/c", "@a/b")] {
            assert_eq!(package_of(module), want);
        }
    }
}
