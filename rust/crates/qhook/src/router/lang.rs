//! Item 11 `lang-rules`: the project holds Rust code; name the rules command and the skill once per session. For the
//! languages whose skill can only be typed, module `skills` brings the text of the skill instead.
//!
//! Said at SessionStart when the project root holds the manifest file and no other line goes out, else after the first
//! read or edit of a file of that language. The table "extension or manifest file -> language -> skill" and the line
//! texts are data (`lang-rules` in `auto.rules.json`): one more language is one more row.

use super::*;

pub const KEY: &str = "lang-rules";
/// Entry of the session record: the languages already said.
const SAID: &str = "languages";

type Row = &'static Value;

fn field(row: Row, key: &str) -> &'static str {
    jget(row, &[key]).as_str().unwrap_or("")
}

/// The rows this session has not heard of yet.
fn open_rows(entry: &Obj) -> impl Iterator<Item = Row> {
    let said: Vec<String> = strs(entry.get(SAID).unwrap_or(&NULL)).into_iter().map(str::to_owned).collect();
    let rows = jget(rules(), &[KEY]).as_array().map_or(&[][..], Vec::as_slice);
    rows.iter().filter(move |r| !said.iter().any(|s| s == field(r, "lang")))
}

/// The first language of the project root.
pub fn of_root(project: &Path, entry: &Obj) -> Option<Row> {
    open_rows(entry).find(|r| project.join(field(r, "manifest")).is_file())
}

/// The language of a file of the project (`rel` from `rel_inside`, '' = none).
pub fn of_file(rel: &str, entry: &Obj) -> Option<Row> {
    let ext = ext_of(rel);
    if ext.is_empty() {
        return None;
    }
    open_rows(entry).find(|r| strs(jget(r, &["extensions"])).contains(&ext.as_str()))
}

/// The line of the row; Claude can open the skill it names.
pub fn candidate(row: Row) -> Candidate {
    let fields = ["name", "lang", "skill", "groups"].map(|k| (k, field(row, k).to_owned())).to_vec();
    let mut c = Candidate::new(KEY, field(row, "line"), fields);
    c.lang = Some(field(row, "lang"));
    c
}

/// Note in the session entry that this language was named.
pub fn record(entry: &mut Obj, lang: &str) {
    let mut said: Vec<String> = strs(entry.get(SAID).unwrap_or(&NULL)).into_iter().map(str::to_owned).collect();
    if !said.iter().any(|s| s == lang) {
        said.push(lang.to_owned());
    }
    entry.insert(SAID.into(), Value::from(said));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Lab {
        top: PathBuf,
        project: PathBuf,
    }

    impl Drop for Lab {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.top);
        }
    }

    const Q_CODE: (&str, &str) = (".claude/settings.json", r#"{"enabledPlugins": {"q-code@qkit": true}}"#);

    impl Lab {
        fn new(files: &[(&str, &str)]) -> Lab {
            let top = qfs::temp_dir("qhook-lang-").unwrap();
            let lab = Lab { project: top.join("project"), top };
            files.iter().for_each(|(rel, s)| lab.write(rel, s));
            lab
        }

        fn write(&self, rel: &str, s: &str) {
            let path = self.project.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }

        fn send(&self, mut data: Value) -> String {
            let root = self.project.to_string_lossy();
            let d = data.as_object_mut().unwrap();
            d.insert("session_id".into(), Value::from("s1"));
            d.insert("cwd".into(), Value::from(root.as_ref()));
            handle(d, ROUTER, &root, false, Some(&self.top.join("state")))
        }

        fn start(&self) -> String {
            self.send(obj! {"hook_event_name" => "SessionStart", "source" => "startup"})
        }

        fn tool(&self, tool: &str, rel: &str) -> String {
            let path = self.project.join(rel).to_string_lossy().into_owned();
            self.send(obj! {
                "hook_event_name" => "PostToolUse", "tool_name" => tool, "tool_input" => obj! {"file_path" => path},
            })
        }

        fn said(&self) -> Vec<String> {
            let entry = Store::new(&self.project, Some(&self.top.join("state"))).session("s1");
            strs(entry.get(SAID).unwrap_or(&NULL)).into_iter().map(str::to_owned).collect()
        }
    }

    #[test]
    fn once_per_session_and_language() {
        let lab = Lab::new(&[Q_CODE]);
        assert_eq!(lab.start(), "");
        let line = lab.tool("Read", "src/a.rs");
        assert!(line.contains("q code rules rust") && line.contains("/q-code:rust"), "{line}");
        assert_eq!(lab.tool("Read", "src/b.rs"), "");
        assert_eq!(lab.said(), ["rust"]);
    }

    #[test]
    fn session_start_reads_the_root() {
        let lab = Lab::new(&[Q_CODE, ("Cargo.toml", "")]);
        assert!(lab.start().contains("/q-code:rust"));
        assert_eq!(lab.tool("Read", "a.rs"), "");
        assert_eq!(lab.said(), ["rust"]);
        assert_eq!(Lab::new(&[Q_CODE, ("sub/Cargo.toml", ""), ("go.mod", "module x\n")]).start(), "");
    }

    #[test]
    fn an_edit_says_the_smaller_number_first() {
        let lab = Lab::new(&[Q_CODE]);
        lab.start();
        let line = lab.tool("Edit", "a.rs");
        assert!(line.contains("/q-code:change") && lab.said().is_empty(), "{line}");
        assert!(lab.tool("Edit", "b.rs").contains("/q-code:rust"), "code-check was said this turn already");
    }

    #[test]
    fn silent_without_the_plugin_switched_off_outside_or_in_a_sub_agent() {
        let lab = Lab::new(&[("Cargo.toml", "")]);
        assert_eq!(lab.start() + &lab.tool("Read", "a.rs"), "");

        let off = (".claude/qkit.auto.json", r#"{"items": {"lang-rules": false}, "session_line": false}"#);
        let lab = Lab::new(&[Q_CODE, off, ("Cargo.toml", "")]);
        assert_eq!(lab.start() + &lab.tool("Read", "a.rs"), "");

        let lab = Lab::new(&[Q_CODE]);
        lab.start();
        assert_eq!(lab.tool("Read", "../other/a.rs") + &lab.tool("Read", ".cache/a.rs") + &lab.tool("Glob", "a.rs"), "");
        let path = lab.project.join("a.rs").to_string_lossy().into_owned();
        let agent = obj! {
            "hook_event_name" => "PostToolUse", "tool_name" => "Read", "tool_input" => obj! {"file_path" => path},
            "agent_id" => "a1",
        };
        assert_eq!(lab.send(agent), "");
        assert!(lab.said().is_empty());
    }

    #[test]
    fn rows_are_whole_and_lines_fit_in_160_characters() {
        let rows = jget(rules(), &[KEY]).as_array().unwrap();
        assert_eq!(rows.iter().map(|r| field(r, "lang")).collect::<Vec<_>>(), ["rust"]);
        for row in rows {
            for lang in ["vi", "en", "ja"] {
                let line = candidate(row).text(lang);
                assert!(text::len(&line) <= 160 && !line.contains('{'), "{}: {line}", text::len(&line));
                assert!(line.contains(field(row, "skill")) && line.contains(&format!("q code rules {}", field(row, "lang"))));
            }
        }
    }

    /// The Rust line names the groups of the rule pack: a new group must reach the line.
    #[test]
    fn groups_are_those_of_the_pack() {
        let pack = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../shared/rules/rust.rules.tsv");
        let body = std::fs::read_to_string(pack).unwrap();
        let of_pack: std::collections::BTreeSet<&str> = body.lines().skip(1).filter_map(|l| l.split('-').nth(1)).collect();
        let rows = jget(rules(), &[KEY]).as_array().unwrap();
        let rust = rows.iter().find(|r| field(r, "lang") == "rust").unwrap();
        assert_eq!(field(rust, "groups").split('|').collect::<std::collections::BTreeSet<_>>(), of_pack);
    }
}
