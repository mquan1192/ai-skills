//! Optional plugins: lab, video, motion, research. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

/// Start of a secret: `\b` sees a letter in Japanese or Vietnamese text too, so a key written straight
/// after such a word was missed. Takes the character before the key into the match.
macro_rules! edge {
    () => {
        r"(?:^|[^A-Za-z0-9_])"
    };
}
/// End of a secret of fixed length; see `edge`.
macro_rules! end {
    () => {
        r"(?:[^A-Za-z0-9_]|\Z)"
    };
}

pub mod lab;
pub mod motion;
pub mod research;
pub mod video;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("lab import-source", lab::import_source::main),
    ("lab new-skill", lab::new_skill::main),
    ("lab pack-plugin", lab::pack_plugin::main),
    ("lab score-pair", lab::score_pair::main),
    ("lab skill-lint", lab::skill_lint::main),
    ("lab trigger-eval", lab::trigger_eval::main),
    ("motion gsap-lint", motion::gsap_lint::main),
    ("research brief-check", research::brief_check::main),
    ("video cut-commands", video::cut_commands::main),
    ("video cutlist-check", video::cutlist_check::main),
    ("video render-plan", video::render_plan::main),
    ("video srt-check", video::srt_check::main),
    ("video storyboard-check", video::storyboard_check::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("lab import-source", "lab::import_source"),
    ("lab new-skill", "lab::new_skill"),
    ("lab pack-plugin", "lab::pack_plugin"),
    ("lab score-pair", "lab::score_pair"),
    ("lab skill-lint", "lab::skill_lint"),
    ("lab trigger-eval", "lab::trigger_eval"),
    ("motion gsap-lint", "motion::gsap_lint"),
    ("research brief-check", "research::brief_check"),
    ("video cut-commands", "video::cut_commands"),
    ("video cutlist-check", "video::cutlist_check"),
    ("video render-plan", "video::render_plan"),
    ("video srt-check", "video::srt_check"),
    ("video storyboard-check", "video::storyboard_check"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}

#[cfg(test)]
mod secret_edge_tests {
    use qlib::{err::QErr, fs, out};

    /// Key shapes, put together here so that no scanner takes this file for a leak.
    fn keys() -> Vec<String> {
        let (az, dig) = ("aB3dE5gH7j".repeat(4), "ABCD1234EFGH5678");
        vec![
            format!("AKIA{dig}"),
            format!("{}_{az}", "ghp"),
            format!("github{}{az}", "_pat_"),
            format!("{}-{az}", "sk"),
            format!("{}-{az}", "xoxb"),
            format!("{} = \"{az}\"", "password"),
        ]
    }

    fn run(f: fn(&[String]) -> Result<i32, QErr>, words: &[&str]) -> String {
        let v: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
        out::capture(|| f(&v).unwrap_or(99)).0
    }

    #[test]
    fn a_key_straight_after_a_japanese_or_vietnamese_letter_is_found() {
        let d = fs::temp_dir("se_").unwrap_or_default();
        let plugin = d.join("demo");
        let skill = plugin.join("skills").join("s1");
        std::fs::create_dir_all(plugin.join(".claude-plugin")).unwrap_or_default();
        std::fs::create_dir_all(&skill).unwrap_or_default();
        std::fs::write(plugin.join(".claude-plugin").join("plugin.json"), "{\"name\": \"demo\", \"version\": \"1.0.0\"}")
            .unwrap_or_default();
        let brief = d.join("brief.md");
        let word = |p: &std::path::Path| p.to_string_lossy().into_owned();
        let look = |line: &str| {
            let body = format!("---\nname: s1\ndescription: d\n---\nx\n{line}\n");
            std::fs::write(skill.join("SKILL.md"), &body).unwrap_or_default();
            std::fs::write(&brief, &body).unwrap_or_default();
            [
                run(crate::research::brief_check::main, &[&word(&brief)]).contains("looks like a secret"),
                run(crate::lab::skill_lint::main, &[&word(&plugin.join("skills"))]).contains("looks like a secret"),
                run(crate::lab::pack_plugin::main, &["build", &word(&plugin), "--out", &word(&d.join("out"))]).contains("P5 "),
                run(crate::lab::import_source::main, &["scan", &word(&plugin)]).contains("SKILL.md:6"),
            ]
        };
        for (i, key) in keys().iter().enumerate() {
            for (before, after) in [("鍵", "です"), ("khoá", "ạ"), ("", ""), ("(", ")")] {
                let mut want = [true; 4];
                want[2] = i != 5; // pack-plugin has no rule for an assigned password
                assert_eq!(look(&format!("{before}{key}{after}")), want, "{i} {before}");
            }
            if i < 5 {
                assert_eq!(look(&format!("Ab9{key}")), [false; 4], "{i}: part of a longer word");
            }
        }
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }
}

#[cfg(test)]
mod overwrite_tests {
    use qlib::{err::QErr, fs, out};

    type Main = fn(&[String]) -> Result<i32, QErr>;

    fn run(f: Main, words: &[&str]) -> (i32, String) {
        let v: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
        let (o, e, code) = out::capture(|| f(&v).unwrap_or(99));
        (code, o + &e)
    }

    #[test]
    fn a_report_never_replaces_a_file_without_force() {
        let d = fs::temp_dir("ow_").unwrap_or_default();
        let word = |name: &str| d.join(name).to_string_lossy().into_owned();
        for (name, body) in [
            ("a.txt", "a.mp4 | 0 | 1\n"),
            ("a.srt", "1\n00:00:00,000 --> 00:00:02,000\nHello\n"),
            ("a.md", "Target: 5 s\n"),
        ] {
            std::fs::write(d.join(name), body).unwrap_or_default();
        }
        std::fs::create_dir_all(d.join("s1")).unwrap_or_default();
        std::fs::write(d.join("s1").join("SKILL.md"), "---\nname: s1\ndescription: d\n---\nx\n").unwrap_or_default();
        let (cuts, srt, story, skill) = (word("a.txt"), word("a.srt"), word("a.md"), word("s1"));
        let commands: [(Main, Vec<&str>); 5] = [
            (crate::video::cutlist_check::main, vec![&cuts]),
            (crate::video::srt_check::main, vec![&srt]),
            (crate::video::storyboard_check::main, vec![&story]),
            (crate::lab::skill_lint::main, vec![&skill]),
            (crate::lab::import_source::main, vec!["scan", &skill]),
        ];
        for (i, (f, words)) in commands.into_iter().enumerate() {
            let report = word(&format!("report{i}"));
            let read = || std::fs::read_to_string(&report).unwrap_or_default();
            let with = |more: &[&str]| run(f, &[words.as_slice(), &["--out", &report], more].concat());
            let (_, text) = with(&[]);
            let first = read();
            assert!(!first.is_empty() && !text.contains("already exists"), "{i}: {text}");
            std::fs::write(&report, "mine").unwrap_or_default();
            let (code, text) = with(&[]);
            assert!(code == 2 && text.contains("already exists") && text.contains("--force"), "{i}: {code} {text}");
            assert_eq!(read(), "mine", "{i}");
            with(&["--force"]);
            assert_eq!(read(), first, "{i}");
        }
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    /// The ffmpeg given here is this test program: it must never be started.
    #[test]
    fn an_earlier_cut_is_not_taken_for_a_new_one() {
        let d = fs::temp_dir("oc_").unwrap_or_default();
        std::fs::write(d.join("a.mp4"), "x").unwrap_or_default();
        std::fs::write(d.join("cuts.txt"), "a.mp4 | 0 | 1\na.mp4 | 2 | 3\n").unwrap_or_default();
        let word = |name: &str| d.join(name).to_string_lossy().into_owned();
        let me = std::env::current_exe().unwrap_or_default().to_string_lossy().into_owned();
        for old in ["final.mp4", "cut_002.mp4", "concat.txt"] {
            std::fs::create_dir_all(d.join("o")).unwrap_or_default();
            std::fs::write(d.join("o").join(old), "old").unwrap_or_default();
            let words = [&word("cuts.txt"), "--ffmpeg", &me, "--out-dir", &word("o"), "--run"];
            let (code, text) = run(crate::video::cut_commands::main, &words);
            assert!(code == 2 && text.contains(old) && text.contains("nothing was run"), "{old}: {code} {text}");
            assert!(!text.contains("done;"), "{old}");
            assert_eq!(std::fs::read_dir(d.join("o")).map(Iterator::count).unwrap_or(0), 1, "{old}");
            std::fs::remove_dir_all(d.join("o")).unwrap_or_default();
        }
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }
}
