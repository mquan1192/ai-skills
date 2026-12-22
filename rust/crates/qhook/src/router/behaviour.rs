//! What the router says and when it keeps quiet (the review of 2026-12-22: PL-03, PL-X1, PL-E14, RV-L10, WR-D09).

use super::*;

const ON: &str = r#"{"enabledPlugins": {"q-kb@qkit": true, "q-write@qkit": true, "q-code@qkit": true, "q-review@qkit": true,
                     "q-design@qkit": true}}"#;

struct Lab {
    top: PathBuf,
    project: PathBuf,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

impl Lab {
    fn new(settings: &str) -> Lab {
        let top = qfs::temp_dir("qhook-say-").unwrap();
        let lab = Lab { project: qfs::realpath(&top).join("p"), top };
        lab.write(".claude/settings.json", settings);
        lab.write(".claude/qkit.auto.json", r#"{"chains": {"design": false}}"#);
        lab
    }

    fn write(&self, rel: &str, s: &str) {
        let path = self.project.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, s).unwrap();
    }

    fn event(&self, extra: &[(&str, Value)]) -> String {
        let root = self.project.to_string_lossy().into_owned();
        let mut data: Obj = extra.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect();
        data.insert("session_id".into(), Value::from("s1"));
        data.insert("cwd".into(), Value::from(root.as_str()));
        handle(&data, ROUTER, &root, false, Some(&self.top.join("state")))
    }

    fn say(&self, prompt: &str) -> String {
        self.event(&[("hook_event_name", "UserPromptSubmit".into()), ("prompt", prompt.into())])
    }

    fn shell(&self, command: &str, code: i64) -> String {
        self.event(&[
            ("tool_use_id", format!("t{}", now()).into()),
            ("hook_event_name", "PostToolUse".into()),
            ("tool_name", "Bash".into()),
            ("tool_input", obj! {"command" => command}),
            ("tool_response", obj! {"exit_code" => code}),
        ])
    }

    fn turn(&self) -> i64 {
        int_of(Store::new(&self.project, Some(&self.top.join("state"))).session("s1").get("turn"))
    }
}

const REPORT: &str = "<task-notification>\n<task-id>a1</task-id>\n<result>Báo cáo đã viết xong, dịch sang tiếng Nhật, test \
                      auto status.</result>\n</task-notification>";

#[test]
fn a_turn_nobody_typed_is_silent() {
    let lab = Lab::new(ON);
    assert_eq!(lab.say(REPORT), "");
    assert_eq!(lab.turn(), 0, "not a turn of the user");
    assert_eq!(lab.shell("cargo test", 101), "", "nor the tools of that turn");
    let typed = lab.say("viết báo cáo tuần này");
    assert!(typed.contains("/q-write:edit"), "{typed}");
    assert!(lab.shell("cargo test", 101).contains("/q-code:debug"));
    let wake = "<wake reason=\"mention\"><message trigger=\"true\" from=\"human\" trust=\"principal\">dịch file này sang \
                tiếng Nhật</message></wake>";
    assert!(lab.say(wake).contains("/q-write:translate"));
}

#[test]
fn no_line_tells_to_write_settings() {
    for prompt in ["tắt nhắc tự động", "bật auto all", "turn off auto reminders", "自動リマインダーをオフ", "auto status"] {
        let line = Lab::new(ON).say(prompt);
        assert!(line.contains("q auto status --json"), "{prompt}: {line}");
        assert!(!line.contains("on|off") && !line.contains("--scope") && !line.contains("auto off"), "{line}");
    }
    let long = format!("sửa hàm {} để tự động bật đèn khi trời tối", "xử lý cảm biến ".repeat(8));
    assert_eq!(Lab::new(ON).say(&long), "", "a task that mentions 'tự động' is no question about the reminders");
}

#[test]
fn only_agent_id_marks_a_sub_agent() {
    let prompt = [("hook_event_name", "UserPromptSubmit".into()), ("prompt", Value::from("viết báo cáo tuần"))];
    let mut main = prompt.to_vec();
    main.push(("agent_type", "reviewer".into()));
    assert!(Lab::new(ON).event(&main).contains("/q-write:edit"), "claude --agent <name> is a main session");
    main.push(("agent_id", "a1".into()));
    assert_eq!(Lab::new(ON).event(&main), "");
}

#[test]
fn the_check_before_sending_fits_what_is_sent() {
    for (prompt, skill) in [
        ("Báo cáo tháng này sắp gửi khách, kiểm tra giúp em", "/q-review:doc"),
        ("この報告書を来週お客様に提出します", "/q-review:doc"),
        ("Soát xong rồi, gửi khách hôm nay", "/q-review:doc"),
        ("設計書を来週お客様に提出します", "/q-review:design"),
        ("BD này nộp khách mai", "/q-review:design"),
        ("submit the design tomorrow", "/q-review:design"),
        ("Code này sắp gửi khách", "/q-review:code"),
        ("viết báo cáo", ""),
    ] {
        assert_eq!(match_review_prompt(prompt), skill, "{prompt}");
    }
}

#[test]
fn a_word_that_holds_the_sign_for_figure_is_no_figure() {
    assert_eq!(match_figure("この変更の意図を説明して"), "");
    assert_eq!(match_figure("構成の意図が分かる図を描いて"), "/q-design:diagram");
}

#[test]
fn one_line_per_session_and_skill() {
    let lab = Lab::new(r#"{"enabledPlugins": {"q-lang@qkit": true, "q-stack@qkit": true, "q-code@qkit": true}}"#);
    lab.write("package.json", r#"{"dependencies": {"react": "1"}}"#);
    let edit = |rel: &str| {
        lab.event(&[
            ("hook_event_name", "PostToolUse".into()),
            ("tool_name", "Edit".into()),
            ("tool_use_id", format!("t{}", now()).into()),
            ("tool_input", obj! {"file_path" => rel}),
        ])
    };
    lab.say("sửa code");
    let first = edit("src/a.py");
    assert!(first.contains("/q-lang:python") && first.contains("người dùng"), "{first}");
    assert!(edit("src/b.py").contains("/q-code:change"), "one hint per turn");
    lab.say("sửa tiếp");
    assert!(edit("src/b.py").contains("/q-stack:frontend"));
    lab.say("sửa tiếp nữa");
    assert!(edit("src/b.py").contains("/q-code:change"), "both skills are said already");
    lab.say("thêm bảng");
    assert!(edit("app/migrations/0001.py").contains("/q-lang:sql"), "a second language still gets its line");

    let off = Lab::new(r#"{"enabledPlugins": {"q-code@qkit": true}}"#);
    off.say("sửa code");
    let line = off.event(&[
        ("hook_event_name", "PostToolUse".into()),
        ("tool_name", "Edit".into()),
        ("tool_input", obj! {"file_path" => "src/a.py"}),
    ]);
    assert!(line.contains("/q-code:change"), "{line}");
}

#[test]
fn the_skill_hints_fit_in_160_characters() {
    for lang in ["vi", "en", "ja"] {
        let lang_fields = [("skill", "q-lang:typescript"), ("what", "TypeScript/JS")];
        let stack_fields = [("skill", "q-stack:frontend"), ("what", "sfdx-project.json")];
        for (name, fields) in [("skill-hint", lang_fields), ("skill-hint-stack", stack_fields)] {
            let line = line_text(name, lang, &fields);
            assert!(text::len(&line) <= 160 && !line.contains('{'), "{lang} {}: {line}", text::len(&line));
        }
    }
}

#[test]
fn the_kb_line_of_a_new_session() {
    let lab = Lab::new(r#"{"enabledPlugins": {"q-kb@qkit": true}}"#);
    lab.write("kb.config.json", "{}");
    lab.write(".qkit.json", r#"{"language": "en"}"#);
    lab.write(".qkb/keep", "");
    lab.write("kb/demo/main/a.md", "x");
    let root = lab.project.to_string_lossy().into_owned();
    let note = |source: &str| {
        let data: Obj = [("hook_event_name", "SessionStart"), ("source", source), ("cwd", root.as_str())]
            .iter()
            .map(|(k, v)| ((*k).to_owned(), Value::from(*v)))
            .collect();
        kb_note(data, &root, false)
    };
    for source in ["startup", "clear", "compact", "fork"] {
        assert!(note(source).unwrap().contains("no index yet"), "{source}");
    }
    assert_eq!(note("resume"), None);
    // a folder install has the hook in the settings of the project: not twice
    let hook = r#"{"hooks": [{"type": "command", "command": "q hook kb-session"}]}"#;
    lab.write(".claude/settings.json", &format!(r#"{{"enabledPlugins": {{"q-kb@qkit": true}}, "hooks": {{"SessionStart": [{hook}]}}}}"#));
    assert_eq!(note("startup"), None);
    lab.write(".claude/settings.json", "{}");
    assert_eq!(note("startup"), None, "q-kb is not on");
}

#[test]
fn the_kb_line_after_an_extract_command() {
    let lab = Lab::new(r#"{"enabledPlugins": {"q-kb@qkit": true}}"#);
    lab.write("kb.config.json", "{}");
    lab.write(".qkit.json", r#"{"language": "en"}"#);
    lab.say("hello there");
    let line = lab.shell("unzip docs.zip", 0);
    assert!(line.contains("the user can type /q-kb:update") && line.contains("q kb status"), "{line}");
}

// ---------------------------------------------------------------- the texts

/// `plugin:skill` of every SKILL.md in this repository -> can only be typed.
fn skills() -> std::collections::BTreeMap<String, bool> {
    let plugins = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins");
    let mut out = std::collections::BTreeMap::new();
    for plugin in list_dir(&plugins) {
        for skill in list_dir(&plugins.join(&plugin).join("skills")) {
            let Ok(body) = std::fs::read_to_string(plugins.join(&plugin).join("skills").join(&skill).join("SKILL.md")) else {
                continue;
            };
            let front = body.split("\n---").next().unwrap_or("");
            out.insert(format!("{plugin}:{skill}"), front.contains("disable-model-invocation: true"));
        }
    }
    out
}

/// Every reminder text: (where, language, text).
fn texts() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    let mut add = |place: String, table: &Value| {
        for (lang, t) in table.as_object().into_iter().flatten() {
            out.push((place.clone(), lang.clone(), t.as_str().unwrap_or("").to_owned()));
        }
    };
    for (name, table) in jget(rules(), &["lines"]).as_object().unwrap() {
        add(name.clone(), table);
    }
    for step in jget(chain::config(), &["steps"]).as_array().unwrap() {
        add(format!("chain {}", jget(step, &["n"])), jget(step, &["text"]));
    }
    for (file, body) in [
        ("kb", [include_str!("../data/kb-i18n/vi.json"), include_str!("../data/kb-i18n/en.json"), include_str!("../data/kb-i18n/ja.json")]),
        ("write", [include_str!("../data/write-i18n/vi.json"), include_str!("../data/write-i18n/en.json"), include_str!("../data/write-i18n/ja.json")]),
        ("flow", [include_str!("../data/flow-i18n/vi.json"), include_str!("../data/flow-i18n/en.json"), include_str!("../data/flow-i18n/ja.json")]),
    ] {
        for (lang, body) in ["vi", "en", "ja"].iter().zip(body) {
            for (key, t) in pyjson::loads(body).unwrap().as_object().unwrap() {
                if !["kb.action", "kb.route", "kb.guard", "kb.session", "remind.", "flow.context", "flow.donewatch"]
                    .iter()
                    .any(|k| key.starts_with(k))
                {
                    continue; // texts of commands
                }
                out.push((format!("{file} {key}"), (*lang).to_owned(), t.as_str().unwrap_or("").to_owned()));
            }
        }
    }
    out
}

#[test]
fn every_text_states_a_fact_and_names_a_skill_that_can_run() {
    let known = skills();
    assert!(known.len() > 20 && known.get("q-kb:update") == Some(&true) && known.get("q-kb:search") == Some(&false));
    let name = Re::new(r"/(q-[a-z]+:[a-z-]+)", 0).unwrap();
    for table in ["lang", "stack"] {
        for row in jget(rules(), &[skills::KEY, table]).as_array().unwrap() {
            let skill = jget(row, &["skill"]).as_str().unwrap();
            assert_eq!(known.get(skill), Some(&true), "{table}: {skill}");
        }
    }
    // words that say the user types it
    let typed = [("vi", "gõ"), ("en", "type"), ("ja", "入力")];
    let banned = ["on|off", "--scope", "look it up with", "before you hand over the text", "setup apply", "--apply", "{cmd} {"];
    for (place, lang, t) in texts() {
        assert!(!t.is_empty(), "{place} {lang}");
        for b in banned {
            assert!(!t.contains(b), "{place} {lang}: {t}");
        }
        for m in name.find_iter(&t) {
            let skill = m.as_str().trim_start_matches('/');
            let only_typed = known.get(skill).unwrap_or_else(|| panic!("{place} {lang}: no skill {skill}"));
            let says = typed.iter().any(|(l, w)| *l == lang && t.contains(w));
            assert!(!only_typed || says, "{place} {lang}: /{skill} can only be typed: {t}");
        }
    }
}

#[test]
fn every_line_fits_in_200_characters() {
    let longest = [
        ("skill", "/q-design:chart / /q-design:diagram"),
        ("what", "sfdx-project.json"),
        ("ext", ".pptx"),
        ("k", "1200"),
        ("name", "Rust"),
        ("lang", "rust"),
        ("groups", "OWN|API|ERR|ASYNC|UNSAFE|PERF|PROJ|TEST"),
        ("names", "kb-first, debug"),
        ("on", "10"),
        ("total", "12"),
        ("off", ""),
    ];
    for name in jget(rules(), &["lines"]).as_object().unwrap().keys().filter(|n| !n.starts_with("plugin-")) {
        for lang in ["vi", "en", "ja"] {
            let line = line_text(name, lang, &longest);
            assert!(text::len(&line) <= MAX_LINE && !line.contains('{'), "{name} {lang} {}: {line}", text::len(&line));
        }
    }
}
