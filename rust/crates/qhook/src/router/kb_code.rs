//! Item 13 `kb-code`: a code file was opened that the KB warns about, or that many other files use; name `q kb brief`
//! before the change. Read from the index of `q kb` as it is, in a few milliseconds and without `qkb`: the counts here
//! only decide whether to speak, the command gives the exact list.

use super::*;
use qlib::kbcfg::RISK_HEADING;
use rusqlite::{Connection, params};

pub const KEY: &str = "kb-code";
/// Entry of the session record: the files already named.
pub const SAID: &str = "kb_code";
/// Lines of one context; more of them are noise.
const MAX_FILES: usize = 3;
/// "Many use it": this many files, in this many other folders.
const USER_FILES: usize = 8;
const USER_FOLDERS: usize = 3;
/// First part of the mark that `q kb update` leaves for the code tables this module can read.
const FORMAT: &str = "1 ";

re_static!(RISK, RISK_HEADING, flags::I);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static qlib::re::StaticRe; 1] {
    [&RISK]
}

/// Names of the file that no other file defines, each once: a generated file has the same few in every type.
const NAMES: &str = "SELECT s.short FROM (SELECT DISTINCT short FROM code_symbols WHERE file=?1) s \
                     WHERE NOT EXISTS (SELECT 1 FROM code_symbols o WHERE o.short=s.short AND o.file!=?1)";
/// The files that hold such a name. Behind a value (`x.name`) it says nothing about its type, so it counts only behind
/// the name of the file or of its folder (`orders.Total`).
const USERS: &str = "SELECT DISTINCT f.path FROM code_calls c JOIN code_files f ON f.id=c.file \
                     WHERE c.name=?4 AND c.file!=?1 AND f.test=0 AND (c.form!='m' OR c.qual IN (?2,?3)) AND c.name=?4 COLLATE BINARY";
/// Time for the users; a file with more names keeps the count it has by then.
const USERS_TIME: Duration = Duration::from_millis(150);
/// Sections and issues of the KB that point at the file or at one of its functions.
const NOTES: &str = "SELECT DISTINCT e.path, e.relation, coalesce(n.label,''), f.metadata FROM nodes t JOIN edges e ON e.target=t.id \
                     JOIN files f ON f.path=e.path LEFT JOIN nodes n ON n.id=e.source \
                     WHERE t.path=?1 AND e.relation IN ('REFERENCES','AFFECTS') AND e.state='CURRENT' AND f.category='markdown'";

#[derive(Debug, Default, PartialEq)]
struct Facts {
    /// Pages with a decision, a risk or an issue about the file.
    notes: usize,
    /// Files that use it, 0 when they are few.
    users: usize,
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(f, _)| f)
}

fn last(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// A name that no other thing carries by accident: `parse_args`, `parseArgs`.
fn distinct(name: &str) -> bool {
    let hump = |(a, b): (char, char)| (a.is_lowercase() || a.is_ascii_digit()) && b.is_uppercase();
    name.len() >= 5 && (name.trim_matches('_').contains('_') || name.chars().zip(name.chars().skip(1)).any(hump))
}

/// Does the page or section warn: a decision in force, a risk, an open issue?
fn warns(path: &str, relation: &str, heading: &str, meta: &str) -> bool {
    let meta = pyjson::loads(meta).unwrap_or(Value::Null);
    let of = |k: &str| jget(&meta, &[k]).as_str().unwrap_or("").to_lowercase();
    let (kind, state) = (of("type"), of("status"));
    if pyjson::truthy(jget(&meta, &["qkb_history"])) || ["replaced", "dropped", "superseded", "deprecated", "rejected"].contains(&state.as_str()) {
        return false;
    }
    let by_folder = kind.is_empty() && folder(&path.to_lowercase()).split('/').any(|p| matches!(p, "decisions" | "adr" | "adrs"));
    relation == "AFFECTS" || matches!(kind.as_str(), "decision" | "risk") || by_folder || RISK.get().is_some_and(|r| r.is_match(heading))
}

fn facts(con: &Connection, rel: &str) -> rusqlite::Result<Option<Facts>> {
    let mark = "SELECT f.value FROM meta f JOIN meta l ON l.key='last_indexed' WHERE f.key='code_format' AND f.value=?1||l.value";
    if !con.prepare(mark)?.exists(params![FORMAT])? {
        return Ok(None); // the code tables are missing or older than the index
    }
    let mut find = con.prepare("SELECT id FROM code_files WHERE path=?1")?;
    let Some(id) = find.query_map(params![rel], |r| r.get::<_, i64>(0))?.next().transpose()? else { return Ok(None) };

    let mut notes = BTreeSet::new();
    let mut stmt = con.prepare(NOTES)?;
    let text = |r: &rusqlite::Row<'_>, i: usize| r.get::<_, String>(i);
    for row in stmt.query_map(params![rel], |r| Ok((text(r, 0)?, text(r, 1)?, text(r, 2)?, text(r, 3)?)))? {
        let (path, relation, heading, meta) = row?;
        if warns(&path, &relation, &heading, &meta) {
            notes.insert(path);
        }
    }

    let (home, stem) = (folder(rel), last(rel).split('.').next().unwrap_or(""));
    let mut users = BTreeSet::new();
    let mut stmt = con.prepare(NAMES)?;
    let names: Vec<String> = stmt.query_map(params![id], |r| text(r, 0))?.collect::<Result<_, _>>()?;
    let end = Instant::now() + USERS_TIME;
    let mut stmt = con.prepare(USERS)?;
    for name in names.iter().filter(|n| distinct(n)).take_while(|_| Instant::now() < end) {
        for path in stmt.query_map(params![id, stem, last(home), name], |r| text(r, 0))? {
            users.insert(path?);
        }
    }
    let folders: BTreeSet<&str> = users.iter().map(|p| folder(p)).filter(|f| *f != home).collect();
    let many = users.len() >= USER_FILES && folders.len() >= USER_FOLDERS;
    Ok(Some(Facts { notes: notes.len(), users: if many { users.len() } else { 0 } }))
}

fn said(entry: &Obj) -> Option<&Obj> {
    entry.get(SAID).and_then(Value::as_object)
}

/// The line for a file of the project (`rel` from `rel_inside`, '' = none).
pub fn candidate(project: &Path, rel: &str, entry: &Obj, lang: &str) -> Option<Candidate> {
    if rel.is_empty() || said(entry).is_some_and(|s| s.contains_key(rel) || s.len() >= MAX_FILES) {
        return None;
    }
    let found = facts(&open_index(project)?, rel).ok()??;
    let mut why = Vec::new();
    for (line, n) in [("kb-code-notes", found.notes), ("kb-code-users", found.users)] {
        if n > 0 {
            why.push(line_text(line, lang, &[("n", &n.to_string())]));
        }
    }
    if why.is_empty() {
        return None;
    }
    let name = last(rel);
    let name = if text::len(name) > 32 { format!("…{}", text::slice(name, -31, None)) } else { name.to_owned() };
    let mut c = Candidate::new(KEY, KEY, vec![("file", name), ("why", why.join(", "))]);
    c.code = Some(rel.to_owned());
    Some(c)
}

/// Note in the session entry that this file was named.
pub fn record(entry: &mut Obj, rel: &str) {
    if let Some(s) = sub_map(entry, SAID) {
        s.insert(rel.to_owned(), Value::from(1));
    }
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

    const STORE: &str = "package store\n\nfunc OpenOrder(name string) error { return nil }\n\nfunc Close() {}\n";
    const PAGE: &str = "# Store\n\n## Opening\nSee `src/store/store.go:3`.\n";

    impl Lab {
        /// A project whose index the real engine wrote; `users` files call `store.OpenOrder`, each in its own folder.
        fn new(users: usize, extra: &[(&str, &str)]) -> Lab {
            let top = qfs::temp_dir("qhook-kb-").unwrap();
            let lab = Lab { project: qfs::realpath(&top).join("p"), top };
            lab.write(".claude/settings.json", r#"{"enabledPlugins": {"q-kb@qkit": true, "q-code@qkit": true}}"#);
            lab.write(".claude/qkit.auto.json", r#"{"items": {"skill-hint": false}}"#);
            lab.write(".qkb/config.json", r#"{"knowledge_paths": ["kb"], "source_paths": ["src"]}"#);
            lab.write("src/store/store.go", STORE);
            for i in 0..users {
                let code = "import \"example.com/app/src/store\"\n\nfunc run() {\n\tstore.OpenOrder(\"a\")\n\tstore.Close()\n}\n";
                lab.write(&format!("src/m{i}/main.go"), &format!("package m{i}\n\n{code}"));
            }
            extra.iter().for_each(|(rel, s)| lab.write(rel, s));
            let cfg = qkb::core::load_config(&lab.project, true).unwrap();
            let store = qkb::core::Store::open(&lab.project, &cfg, true, false).unwrap();
            qkb::engine::update(&store, false).unwrap();
            lab
        }

        fn write(&self, rel: &str, s: &str) {
            let path = self.project.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, s).unwrap();
        }

        fn send(&self, data: Value) -> String {
            let mut data = data.as_object().unwrap().clone();
            let root = self.project.to_string_lossy().into_owned();
            data.insert("session_id".into(), Value::from("s1"));
            data.insert("cwd".into(), Value::from(root.as_str()));
            handle(&data, ROUTER, &root, false, Some(&self.top.join("state")))
        }

        fn tool(&self, tool: &str, rel: &str) -> String {
            let path = self.project.join(rel).to_string_lossy().into_owned();
            let input = obj! {"file_path" => path};
            self.send(obj! {"hook_event_name" => "PostToolUse", "tool_name" => tool, "tool_input" => input, "tool_use_id" => now().to_string()})
        }

        fn turn(&self) {
            self.send(obj! {"hook_event_name" => "UserPromptSubmit", "prompt" => format!("tiếp tục {}", now())});
        }

        fn facts(&self, rel: &str) -> Option<Facts> {
            facts(&open_index(&self.project).unwrap(), rel).unwrap()
        }
    }

    #[test]
    fn many_users_in_many_folders_speak_once() {
        let lab = Lab::new(USER_FILES, &[]);
        let line = lab.tool("Read", "src/store/store.go");
        assert!(line.contains("store.go") && line.contains("8 file") && line.contains("q kb brief <file>"), "{line}");
        lab.turn();
        assert_eq!(lab.tool("Read", "src/store/store.go"), "", "each file once");
        assert_eq!(lab.tool("Read", "src/m1/main.go"), "", "nobody uses it");
        assert_eq!(Lab::new(USER_FILES - 1, &[]).tool("Read", "src/store/store.go"), "");
    }

    #[test]
    fn a_common_name_or_a_name_with_two_homes_is_no_user() {
        let other = ("src/other/open.go", "package other\n\nfunc OpenOrder() {}\n");
        assert_eq!(Lab::new(USER_FILES, &[other]).facts("src/store/store.go"), Some(Facts::default()));
    }

    #[test]
    fn a_generated_file_with_one_name_in_every_type_is_fast() {
        let types: String = (0..400).map(|i| format!("type M{i} struct{{}}\n\nfunc (m *M{i}) GetName() string {{ return \"\" }}\n\n")).collect();
        let calls: String = (0..4000).map(|_| "\tapi.GetName()\n").collect();
        let user = format!("package u\n\nimport \"example.com/app/src/api\"\n\nfunc run() {{\n{calls}}}\n");
        let lab = Lab::new(0, &[("src/api/api.go", &format!("package api\n\n{types}")), ("src/u/u.go", &user)]);
        let start = Instant::now();
        assert_eq!(lab.facts("src/api/api.go"), Some(Facts::default()));
        assert!(start.elapsed() < Duration::from_millis(500), "{:?}", start.elapsed());
    }

    #[test]
    fn a_page_speaks_only_when_it_warns() {
        let of = |page: &str, rel: &str| Lab::new(1, &[(rel, page)]).facts("src/store/store.go").unwrap().notes;
        assert_eq!(of(PAGE, "kb/store.md"), 0);
        assert_eq!(of(&PAGE.replace("Opening", "Rủi ro"), "kb/store.md"), 1);
        assert_eq!(of(PAGE, "kb/decisions/0001-store.md"), 1);
        assert_eq!(of(&format!("---\ntype: decision\nstatus: accepted\n---\n{PAGE}"), "kb/a.md"), 1);
        assert_eq!(of(&format!("---\ntype: decision\nstatus: superseded\n---\n{PAGE}"), "kb/a.md"), 0);
    }

    #[test]
    fn at_most_three_files_and_again_after_clear() {
        let more: Vec<(String, String)> = (0..4).map(|i| (format!("src/x{i}/x.go"), format!("package x{i}\n\nfunc Run{i}() {{}}\n"))).collect();
        let mut files: Vec<(&str, &str)> = more.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        let page = (0..4).map(|i| format!("## Risk {i}\nSee `src/x{i}/x.go:3`.\n\n")).collect::<String>();
        files.push(("kb/x.md", &page));
        let lab = Lab::new(0, &files);
        let said = |i: usize| {
            lab.turn();
            lab.tool("Edit", &format!("src/x{i}/x.go"));
            lab.tool("Read", &format!("src/x{i}/x.go")).contains("q kb brief")
        };
        assert_eq!([said(0), said(1), said(2), said(3)], [true, true, true, false]);
        lab.send(obj! {"hook_event_name" => "SessionStart", "source" => "clear"});
        assert!(said(3));
    }

    #[test]
    fn silent_when_off_without_index_or_with_an_old_one() {
        let lab = Lab::new(USER_FILES, &[(".claude/qkit.auto.json", r#"{"items": {"kb-code": false, "skill-hint": false}}"#)]);
        assert_eq!(lab.tool("Read", "src/store/store.go"), "");

        let lab = Lab::new(USER_FILES, &[]);
        let db = Connection::open(index_file(&lab.project)).unwrap();
        db.execute("UPDATE meta SET value='2030-01-01T00:00:00+00:00' WHERE key='last_indexed'", []).unwrap();
        drop(db);
        assert_eq!(lab.tool("Read", "src/store/store.go"), "", "another program wrote the index after the code tables");
        std::fs::remove_file(index_file(&lab.project)).unwrap();
        assert_eq!(lab.tool("Read", "src/store/store.go"), "");
    }

    #[test]
    fn lang_rules_gives_way_and_comes_with_the_next_file() {
        let user = |i: usize| format!("use qa::store::open_order;\n\nfn run{i}() {{\n    open_order();\n}}\n");
        let more: Vec<(String, String)> = (0..USER_FILES).map(|i| (format!("src/m{i}/a.rs"), user(i))).collect();
        let mut files: Vec<(&str, &str)> = more.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        files.push(("src/store/order.rs", "pub fn open_order() {}\n"));
        let lab = Lab::new(0, &files);
        assert!(lab.tool("Read", "src/store/order.rs").contains("q kb brief"));
        assert!(lab.tool("Read", "src/m1/a.rs").contains("/q-code:rust"));
    }
}
