//! tests/test_outscan.py: credentials and private words in deliverables, and the rule that a matched value or word is
//! never printed. The fake secret and the fake private word are made at run time; `go` checks every output for both.

use crate::outscan::{office_units, statics, word_regex};
use crate::testkit::{Tree, json, rf, run_in, solo_tree, wf};
use qlib::pyjson::Value;
use qlib::zipx::{self, Member};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const WORDS: &str = ".workflow/local/outscan-words.txt";

/// Fake key value, never printed.
fn token() -> String {
    ["demo", "_4f1c", "9a7be0", "33d2"].concat()
}

/// Fake private word, never printed.
fn word() -> String {
    ["Demo", "Secret", "Word"].concat()
}

/// Matches the rule "assignment" of the gate.
fn secret_line() -> String {
    format!("{}_key = \"{}\"", "api", token())
}

fn no_leak(t: &str) {
    assert!(!t.contains(&token()), "the secret value was printed");
    assert!(!t.to_lowercase().contains(&word().to_lowercase()), "the private word was printed");
}

struct Out {
    code: i32,
    text: String,
}

impl Out {
    fn hits(&self) -> Vec<&str> {
        self.text.lines().filter(|l| l.contains("  SECRET-") || l.ends_with("  WORD")).collect()
    }
    #[track_caller]
    fn has(&self, part: &str) -> &Out {
        assert!(self.text.contains(part), "{part:?} is not in: {}", self.text);
        self
    }
    #[track_caller]
    fn code(&self, code: i32) -> &Out {
        assert_eq!(self.code, code, "{}", self.text);
        self
    }
}

struct Case(Tree);

impl Case {
    fn new() -> Case {
        let c = Case(solo_tree("outscan"));
        c.put(WORDS, &format!("# private words of the demo project\n\n{}\n", word()));
        c
    }
    fn put(&self, rel: &str, t: &str) -> String {
        self.put_bytes(rel, t.as_bytes())
    }
    fn put_bytes(&self, rel: &str, data: &[u8]) -> String {
        let p = self.0.p(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, data).unwrap();
        p.to_string_lossy().into_owned()
    }
    fn at(&self, rel: &str) -> String {
        self.0.p(rel).to_string_lossy().into_owned()
    }
    fn go(&self, args: &[&str]) -> Out {
        self.go_in(args, None)
    }
    fn go_in(&self, args: &[&str], cwd: Option<&Path>) -> Out {
        let root = self.at("");
        let mut a = vec!["outscan", "--root", root.as_str()];
        a.extend(args);
        let r = run_in(&a, cwd);
        no_leak(&r.out);
        Out { code: r.exit, text: r.out }
    }
    fn cfg(&self, outscan: &str) {
        self.0.set_cfg(|c| c["outscan"] = json(outscan));
    }
    /// An Office file with these parts.
    fn office(&self, rel: &str, parts: &[(&str, &str)]) -> String {
        self.put_bytes(rel, &zip(parts))
    }
}

fn zip(parts: &[(&str, &str)]) -> Vec<u8> {
    let member =
        |(n, t): &(&str, &str)| Member { name: (*n).into(), data: t.as_bytes().into(), deflate: true, mode: None };
    zipx::to_bytes(&parts.iter().map(member).collect::<Vec<_>>()).unwrap()
}

/// Every file of a folder with its bytes.
fn files(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let list = crate::core::path_list_under(dir, &[]).unwrap();
    list.into_iter().map(|e| (e.full.clone(), std::fs::read(&e.full).unwrap())).collect()
}

/// A folder link; false where this machine does not allow one.
pub fn dir_link(target: &Path, link: &Path) -> bool {
    std::fs::create_dir_all(target).unwrap();
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    #[cfg(windows)]
    return std::os::windows::fs::symlink_dir(target, link).is_ok();
    #[cfg(not(windows))]
    std::os::unix::fs::symlink(target, link).is_ok()
}

#[test]
fn patterns_compile() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

// ---------------------------------------------------------------- findings

#[test]
fn secret_reports_file_line_and_code_only() {
    let c = Case::new();
    let path = c.put("out/demo-a.txt", &format!("first line\n{}\n", secret_line()));
    let r = c.go(&[&path]);
    r.code(1).has("outscan: FAIL - 1 hit(s) in 1 file(s) (SECRET-assignment 1); 1 file(s) scanned\n");
    assert_eq!(r.hits(), [format!("{path}:2  SECRET-assignment")]);
}

#[test]
fn private_word_reports_file_line_and_code_only() {
    let c = Case::new();
    let path = c.put("out/demo-b.txt", &format!("ok\r\nok\r\nthis has {} inside\n", word()));
    let r = c.go(&[&path]);
    r.code(1);
    assert_eq!(r.hits(), [format!("{path}:3  WORD")]);
}

#[test]
fn word_match_rules() {
    let c = Case::new();
    let w = word();
    // embedded: no hit; other case, or a letter outside ASCII next to it: hit
    let path =
        c.put("out/demo-c.txt", &format!("x{w}x\n{}\n1{w}\n\u{e9}{w}\u{e9}\n({w})\n{w}2 {w}\n", w.to_uppercase()));
    let r = c.go(&[&path]);
    r.code(1);
    assert_eq!(r.hits(), [2, 4, 5, 6].map(|n| format!("{path}:{n}  WORD")));
    // a second start inside a refused one
    let hits = |word: &str, t: &str| {
        c.put(WORDS, word);
        !c.go(&[&c.put("out/demo-c2.txt", t)]).hits().is_empty()
    };
    assert!(hits("a-a", "xa-a-a"));
    assert!(!hits("a-a", "xa-ax"));
    assert!(hits("a.b*(c", "see A.B*(C.") && !hits("a.b", "axb"), "a word is not a pattern");
    assert!(hits("demo two", "is Demo Two here"));
    assert!(hits("DEMOLIST", "demol\u{131}st") && hits("demoi", "DEMO\u{130}"), "dotted and dotless i, as in Python");
    assert!(word_regex("x").is_ok());
}

#[test]
fn non_ascii_word_matches_as_substring() {
    let c = Case::new();
    c.put(WORDS, "t\u{1ea1}m-demo\n\u{30c6}\u{30b9}\u{30c8}\n");
    let r = c.go(&[&c.put("out/demo-d.txt", "xx T\u{1ea0}M-DEMOyy\nx\u{30c6}\u{30b9}\u{30c8}x\n")]);
    r.code(1);
    assert_eq!(r.hits().len(), 2);
}

/// A look-around engine gives up on such a line and says "no match".
#[test]
fn a_very_long_line_is_scanned_to_its_end() {
    let c = Case::new();
    let r = c.go(&[&c.put("out/demo-long.txt", &format!("{} {}", "xDemoSecre ".repeat(200_000), word()))]);
    r.code(1);
    assert_eq!(r.hits().len(), 1);
}

#[test]
fn clean_file_is_exit_0() {
    let c = Case::new();
    let r = c.go(&[&c.put("out/demo-clean.txt", "nothing special here\n")]);
    r.code(0);
    assert_eq!(r.text, format!("note: word file '{WORDS}': 1 word(s)\noutscan: OK - 1 file(s) scanned, 0 hit\n"));
}

#[test]
fn folder_is_walked_and_ignored_folders_skipped() {
    let c = Case::new();
    c.put("out/demo/a.txt", &secret_line());
    c.put("out/demo/sub/b.txt", &format!("has {}", word()));
    c.put("out/demo/.git/c.txt", &secret_line());
    c.put("out/demo/node_modules/d.txt", &secret_line());
    let dir = c.at("out/demo");
    let r = c.go(&[&format!("{dir}/")]);
    r.code(1).has("2 file(s) scanned");
    assert_eq!(r.hits(), [format!("{dir}/a.txt:1  SECRET-assignment"), format!("{dir}/sub/b.txt:1  WORD")]);
}

#[test]
fn utf16_with_bom() {
    let c = Case::new();
    let mut data = b"\xff\xfe".to_vec();
    data.extend(format!("line\n{}\n", secret_line()).encode_utf16().flat_map(u16::to_le_bytes));
    c.go(&[&c.put_bytes("out/demo-u16.txt", &data)]).code(1).has(":2  SECRET-assignment");
}

#[test]
fn relative_path_starts_at_cwd() {
    let c = Case::new();
    c.put("out/demo-rel.txt", &secret_line());
    c.go_in(&["out/demo-rel.txt"], Some(&c.0.w)).code(1).has("\nout/demo-rel.txt:1  SECRET-assignment\n");
}

// ---------------------------------------------------------------- Office files

#[test]
fn docx_text_per_paragraph() {
    let c = Case::new();
    let body = format!(
        "<w:document><w:body><w:p><w:r><w:t>plain</w:t></w:r></w:p><w:p w:id=\"1\"><w:pPr/><w:r><w:t>api</w:t></w:r>\
         <w:r><w:t>_key = &quot;{}&quot;</w:t></w:r></w:p><w:p/><w:p><w:t>{}</w:t></w:p></w:body></w:document>",
        token(),
        word()
    );
    let r = c.go(&[&c.office("out/demo.docx", &[("word/document.xml", &body), ("word/media/x.bin", &word())])]);
    r.code(1).has("; 1 file(s) scanned\n");
    r.has("demo.docx!word/document.xml:2  SECRET-assignment").has("demo.docx!word/document.xml:3  WORD");
    assert_eq!(r.hits().len(), 2);
}

#[test]
fn office_unit_rules() {
    let units = |xml: &str| office_units(xml);
    assert_eq!(units("<row><c r=\"A1\"/><c r=\"B1\"><v>1</v></c><c><v>2</v></c></row>"), ["1", "2"]);
    assert_eq!(units("<sst><si><t>a</t></si><si><r><t>b</t></r><r><t>c</t></r></si></sst>"), ["a", "bc"]);
    assert_eq!(units("<a:p><a:t>a</a:t><a:br/><a:t>b&amp;c</a:t></a:p>"), ["a b&c"]);
    assert_eq!(units("<w:p>a<w:tab w:x=\"1\"/>b\nc</w:p>"), ["a b c"]);
    assert_eq!(units("<x>a</x><x>b</x>"), ["a", "b"], "no unit: one line per element");
    assert_eq!(units("<c:chart><c:v>a</c:v></c:chart>"), ["", "a", ""], "a prefix c: is no cell");
    assert_eq!(units("<w:pPr>a</w:pPr>"), ["a"], "the tag name is the whole name");
    assert_eq!(units("<c><v>a</v>"), ["", "a"], "an open cell is no unit");
    // the text between the units comes after them
    assert_eq!(units("<x><w:p>a<y><w:p>b</w:p></y> c</w:p><w:p>d</w:p></x>"), ["ab", "d", " c"]);
    assert_eq!(units("<c><v>1</v></c><h>top &amp; end</h>"), ["1", "top & end"]);
}

/// Python looked at the paragraphs and cells only, so these two were not found.
#[test]
fn text_after_a_text_box_and_in_a_sheet_header_is_scanned() {
    let c = Case::new();
    let doc = format!("<w:p>a<w:txbxContent><w:p>b</w:p></w:txbxContent> {}</w:p>", word());
    c.go(&[&c.office("out/box.docx", &[("word/document.xml", &doc)])]).code(1).has("document.xml:2  WORD");
    let sheet = format!("<c><v>1</v></c><oddHeader>{}</oddHeader>", secret_line());
    c.go(&[&c.office("out/head.xlsx", &[("xl/sheet1.xml", &sheet)])]).code(1).has("sheet1.xml:2  SECRET-assignment");
}

#[test]
fn a_large_part_is_scanned_to_its_end_in_one_pass() {
    let mut xml = "<c:v>1</c:v>".repeat(100_000);
    xml.push_str(&"<c r=\"A1\"><v>12345</v></c>".repeat(100_000));
    xml.push_str("<c><v>last</v></c>");
    let units = office_units(&xml);
    assert_eq!((units.len(), units[100_000].as_str()), (100_001, "last"));
    assert_eq!(office_units(&"<c <w:p <si ".repeat(100_000)).len(), 1);
}

#[test]
fn office_file_that_cannot_be_read_is_skipped_with_note() {
    let c = Case::new();
    let why = "Office file cannot be opened (password or damaged)";
    let path = c.put("out/bad.docx", &secret_line());
    c.go(&[&path]).code(0).has(&format!("NOT SCANNED: {path}  {why}")).has("outscan: PARTIAL - 0 file(s) scanned");
    // two parts with one name: only one of them could be read
    let mut data = zip(&[("a.xml", "<x>1</x>"), ("b.xml", &word())]);
    for i in 0..data.len() - 5 {
        if &data[i..i + 5] == b"b.xml" {
            data[i] = b'a';
        }
    }
    c.go(&[&c.put_bytes("out/twice.docx", &data)]).code(0).has(why);
}

#[test]
fn unpacked_size_is_limited() {
    let c = Case::new();
    c.cfg(r#"{"max_kb": 4}"#);
    let big = "x".repeat(1_000_000);
    let path = c.office("out/big.docx", &[("a.xml", &big), ("b.xml", &format!("<x>{}</x>", word()))]);
    let r = c.go(&[&path]);
    r.code(1).has(&format!("NOT SCANNED: {path}!a.xml  part larger than 4 KB\n")).has("big.docx!b.xml:1  WORD");
    // the archive says "10 bytes", the part unpacks to a million
    let mut data = zip(&[("a.xml", &big)]);
    let size = 1_000_000u32.to_le_bytes();
    let mut seen = 0;
    for i in 0..data.len() - 4 {
        if data[i..i + 4] == size {
            data[i..i + 4].copy_from_slice(&10u32.to_le_bytes());
            seen += 1;
        }
    }
    assert_eq!(seen, 2, "local header and central directory");
    c.go(&[&c.put_bytes("out/bomb.docx", &data)]).code(0).has("Office file cannot be opened");
}

// ---------------------------------------------------------------- word file

#[test]
fn missing_word_file_is_skipped_and_said_so() {
    let c = Case::new();
    std::fs::remove_file(c.0.p(WORDS)).unwrap();
    let path = c.put("out/demo-e.txt", &format!("has {}\n{}\n", word(), secret_line()));
    let r = c.go(&[&path]);
    r.code(1).has(&format!("note: no word file ({WORDS}): the private word scan was skipped, credentials only\n"));
    assert_eq!(r.hits(), [format!("{path}:2  SECRET-assignment")]);
    c.go(&[&c.put("out/demo-f.txt", "clean\n")]).code(0).has("no word file");
}

#[test]
fn words_file_key_in_config() {
    let c = Case::new();
    std::fs::remove_file(c.0.p(WORDS)).unwrap();
    c.put_bytes("private/demo-words.txt", format!("\u{feff}{}\r\n", word()).as_bytes());
    c.cfg(r#"{"words_file": "private/demo-words.txt"}"#);
    let path = c.put("out/demo-g.txt", &format!("has {}", word()));
    c.go(&[&path]).code(1).has("word file 'private/demo-words.txt': 1 word(s)");
    let outside = c.0.top.0.join("demo-abs-words.txt");
    wf(&outside, &word());
    c.0.set_cfg(|cfg| cfg["outscan"]["words_file"] = outside.to_string_lossy().into_owned().into());
    c.go(&[&path]).code(1).has("demo-abs-words.txt': 1 word(s)");
}

#[test]
fn word_file_with_only_comments() {
    let c = Case::new();
    c.put(WORDS, "# nothing\n\n");
    c.go(&[&c.put("out/demo-i.txt", &format!("has {}", word()))]).code(0).has("holds no word");
}

// ---------------------------------------------------------------- files that are not scanned

#[test]
fn binary_file_is_skipped_with_note() {
    let c = Case::new();
    let mut data = b"\x00\x01\x02".to_vec();
    data.extend(secret_line().bytes());
    let path = c.put_bytes("out/demo.dat", &data);
    let r = c.go(&[&path]);
    r.code(0).has(&format!("NOT SCANNED: {path}  binary file (NUL byte)"));
    r.has("outscan: PARTIAL - 0 file(s) scanned, 0 hit, 1 file(s) NOT scanned (check by hand)");
}

#[test]
fn pdf_is_not_readable_and_images_only_counted() {
    let c = Case::new();
    c.put("out/demo.PDF", &secret_line());
    c.put("out/demo.png", &secret_line());
    let r = c.go(&[&c.at("out")]);
    r.code(0).has("NOT SCANNED: ").has("demo.PDF  pdf file (text not readable here)");
    r.has("1 image / program file(s) without text");
    c.put("out/..pdf", &secret_line());
    c.go(&[&c.at("out")]).code(1).has("..pdf:1  SECRET-assignment"); // no extension: a text file
}

#[test]
fn large_file_is_skipped_with_note() {
    let c = Case::new();
    c.cfg(r#"{"max_kb": 1}"#);
    let big = c.put("out/demo-big.txt", &format!("{}\n{}", secret_line(), "x".repeat(3000)));
    c.go(&[&big]).code(0).has("larger than 1 KB (outscan.max_kb)");
    c.go(&[&c.put("out/demo-small.txt", &secret_line())]).code(1);
}

#[test]
fn bad_max_kb_is_exit_2() {
    let c = Case::new();
    let path = c.put("out/demo-j.txt", "x");
    for bad in [r#""lots""#, "0", "-1", "true", "[1, 2]", r#""nan""#] {
        c.cfg(&format!("{{\"max_kb\": {bad}}}"));
        c.go(&[&path]).code(2).has("workflow.config.json: outscan.max_kb must be a positive number (KB).");
    }
    c.cfg(r#"{"max_kb": ""}"#);
    c.go(&[&path]).code(0);
}

// ---------------------------------------------------------------- cannot run

#[test]
fn missing_path_is_exit_2_with_fix() {
    let c = Case::new();
    let path = c.at("out/demo-missing.txt");
    let r = c.go(&[&path]);
    r.code(2);
    assert_eq!(r.text, format!("outscan: CANNOT RUN - path not found: {path}. Give an existing file or folder.\n"));
}

#[test]
fn link_in_a_folder_is_exit_2() {
    let c = Case::new();
    c.put("out/demo-r.txt", "x");
    if dir_link(&c.0.top.0.join("demo-link-target"), &c.0.p("out/demo-link")) {
        c.go(&[&c.at("out")]).code(2).has("outscan: CANNOT RUN - REFUSED: junction / symlink");
    }
}

#[test]
fn wrong_options_are_exit_2_on_stderr() {
    let c = Case::new();
    c.go(&[]).code(2).has("q flow outscan: ");
    c.go(&["x", "--nope"]).code(2).has("q flow outscan: unrecognized arguments: --nope\n");
    let help = run_in(&["outscan", "--help"], None);
    help.ok().has("usage: q flow outscan [-h] [--json] [--out OUT] path [path ...]\n");
}

#[test]
fn not_a_project_is_refused() {
    let c = Case::new();
    let path = c.put("out/demo-k.txt", "x");
    std::fs::remove_file(c.0.p(crate::testkit::CFG)).unwrap();
    c.go(&[&path]).code(1).has("REFUSED: ").has("is not a project root");
}

#[test]
fn out_file_rules() {
    let c = Case::new();
    let path = c.put("out/demo-l.txt", "x");
    let refused = |out: &str, why: &str| {
        c.go(&[&path, "--out", out]).code(2).has("outscan: CANNOT RUN - --out").has(why);
    };
    refused(&c.at(""), "is the project root; give a file name.");
    refused(&c.at("docs"), "is a folder; give a file name.");
    refused(&c.at("docs/none/r.txt"), "the folder does not exist.");
    refused(&c.at(".git/r.txt"), ".git (version control data).");
    refused(&c.at("AGENTS.md"), "protected path: AGENTS.md.");
    refused(&c.at(".workflow/trash/r.txt"), "the trash folder or a folder that holds it.");
    refused(&c.at(".workflow/scripts/r.txt"), "flow file: .workflow/scripts/.");
    refused(" ", "--out is empty; give a new file name inside the project.");
    let keep = c.put("docs/demo-precious.txt", "demo text that must stay\n");
    refused(&keep, "already exists; give a new file name (the report never replaces a file).");
    assert_eq!(rf(Path::new(&keep)), "demo text that must stay\n");
    let outside = c.0.top.0.join("demo-outscan-outside.txt");
    refused(&outside.to_string_lossy(), "must be a file inside the project; give a path such as .workflow/report.txt.");
    refused(&c.at("docs/../../demo-outscan-outside.txt"), "inside the project");
    assert!(!outside.exists());
    let target = c.0.top.0.join("demo-out-link-target");
    if dir_link(&target, &c.0.p("docs/demo-out-link")) {
        refused(&c.at("docs/demo-out-link/report.txt"), "goes through a link (symlink / junction).");
        assert!(!target.join("report.txt").exists());
    }
}

// ---------------------------------------------------------------- output

#[test]
fn json_has_no_value_and_no_word() {
    let c = Case::new();
    let path = c.put("out/demo-m.txt", &format!("has {}\n{}\n", word(), secret_line()));
    let r = c.go(&[&path, "--json"]);
    let d = json(&r.code(1).text);
    let keys: Vec<&String> = d.as_object().unwrap().keys().collect();
    let want = "result scanned hits hit_files by_code skipped media words hits_total skipped_total";
    assert_eq!(keys, want.split(' ').collect::<Vec<_>>());
    assert_eq!((&d["result"], &d["scanned"], &d["hit_files"]), (&"hit".into(), &1.into(), &1.into()));
    let hits: Vec<(i64, &str)> = d["hits"]
        .as_array()
        .unwrap()
        .iter()
        .map(|h| (h["line"].as_i64().unwrap(), h["code"].as_str().unwrap()))
        .collect();
    assert_eq!(hits, [(1, "WORD"), (2, "SECRET-assignment")]);
    assert_eq!(d["by_code"], json(r#"{"WORD": 1, "SECRET-assignment": 1}"#));
}

#[test]
fn json_clean_and_partial() {
    let c = Case::new();
    let d = json(&c.go(&[&c.put("out/demo-n.txt", "clean"), "--json"]).code(0).text);
    assert_eq!(d["result"], Value::from("ok"));
    let d = json(&c.go(&[&c.put("out/demo-o.pdf", "x"), "--json"]).code(0).text);
    assert_eq!((&d["result"], d["skipped"].as_array().unwrap().len()), (&"partial".into(), 1));
}

#[test]
fn summary_is_capped_and_out_file_has_all_and_no_value() {
    let c = Case::new();
    for i in 0..80 {
        c.put(&format!("out/many/f{i:02}.txt"), &secret_line());
    }
    let many = c.at("out/many");
    let r = c.go(&[&many]);
    r.code(1).has("... 43 more line(s); full report: rerun with --out <file>\n");
    assert_eq!(r.text.lines().count(), 40);
    let report = c.at("demo-outscan-report.txt");
    let r = c.go(&[&many, "--out", &report]);
    r.code(1).has(&format!("more line(s); full report: {report}\n"));
    assert_eq!(r.text.lines().count(), 40);
    let full = rf(Path::new(&report));
    no_leak(&full);
    assert_eq!((full.matches("  SECRET-assignment").count(), full.contains('\r')), (80, false));
    assert!(full.ends_with("(SECRET-assignment 80); 80 file(s) scanned\n"));
    let report = c.at("demo-outscan-report.json");
    c.go(&[&c.at("out/many/f00.txt"), "--json", "--out", &report]).code(1);
    let d = json(&rf(Path::new(&report)));
    assert!(d["hits"].as_array().unwrap().len() == 1 && d.get("hits_total").is_none());
}

#[test]
fn json_is_capped_under_30000_chars() {
    let c = Case::new();
    let dir = format!("out/many/{}", "long-folder-name-".repeat(4));
    for i in 0..260 {
        c.put(&format!("{dir}/f{i:03}.txt"), &secret_line());
    }
    let r = c.go(&[&c.at("out/many"), "--json"]);
    assert!(qlib::text::len(&r.text) <= 30001);
    let d = json(&r.text);
    assert_eq!(d["hits_total"], Value::from(260));
    assert_eq!(d["more"], Value::from("rerun with --out <file> for the full report"));
}

#[test]
fn read_only() {
    let c = Case::new();
    c.put("out/demo-p.txt", &secret_line());
    let before = files(&c.0.w);
    c.go(&[&c.at("out")]).code(1);
    assert!(files(&c.0.w) == before);
}

#[test]
fn no_leak_can_fail() {
    let fails = |t: String| std::panic::catch_unwind(|| no_leak(&t)).is_err();
    assert!(fails(format!("line with {}", token())) && fails(format!("something {}", word().to_uppercase())));
    assert!(!fails("nothing".into()));
}
