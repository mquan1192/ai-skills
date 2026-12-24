//! Item 12 `skill-hint`: the skills of q-lang and q-stack can only be typed, so nothing else tells that
//! there is one for the file at hand. After an edit, one line per session and skill, only while its plugin is on.
//! The table (`table`) is made from the frontmatter of the skills; the rows about the project root also serve
//! `plugin-hint` while q-stack is off. Reads only small files in the project root; a broken or huge one counts as no
//! match.

use super::*;

pub const KEY: &str = "skill-hint";
pub const STACK: &str = "q-stack";
/// Entry of the session record, shared with `plugin-hint`: a skill has a ':' in its name, a plugin has none.
const SAID: &str = "hinted";
const MAX_MANIFEST: u64 = 1024 * 1024;

pub struct Skill {
    /// `plugin:skill`
    pub name: &'static str,
    /// What the line calls the file: a language, or the manifest that was found.
    pub what: String,
    /// Key of the line text.
    pub line: &'static str,
}

/// One row per skill that a signal opens: `qdev skill-table` writes the file.
pub fn table() -> &'static [Value] {
    static T: OnceLock<Value> = OnceLock::new();
    let data = T.get_or_init(|| pyjson::loads(include_str!("../data/auto.skills.json")).unwrap_or(Value::Null));
    jget(data, &["skills"]).as_array().map_or(&[], Vec::as_slice)
}

/// The rows of one plugin.
fn rows(plugin: &'static str) -> impl Iterator<Item = &'static Value> {
    let of = move |r: &&Value| jget(r, &["skill"]).as_str().and_then(|s| s.split(':').next()) == Some(plugin);
    table().iter().filter(of)
}

/// A file name against a pattern with at most one `*`; case counts, as on Linux, and `*.tf` is no file named `.tf`.
fn name_fits(name: &str, pattern: &str) -> bool {
    match pattern.split_once('*') {
        None => name == pattern,
        Some((head, tail)) => {
            let hidden = head.is_empty() && name.starts_with('.');
            !hidden && name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail)
        }
    }
}

fn read_small(path: &Path) -> Option<String> {
    let info = std::fs::metadata(path).ok()?;
    if !info.is_file() || info.len() > MAX_MANIFEST {
        return None;
    }
    Some(String::from_utf8_lossy(&std::fs::read(path).ok()?).into_owned())
}

/// A file name against the names of a row: `.py` = any file with that extension, else a name or a pattern.
fn listed(names: &Value, name: &str) -> bool {
    let ext = ext_of(name);
    strs(names).iter().any(|w| if w.starts_with('.') && !w.contains('*') { ext == *w } else { name_fits(name, w) })
}

/// Does the JSON or text file of a rule say what the rule wants? `keys` = objects of a JSON file that list packages,
/// `pattern` = a regular expression over the text.
fn content_fits(rule: &Value, body: &str) -> bool {
    if let Some(pattern) = jget(rule, &["pattern"]).as_str() {
        return Re::new(pattern, flags::I | flags::M).is_ok_and(|r| r.is_match(body));
    }
    let Ok(data) = pyjson::loads(body.trim_start_matches('\u{feff}')) else { return false };
    let deps: Vec<&Obj> = strs(jget(rule, &["keys"])).iter().filter_map(|k| jget(&data, &[k]).as_object()).collect();
    let has = |key: &str| strs(jget(rule, &[key])).iter().any(|w| deps.iter().any(|d| d.contains_key(*w)));
    has("packages") && !has("not")
}

/// The file of the project root that fits one rule (`root`, `json` or `text`).
fn root_file<'a>(project: &Path, names: &'a [String], rule: &Value) -> Option<&'a String> {
    if let Some(wanted) = rule.get("root") {
        return names.iter().find(|n| listed(wanted, n) && project.join(n).is_file());
    }
    let pattern = ["json", "text"].iter().find_map(|k| jget(rule, &[k]).as_str())?;
    let fits = |n: &&String| name_fits(n, pattern) && read_small(&project.join(n)).is_some_and(|b| content_fits(rule, &b));
    names.iter().find(fits)
}

/// The q-stack skills that fit the project root, with the file that shows it; in the order of the table.
pub fn stack(project: &Path) -> Vec<Skill> {
    let mut names = list_dir(project);
    names.sort();
    let hit = |row: &'static Value| {
        let name = jget(row, &["skill"]).as_str()?;
        let file = jget(row, &["project"]).as_array().into_iter().flatten().find_map(|r| root_file(project, &names, r))?;
        Some(Skill { name, what: file.clone(), line: "skill-hint-stack" })
    };
    rows(STACK).filter_map(hit).collect()
}

/// The q-lang skill for a file: by a folder of its path, then by its name.
fn lang(rel: &str) -> Option<Skill> {
    let mut parts: Vec<&str> = rel.split('/').collect();
    let name = parts.pop()?;
    let by_folder = |r: &&Value| strs(jget(r, &["dirs"])).iter().any(|d| parts.contains(d));
    let row = rows("q-lang").find(by_folder).or_else(|| rows("q-lang").find(|r| listed(jget(r, &["files"]), name)))?;
    let field = |k: &str| jget(row, &[k]).as_str();
    Some(Skill { name: field("skill")?, what: field("name")?.to_owned(), line: KEY })
}

/// The first skill for this edited file that the session has not heard of.
pub fn next(project: &Path, rel: &str, present: &BTreeSet<String>, entry: &Obj) -> Option<Skill> {
    let said = strs(entry.get(SAID).unwrap_or(&NULL));
    let new = |s: &Skill| s.name.split(':').next().is_some_and(|p| present.contains(p)) && !said.contains(&s.name);
    let code = || {
        let ext = ext_of(rel);
        strs(jget(rules(), &["extensions", "code-check"])).contains(&ext.as_str()) || !rel.contains('/')
    };
    lang(rel).filter(new).or_else(|| {
        let ask = present.contains(STACK) && code();
        if ask { stack(project).into_iter().find(new) } else { None }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn project(files: &[(&str, &str)]) -> Tmp {
        let t = Tmp(qfs::temp_dir("qhook-stack-").unwrap());
        for (name, body) in files {
            std::fs::write(t.0.join(name), body).unwrap();
        }
        t
    }

    fn found(files: &[(&str, &str)]) -> Vec<(&'static str, String)> {
        stack(&project(files).0).into_iter().map(|s| (s.name, s.what)).collect()
    }

    #[test]
    fn a_file_name_is_enough() {
        for (file, skill) in [
            ("main.tf", "q-stack:infra"),
            ("Chart.yaml", "q-stack:infra"),
            ("Dockerfile", "q-stack:infra"),
            ("next.config.mjs", "q-stack:frontend"),
            ("nuxt.config.ts", "q-stack:frontend"),
            ("angular.json", "q-stack:frontend"),
            ("manage.py", "q-stack:backend"),
            ("artisan", "q-stack:backend"),
            ("nest-cli.json", "q-stack:backend"),
            ("pubspec.yaml", "q-stack:mobile"),
            ("dbt_project.yml", "q-stack:data"),
            ("firebase.json", "q-stack:backend"),
            ("sfdx-project.json", "q-stack:backend"),
            ("shopify.app.toml", "q-stack:backend"),
        ] {
            assert_eq!(found(&[(file, "")]), [(skill, file.to_owned())]);
        }
    }

    #[test]
    fn the_content_of_a_manifest() {
        let dep = |name: &str| format!(r#"{{"dependencies": {{"left-pad": "1", "{name}": "1"}}}}"#);
        for (name, skill) in [
            ("react", "frontend"),
            ("next", "frontend"),
            ("vue", "frontend"),
            ("nuxt", "frontend"),
            ("@angular/core", "frontend"),
            ("@playwright/test", "frontend"),
            ("@nestjs/core", "backend"),
            ("react-native", "mobile"),
            ("expo", "mobile"),
        ] {
            let hits = found(&[("package.json", &dep(name))]);
            assert_eq!(hits, [(format!("q-stack:{skill}").as_str(), "package.json".to_owned())], "{name}");
        }
        for (file, body) in [
            ("pyproject.toml", "[project]\ndependencies = [\"httpx\", \"FastAPI>=0.1\"]\n"),
            ("pyproject.toml", "[tool.poetry.dependencies]\ndjango = \"^5\"\n"),
            ("requirements.txt", "httpx\nflask==3.0\n"),
            ("pom.xml", "<groupId>org.springframework.boot</groupId>"),
            ("build.gradle", "id 'org.springframework.boot' version '3'"),
            ("build.gradle.kts", "id(\"org.springframework.boot\")"),
            ("Shop.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\">"),
            ("composer.json", r#"{"require": {"laravel/framework": "^11"}}"#),
            ("Gemfile", "source 'x'\n  gem \"rails\", '~> 8'\n"),
        ] {
            assert_eq!(found(&[(file, body)]), [("q-stack:backend", file.to_owned())], "{body}");
        }
        // React Native also lists react: that is no web UI
        let both = found(&[("package.json", r#"{"dependencies": {"react": "1"}, "devDependencies": {"expo": "1"}}"#)]);
        assert_eq!(both, [("q-stack:mobile", "package.json".to_owned())]);
    }

    #[test]
    fn nothing_to_say() {
        let huge = format!("{{\"dependencies\": {{\"react\": \"1\"}}, \"x\": \"{}\"}}", "y".repeat(MAX_MANIFEST as usize));
        for (file, body) in [
            ("package.json", r#"{"name": "react", "dependencies": {"left-pad": "1"}}"#),
            ("package.json", "{ broken"),
            ("package.json", "[1]"),
            ("package.json", &huge),
            ("requirements.txt", "flask-login\npytest-django\n# flask\n"),
            ("Gemfile", "gem 'rails-i18n'"),
            ("App.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\">"),
            ("composer.json", r#"{"require": {"php": "^8"}}"#),
            ("README.md", "react"),
        ] {
            assert!(found(&[(file, body)]).is_empty(), "{file}");
        }
        let folder = project(&[]);
        std::fs::create_dir(folder.0.join("Dockerfile")).unwrap();
        assert!(stack(&folder.0).is_empty() && stack(&folder.0.join("gone")).is_empty());
    }

    #[test]
    fn the_language_of_a_file() {
        for (rel, skill) in [
            ("src/a.py", "python"),
            ("a.ts", "typescript"),
            ("a.tsx", "typescript"),
            ("a.js", "typescript"),
            ("a.JSX", "typescript"),
            ("A.java", "java"),
            ("a.cs", "csharp"),
            ("a.php", "php"),
            ("a.kt", "kotlin"),
            ("a.swift", "swift"),
            ("db/a.sql", "sql"),
            ("app/migrations/0001_initial.py", "sql"),
        ] {
            assert_eq!(lang(rel).unwrap().name, format!("q-lang:{skill}"), "{rel}");
        }
        for rel in ["a.rs", "a.go", "a.md", "Makefile", "migrations"] {
            assert!(lang(rel).is_none(), "{rel}");
        }
    }
}
