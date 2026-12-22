//! Optional plugins: lab, video, motion, research. Frame by RS-04: every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file (04-crate-contracts.md § 1).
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

/// argv = the words after `q`, group word included (RS-04 CHOICE-3). Never exits, never panics.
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
