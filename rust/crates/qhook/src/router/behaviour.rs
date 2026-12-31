//! What the router says and when it keeps quiet (the review of 2026-12-22).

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
    assert!(typed.contains("/q-write:report"), "{typed}");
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
    assert!(Lab::new(ON).event(&main).contains("/q-write:report"), "claude --agent <name> is a main session");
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
    assert_eq!(match_figure("このパラグラフをもっと簡潔に書き直してください"), "");
}

#[test]
fn a_figure_of_code_is_a_figure() {
    for prompt in [
        "Vẽ sơ đồ tuần tự cho hàm đăng nhập",
        "Draw an ER diagram for the database schema",
        "この関数のフローチャートを描いて",
        "コンポーネント図を作成して",
        "Minh hoạ luồng duyệt đơn bằng một sơ đồ",
    ] {
        assert_eq!(match_figure(prompt), "/q-design:diagram", "{prompt}");
    }
    for prompt in ["Create a diagram component in React", "Write a function that draws a flowchart", "図の描画コンポーネントを修正して", "図を描いてくれるライブラリを探して"] {
        assert_eq!(match_figure(prompt), "", "{prompt}");
    }
    for prompt in ["Vẽ biểu đồ doanh thu của app", "Draw a chart of test results by week"] {
        assert_eq!(match_figure(prompt), "/q-design:chart", "{prompt}");
    }
    assert_eq!(match_figure("Vẽ biểu đồ bằng React trong component này"), "");
}

#[test]
fn a_latin_word_beside_a_kana() {
    assert!(has_word("HTMLで作って", &["html"]) && !has_word("HTML5で作って", &["html"]) && !has_word("autohtml", &["html"]));
    assert!(chat_command("auto の状態を確認") && !chat_command("autoモードの設定を確認して"));
    assert!(!chat_command("Viết hàm gửi mail tự động khi đơn hàng đổi trạng thái"));
    let apart = |s: &str| has_word_at(s, &["kb"], Edge::Apart);
    assert!(!apart("サイズをKBで表示") && apart("KB を検索") && !apart("500KB"));
}

/// "One paragraph" with three tasks came back as one block of prose: the line says how the items stand.
#[test]
fn a_short_passage_gets_the_rule_for_items() {
    let notes = "Chị Hà đặt rau, xong trước 15/1. Anh Minh hỏi giá nồi. Bạn Thu mượn loa.";
    let form = |l: &str| l.contains("một gạch đầu dòng") || l.contains("one per bullet") || l.contains("箇条書きにします");
    for ask in [
        "Tóm tắt giúp mình trong một đoạn: Họp tổ thư viện.",
        "Gom các ý này thành 1 đoạn cho gọn nhé:",
        "Nhờ bạn cô đọng lại còn đúng một đoạn:",
        "Viết đoạn kết luận cho báo cáo từ ghi chú:",
        "Please summarize these notes in one short paragraph:",
        "Mình cần một đoạn duy nhất báo cho cả nhóm:",
        "I need a one-paragraph write-up for the trustees:",
        "次のメモを一段落でまとめてください。",
        "段落ひとつで、百字以内にしてもらえますか。",
    ] {
        let line = Lab::new(ON).say(&format!("{ask} {notes}"));
        assert!(form(&line) && !line.contains('…'), "{ask}: {line}");
    }
    for ask in [
        "Viết đoạn kết luận cho báo cáo, viết liền, không gạch đầu dòng:",
        "Please summarize these notes in one paragraph, no bullets:",
        "次のメモを箇条書きにせず一段落でまとめてください。",
        "Viết báo cáo tuần này:",
    ] {
        let line = Lab::new(ON).say(&format!("{ask} {notes}"));
        assert!(line.contains("/q-write:") && !form(&line), "{ask}: {line}");
    }
    for ask in ["Tóm tắt hàm parse() này trong một đoạn", "Summarize this function in one paragraph", "Sửa component để chữ nằm trong một đoạn"] {
        assert!(!Lab::new(ON).say(ask).contains("/q-write:"), "{ask}");
    }
}

#[test]
fn work_in_the_github_folder_counts() {
    let p = Path::new("/w");
    assert_eq!(rel_inside(p, "/w/.github/scripts/a.py", None), ".github/scripts/a.py");
    for hidden in ["/w/.git/a.py", "/w/.github/../.claude/a.py", "/w/../.github/a.py"] {
        assert_eq!(rel_inside(p, hidden, None), "", "{hidden}");
    }
}

/// A pattern of `sure` that does not compile would only be silent.
#[test]
fn what_is_asked_outright_is_well_formed() {
    let known = skills();
    let all = jget(rules(), &["keywords", "writing-prompt"]);
    for rule in jget(all, &["rules"]).as_array().unwrap() {
        let skill = jget(rule, &["skill"]).as_str().unwrap().trim_start_matches('/');
        assert!(skill.is_empty() || known.get(skill) == Some(&false), "{skill}: Claude opens it itself");
    }
    for (rule, any, sure, asks) in [
        (jget(rules(), &["keywords", "design-chain"]), "any", "sure", "viết dd"),
        (jget(rules(), &["keywords", "figure"]), "diagram", "diagram-sure", "vẽ sơ đồ"),
        (jget(rules(), &["keywords", "figure"]), "chart", "chart-sure", "vẽ biểu đồ"),
    ] {
        assert!(asks_outright(asks, rule, any, sure));
    }
    let mut patterns = 0;
    let names = |key: &str, sure: &str| strs(jget(jget(rules(), &["keywords", key]), &[sure]));
    let of_rules = jget(all, &["rules"]).as_array().unwrap().iter().flat_map(|r| strs(jget(r, &["sure"])));
    for p in of_rules
        .chain(names("figure", "chart-sure"))
        .chain(names("figure", "diagram-sure"))
        .chain(names("design-chain", "sure")) {
        assert!(sure_pattern(p).is_some(), "{p}");
        patterns += 1;
    }
    assert!(patterns >= 17, "{patterns}");
}

const CODE: &str = r#"{"enabledPlugins": {"q-lang@qkit": true, "q-stack@qkit": true, "q-code@qkit": true}}"#;

/// The start of the text of a skill in the output of the router, and the part before it.
fn skill_in(out: &str) -> (&str, &str) {
    let at = out.find("[qkit] Việc này chạm tới").unwrap_or(out.len());
    let (line, text) = out.split_at(at);
    let name = text.split("skill ").nth(1).and_then(|t| t.split(' ').next()).unwrap_or("");
    (line, name)
}

impl Lab {
    fn tool(&self, tool: &str, input: Value, agent: Option<&str>) -> String {
        let mut data = vec![
            ("hook_event_name", "PostToolUse".into()),
            ("tool_name", tool.into()),
            ("tool_use_id", format!("t{}", now()).into()),
            ("tool_input", input),
        ];
        data.extend(agent.map(|a| ("agent_id", Value::from(a))));
        self.event(&data)
    }

    fn edit(&self, rel: &str) -> String {
        self.tool("Edit", obj! {"file_path" => rel}, None)
    }
}

#[test]
fn the_text_of_a_skill_comes_once_with_the_first_file() {
    let lab = Lab::new(CODE);
    lab.write("package.json", r#"{"dependencies": {"react": "1"}}"#);
    lab.say("sửa code");
    let first = lab.edit("src/a.py");
    assert!(first.contains("# Python") && first.contains("## Working rules"), "the whole body: {first}");
    let (line, name) = skill_in(&first);
    assert!(line.contains("/q-code:change") && name == "q-lang:python", "next to the reminder of the event");
    assert_eq!(lab.edit("src/b.py"), "", "once per session, and the reminder once per turn");
    assert_eq!(skill_in(&lab.edit("src/a.tsx")).1, "q-stack:frontend", "the framework first");
    assert_eq!(skill_in(&lab.edit("src/a.tsx")).1, "q-lang:typescript");
    assert_eq!(skill_in(&lab.edit("src/a.css")).1, "q-lang:css");
    assert_eq!(skill_in(&lab.edit("public/help.html")).1, "q-lang:html", "a page, its style and its code all have a place");
    assert_eq!(lab.edit("db/a.sql"), "", "five per session");
    let start = |source: &str| lab.event(&[("hook_event_name", "SessionStart".into()), ("source", source.into())]);
    start("compact");
    assert_eq!(skill_in(&lab.edit("db/a.sql")).1, "q-lang:sql", "a compact took the texts away");
}

#[test]
fn a_slide_file_or_a_paper_page_gets_no_rules_for_web_pages() {
    let after = |skill: &str| {
        let lab = Lab::new(CODE);
        lab.write("out/slides.html", "<style>\n@page { size: 1280px 720px; }\n</style>");
        lab.write("src/index.html", "<form data-to='support@pagerduty'></form>");
        lab.say("làm slide");
        lab.tool("Skill", obj! {"skill" => skill}, None);
        lab
    };
    for skill in ["q-design:deck", "q-design:print"] {
        let lab = after(skill);
        assert_eq!(skill_in(&lab.edit("out/slides.html")).1, "", "{skill}");
        assert_eq!(skill_in(&lab.say("sửa out/slides.html và viết out/new.html")).1, "", "a file still to be written");
        assert_eq!(skill_in(&lab.edit("src/a.py")).1, "q-lang:python", "code still gets its rules");
        assert_eq!(skill_in(&lab.say("sửa form trong src/index.html")).1, "q-lang:html", "a web page later in the session");
    }
    let lab = after("q-design:deck");
    lab.tool("Skill", obj! {"skill" => "q-design:web"}, None);
    assert_eq!(skill_in(&lab.say("tạo out/new.html")).1, "q-lang:html", "the work on paper is over");
    let lab = Lab::new(CODE);
    lab.say("/q-design:print dàn trang out/report.html");
    lab.write("out/report.html", "<style>@page { size: A4; }</style>");
    assert_eq!(skill_in(&lab.edit("out/report.html")).1, "", "the user typed it");
    assert_eq!(skill_in(&lab.edit("src/a.css")).1, "q-lang:css", "a file for paper has its style inside");
}

#[test]
fn an_item_that_missed_its_mark_waits_for_a_switch() {
    let lab = Lab::new(ON);
    lab.write("kb.config.json", r#"{"issue_id_patterns": ["ABC-\\d+"]}"#);
    let (ask, send) = ("ABC-12 là về việc gì?", "Báo cáo tháng này sắp gửi khách, kiểm tra giúp em");
    assert_eq!((lab.say(ask), lab.say(send)), (String::new(), String::new()));
    let start = || lab.event(&[("hook_event_name", "SessionStart".into()), ("source", "clear".into())]);
    assert_eq!(start(), "", "nobody turned it off: nothing to report");
    lab.write(".claude/qkit.auto.json", r#"{"chains": {"design": false}, "items": {"kb-first": true, "review": true}}"#);
    assert!(lab.say(&format!("{ask} ")).contains("/q-kb:search") && lab.say(&format!("{send} ")).contains("/q-review:doc"));
}

#[test]
fn a_file_named_in_a_prompt_or_a_command_counts() {
    let lab = Lab::new(CODE);
    lab.write("db/a.sql", "");
    assert_eq!(skill_in(&lab.say("Thêm hàm total vào src/new.py")).1, "q-lang:python");
    assert_eq!(skill_in(&lab.shell("cat db/a.sql", 0)).1, "q-lang:sql");
    let lab = Lab::new(CODE);
    assert_eq!(lab.say("/q-lang:python sửa src/new.py"), "", "the user typed that skill");
    assert_eq!(lab.edit("src/b.py").matches("[qkit]").count(), 1);
    assert_eq!(skill_in(&lab.say("/q-code:change sửa src/A.java")).1, "q-lang:java", "a command that names a file");
}

#[test]
fn a_sub_agent_gets_the_text_but_no_reminder() {
    let lab = Lab::new(CODE);
    lab.say("sửa code");
    lab.edit("src/a.py");
    let agent = |id: &str| lab.tool("Edit", obj! {"file_path" => "src/a.py"}, Some(id));
    let out = agent("a1");
    assert!(out.starts_with("[qkit] Việc này") && out.contains("# Python") && !out.contains("/q-code:change có"), "{out}");
    assert_eq!(agent("a1"), "");
    assert_eq!(skill_in(&agent("a2")).1, "q-lang:python", "another agent, another context");
}

#[test]
fn a_skill_without_its_folder_is_tried_once_and_not_counted_as_sent() {
    let lab = Lab::new(CODE);
    lab.write("package.json", r#"{"dependencies": {"react": "1"}}"#);
    lab.write("no-folder/q-stack-frontend", "");
    lab.say("sửa code");
    let agent = || lab.tool("Edit", obj! {"file_path" => "src/a.tsx"}, Some("a1"));
    assert_eq!(agent(), "", "the framework comes first, but has no folder");
    assert_eq!(skill_in(&agent()).1, "q-lang:typescript", "it does not stand in the way of the next one");
    assert_eq!(agent(), "");
    let entry = Store::new(&lab.project, Some(&lab.top.join("state"))).session("s1");
    assert_eq!(skills::sent_to(&entry, "a1"), ["q-lang:typescript"]);
}

#[test]
fn no_text_without_the_plugin_or_with_the_item_off() {
    let lab = Lab::new(r#"{"enabledPlugins": {"q-code@qkit": true}}"#);
    lab.say("sửa code");
    let line = lab.edit("src/a.py");
    assert!(line.contains("/q-code:change") && skill_in(&line).1.is_empty(), "{line}");
    assert_eq!(skill_in(&lab.edit("a.go")).1, "q-code:go");
    let lab = Lab::new(CODE);
    lab.write(".claude/qkit.auto.json", r#"{"items": {"skill-hint": false}, "session_line": false}"#);
    lab.say("sửa code");
    assert!(skill_in(&lab.edit("src/a.py")).1.is_empty());
}

#[test]
fn work_that_nobody_typed_gets_the_text_too() {
    let lab = Lab::new(CODE);
    lab.say(REPORT);
    let out = lab.edit("src/a.py");
    assert!(out.starts_with("[qkit] Việc này") && !out.contains("/q-code:change có"), "{out}");
}

#[test]
fn the_skill_that_a_request_names() {
    let present: BTreeSet<String> = ["q-write", "q-design"].map(str::to_owned).into();
    for (prompt, skill) in [
        ("Dịch file này sang tiếng Nhật", "/q-write:translate"),
        ("Biên dịch lại dự án rồi chạy dịch vụ", ""),
        ("Build takes 10 minutes, make it faster", ""),
        ("Viết báo cáo tuần cho dự án", "/q-write:report"),
        ("Viết mail xin lùi hạn nộp tài liệu", "/q-write:mail"),
        ("Viết hàm gửi mail trong module notify", ""),
        ("Viết test cho humanize/time.py", ""),
        ("Dựng bộ slide 16:9 rồi xuất PDF", "/q-design:deck"),
        ("Viết nội dung thuyết trình cho buổi họp", "/q-write:present"),
        ("Tóm tắt cuộc họp này thành 5 ý", "/q-write:digest"),
        ("Viết tool kiểm cấu hình, in tóm tắt trước", ""),
        ("Viết lại đoạn này cho gọn", "/q-write:edit"),
        ("この報告書をレビューしてください", ""),
        ("月次報告書をA4の印刷用PDFにしてください", "/q-design:print"),
        // asked outright: the subject may be code
        ("Viết mail báo khách về bug đăng nhập", "/q-write:mail"),
        ("Viết mail cho sếp về chức năng mới", "/q-write:mail"),
        ("Write an email about the API outage", "/q-write:mail"),
        ("Dịch README của app sang tiếng Nhật", "/q-write:translate"),
        ("Write a report on the database outage", "/q-write:report"),
        ("Viết báo cáo tuần, nhớ kiểm tra số liệu", "/q-write:report"),
        ("動作確認の報告書を書いてください", "/q-write:report"),
        ("バーコードの説明文を翻訳して", "/q-write:translate"),
        ("部品表を英訳してください", "/q-write:translate"),
        ("レコードの一覧を要約してください", "/q-write:digest"),
        ("スライドをHTMLで作ってください", "/q-design:deck"),
        // the words name a part of the program
        ("Write a test for the email sender", ""),
        ("Write an email sender service", ""),
        ("Write a test for the report generator", ""),
        ("Viết validate cho trường email", ""),
        ("Viết test cho màn hình báo cáo", ""),
        ("Write a client to talk to the server", ""),
        ("Viết lời nói đầu cho tài liệu", ""),
        ("Write a function that translates labels into Japanese", ""),
        ("チャットアプリの画面を作成して", ""),
        ("メールアドレス欄を作成して", ""),
        ("メール送信APIを書いてください", ""),
        ("このdiffを要約して", ""),
        ("Write an email regex", ""),
        ("Write a mail merge script", ""),
        ("Write email parsing logic", ""),
        ("Write the report export function", ""),
        ("Write a report generator", ""),
        ("Viết thư viện gửi mail", ""),
        ("Viết mail template bằng React", ""),
        ("Không cần viết mail, chỉ cần sửa code", ""),
        ("Không cần viết báo cáo, chỉ sửa bug", ""),
        ("Cần sửa hàm viết mail trong notify", ""),
        ("英語に翻訳してくれる関数を書いて", ""),
        ("この関数をRustに翻訳して", ""),
        ("チャットを作って", ""),
        ("Don't write any release notes, just tag the commit", ""),
        ("Write e-mails to the three vendors", "/q-write:mail"),
        ("Draft a Slack message letting the team know about the move", "/q-write:mail"),
        ("Write an email regarding the API outage", "/q-write:mail"),
        ("Compose an e-mail reminding everyone about the test freeze", "/q-write:mail"),
        ("Write a short mail about the bug in the script", "/q-write:mail"),
        ("Then write mail to the outbox table", ""),
        ("翻訳ファイルのキーをソートするスクリプトを書いて", ""),
        ("mock the translation API in the integration tests", ""),
        ("この議事録、送る前に誤りがないかチェックだけお願いします", ""),
        ("報告書を作成してくれる機能を実装して", ""),
        // code words beside a document
        ("Summarize the meeting with the client", "/q-write:digest"),
        ("Tóm tắt cuộc họp với client", "/q-write:digest"),
        ("Tóm tắt kết quả test tuần này", "/q-write:digest"),
        ("Rút gọn đoạn mô tả màn hình này", "/q-write:edit"),
        ("このアプリの紹介文を校正して", "/q-write:edit"),
        ("アドレス変更のお知らせを校正してください", "/q-write:edit"),
        ("この文書を英語に翻訳してくれませんか", "/q-write:translate"),
        // spoken reports, questions, short passages
        ("Viết giúp mình lời báo cáo miệng khoảng 1 phút cho họp sáng mai", "/q-write:present"),
        ("Họ sẽ hỏi khó gì? Chuẩn bị giúp mình câu trả lời", "/q-write:present"),
        ("来週の会議で口頭報告します。話す原稿を書いてください。チャットで回答してください。", "/q-write:present"),
        ("Give me at most 4 slides and what I say on each", "/q-write:present"),
        ("Write an opening of about 30 seconds and a closing for my talk to the warehouse staff.", "/q-write:present"),
        ("Mình trình bày đề nghị này thứ Sáu. Giám đốc sẽ hỏi gì, và mình trả lời thế nào?", "/q-write:present"),
        ("この提案を来週部長に説明します。想定される質問と回答を用意してください。", "/q-write:present"),
        ("口頭で合意した内容を議事録にまとめて", "/q-write:digest"),
        ("口頭で依頼された作業を一覧にまとめてください", ""),
        ("Lên lịch họp, mọi người có thể hỏi Lan nếu cần", ""),
        ("Viết hướng dẫn sử dụng, người dùng có thể hỏi trợ lý ảo", ""),
        ("Prepare the list of guests; will they ask for parking?", ""),
        ("Give me a list of what I say too often in my essays", ""),
        ("お客様からの質問にチャットで回答する文章を書いてください", "/q-write:mail"),
        ("チャットで返答する文案を作成して", "/q-write:mail"),
        ("報告書の「まとめ」に入れる文章を、下のメモから書いてください", "/q-write:edit"),
        ("会議で配るA4一枚の報告書を書いてください", "/q-write:report"),
        ("Draft talking points for the budget meeting", "/q-write:present"),
        ("I present plan.md to the regional manager on Friday. What will she ask, and what do I say?", "/q-write:present"),
        ("Chuẩn bị giúp mình những câu họ có thể hỏi về đề nghị này", "/q-write:present"),
        ("Write a short passage of about 70 words for the staff magazine", "/q-write:edit"),
        ("Viết đoạn tóm tắt mở đầu báo cáo khảo sát, khoảng 80 chữ", "/q-write:edit"),
        ("Write a short blurb for the staff newsletter", "/q-write:edit"),
        ("報告書に載せるまとめの段落を150字で書いてください。チャットで回答してください。", "/q-write:edit"),
        ("Tóm tắt đoạn ngắn này", "/q-write:digest"),
        ("Viết đoạn ngắn code đọc file CSV", ""),
        ("段落のコンポーネントを作成して", ""),
        ("Write what to say in the error message of the login function", ""),
        ("Viết mail gồm một đoạn mở đầu và lịch họp", "/q-write:mail"),
    ] {
        assert_eq!(match_writing(prompt, &Style::default(), &present), skill, "{prompt}");
    }
    let only: BTreeSet<String> = ["q-write".to_owned()].into();
    assert_eq!(match_writing("Dựng bộ slide 16:9 rồi xuất PDF", &Style::default(), &only), "", "q-design is off");
}

#[test]
fn the_design_chain_opens_for_writing_a_design() {
    for (prompt, opens) in [
        ("Viết DD cho module đăng ký", true),
        ("この要件をもとに詳細設計書を作成してください", true),
        ("Draft the detailed design of the export job", true),
        ("Thiết kế lại trang đăng nhập cho đẹp", false),
        ("Màn hình bị vỡ layout, sửa giúp", false),
        ("Review tài liệu thiết kế chi tiết này", false),
        ("Dịch tài liệu thiết kế sang tiếng Việt", false),
        ("Viết code theo DD này", false),
        ("設計書のレビューをお願いします", false),
        ("Viết tài liệu thiết kế chi tiết cho module thanh toán, kèm sơ đồ luồng", true),
        ("Write the detailed design including a sequence diagram", true),
        ("申し訳ありませんが、詳細設計書を作成してください", true),
        ("要件を確認して詳細設計書を作成してください", true),
        ("機能一覧をもとに基本設計書を作成してください", true),
        ("Viết DD cho module export, có mục test", true),
        ("DDを作成してください", true),
        ("Tạo checklist review DD", false),
        ("Write tests from the design document", false),
        ("詳細設計書を確認してください", false),
        ("Viết tóm tắt tài liệu thiết kế", false),
        ("Viết slide giới thiệu thiết kế chi tiết", false),
        ("Viết bản dịch tiếng Nhật cho tài liệu thiết kế", false),
    ] {
        assert_eq!(asks_for_design(prompt), opens, "{prompt}");
    }
    let lab = Lab::new(ON);
    lab.write(".claude/qkit.auto.json", "{}");
    assert!(lab.say("Viết DD cho module đăng ký").contains("thiết kế 2/10"));
    assert!(lab.say("Dịch mail này sang tiếng Nhật").contains("/q-write:translate"), "the next request is no design work");
    let written = |file: &str| {
        let lab = Lab::new(ON);
        lab.write(".claude/qkit.auto.json", "{}");
        lab.say("Viết DD cho module đăng ký");
        lab.say("tiếp đi");
        lab.edit(file)
    };
    assert!(written("docs/DD_login.html").contains("/10]"), "no item speaks for it: {}", written("docs/DD_login.html"));
    assert!(written("docs/DD_login.md").contains("/10]"));
    assert_eq!(written("web/login.html"), "", "no design file");
}

#[test]
fn the_skill_hints_fit_in_160_characters() {
    for lang in ["vi", "en", "ja"] {
        for name in ["skill-hint", "skill-insert"] {
            let line = line_text(name, lang, &[("skill", "q-lang:typescript"), ("what", "infrastructure code")]);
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
    assert!(skills::table().len() >= 16);
    for row in skills::table() {
        let skill = jget(row, &["skill"]).as_str().unwrap();
        assert_eq!(known.get(skill), Some(&true), "{skill}");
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
        ("n", "1200"),
        ("name", "Rust"),
        ("lang", "rust"),
        ("groups", "OWN|API|ERR|ASYNC|UNSAFE|PERF|PROJ|TEST"),
        ("names", "kb-first, debug"),
        ("on", "10"),
        ("total", "13"),
        ("file", "…ong_name_of_a_file_of_project.rs"),
        ("why", "at least 1200 files use it, 12 KB page(s) hold a decision or risk"),
        ("off", ""),
    ];
    for name in jget(rules(), &["lines"]).as_object().unwrap().keys().filter(|n| !n.starts_with("plugin-")) {
        for lang in ["vi", "en", "ja"] {
            let line = line_text(name, lang, &longest);
            assert!(text::len(&line) <= MAX_LINE && !line.contains('{'), "{name} {lang} {}: {line}", text::len(&line));
        }
    }
}
