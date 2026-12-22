//! Port of plugins/q-video/skills/cut/scripts/cut_commands.py @a75a22bf85ff (RS-15).
//!
//! Print the ffmpeg commands for a checked cut list; runs them only with `--run` (never overwrites: `-n`).
//! Exit 0 = printed / done, 1 = the cut list has a FAIL or an ffmpeg command failed, 2 = bad arguments or no ffmpeg.

use super::cutlist_check::{Cut, check, default_base, format_timecode, parse_cutlist};
use super::{join, quote, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::{obj, out, proc};
use std::path::Path;

const SPEC: Spec = Spec::new(
    "cut_commands.py",
    &[
        Opt::value("out-dir"),
        Opt::value("final"),
        Opt::flag("copy"),
        Opt::value("ffmpeg"),
        Opt::value("base-dir"),
        Opt::flag("run"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

/// The punctuation `quote` leaves bare on POSIX.
const SAFE: &str = "-_./:=+,@%";

fn build(cuts: &[Cut], base_dir: &str, out_dir: &str, final_name: &str, copy: bool, ffmpeg: &str) -> (Vec<Vec<String>>, Vec<String>) {
    let mut commands: Vec<Vec<String>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (i, cut) in cuts.iter().enumerate() {
        let name = format!("cut_{:03}.mp4", i + 1);
        let mut argv: Vec<String> = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-ss"].map(str::to_owned).to_vec();
        argv.push(format_timecode(cut.start));
        argv.push("-i".to_owned());
        argv.push(join(base_dir, &cut.source));
        argv.push("-t".to_owned());
        argv.push(format!("{:.3}", cut.end - cut.start));
        if copy {
            argv.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(str::to_owned));
        } else {
            argv.extend(["-c:v", "libx264", "-c:a", "aac"].map(str::to_owned));
        }
        argv.push(join(out_dir, &name));
        commands.push(argv);
        names.push(name);
    }
    let concat: Vec<String> = names.iter().map(|n| format!("file '{n}'")).collect();
    if names.len() == 1 {
        if let Some(last) = commands.first_mut().and_then(|c| c.last_mut()) {
            *last = join(out_dir, final_name);
        }
        return (commands, Vec::new());
    }
    let mut c: Vec<String> = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-f", "concat", "-safe", "0", "-i"]
        .map(str::to_owned)
        .to_vec();
    c.push(join(out_dir, "concat.txt"));
    c.extend(["-c", "copy"].map(str::to_owned));
    c.push(join(out_dir, final_name));
    commands.push(c);
    (commands, concat)
}

fn json_list(c: &[String]) -> Value {
    Value::Array(c.iter().map(|s| Value::from(s.as_str())).collect())
}

/// `q video cut-commands …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let out_dir = a.value("out-dir").unwrap_or("cuts");
    let final_name = a.value("final").unwrap_or("final.mp4");
    let copy = a.flag("copy");
    let run = a.flag("run");
    let src = match read_utf8_sig(file) {
        Ok(s) => s,
        Err(name) => {
            out::line(&format!("cut_commands: cannot read {file} ({name}); give an existing UTF-8 cut list"));
            return Ok(2);
        }
    };
    let base = a.value("base-dir").filter(|s| !s.is_empty()).map_or_else(|| default_base(file), str::to_owned);
    let (cuts, errors) = parse_cutlist(&src);
    let mut findings = errors;
    findings.extend(check(&cuts, &base));
    if findings.iter().any(|f| f.level == "FAIL") || cuts.is_empty() {
        out::line(&format!(
            "cut_commands: REFUSED (the cut list has {} FAIL); run cutlist_check.py on it and fix them first",
            findings.len().max(1)
        ));
        findings.sort_by_key(|f| f.line);
        for f in findings.iter().take(10) {
            out::line(&f.text());
        }
        return Ok(1);
    }
    let given = a.value("ffmpeg").filter(|s| !s.is_empty());
    let ffmpeg: Option<String> = given.map(str::to_owned).or_else(|| proc::which("ffmpeg").map(|p| p.to_string_lossy().into_owned()));
    if run {
        let found = ffmpeg.as_deref().is_some_and(|f| Path::new(f).is_file() || proc::which(f).is_some());
        if !found {
            out::line("cut_commands: ffmpeg not found; pass --ffmpeg <path> or put ffmpeg on PATH");
            return Ok(2);
        }
    }
    let (commands, concat) = build(&cuts, &base, out_dir, final_name, copy, ffmpeg.as_deref().unwrap_or("ffmpeg"));
    let mode = if copy { "stream copy" } else { "re-encode H.264/AAC" };
    if a.flag("json") {
        let v = obj! {
            "result" => if run { "RUN" } else { "PLAN" },
            "cuts" => cuts.len(),
            "mode" => mode,
            "commands" => Value::Array(commands.iter().map(|c| json_list(c)).collect()),
            "concat_txt" => json_list(&concat)
        };
        out::line(&pyjson::dumps(&v, Opts::utf8()));
    } else {
        out::line(&format!(
            "cut_commands: {} ({} cut(s), {mode}, {} command(s); ffmpeg {})",
            if run { "RUN" } else { "PLAN, nothing runs without --run" },
            cuts.len(),
            commands.len(),
            ffmpeg.as_deref().unwrap_or("not found (pass --ffmpeg)")
        ));
        for c in &commands {
            out::line(&quote(c, SAFE));
        }
        if !concat.is_empty() {
            out::line(&format!("# {out_dir}/concat.txt:"));
            out::line(&concat.iter().map(|l| format!("#   {l}")).collect::<Vec<_>>().join("\n"));
        }
    }
    if !run {
        return Ok(0);
    }
    std::fs::create_dir_all(out_dir)?;
    if !concat.is_empty() {
        let mut body = concat.join("\n");
        body.push('\n');
        qlib::fs::write_text_lf(&Path::new(out_dir).join("concat.txt"), &body)?;
    }
    for c in &commands {
        out::flush(); // ffmpeg writes to the same terminal
        let code = match c.split_first() {
            Some((prog, rest)) => std::process::Command::new(prog).args(rest).status()?.code().unwrap_or(-1),
            None => 0,
        };
        if code != 0 {
            out::line(&format!("cut_commands: ffmpeg exited with {code} on: {}", quote(c, SAFE)));
            return Ok(1);
        }
    }
    out::line(&format!("cut_commands: done; final file {}", join(out_dir, final_name)));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cut(src: &str, s: f64, e: f64) -> Cut {
        Cut { line: 1, source: src.to_owned(), start: s, end: e, label: String::new(), start_text: String::new(), end_text: String::new() }
    }

    #[test]
    fn one_cut_goes_straight_to_the_final_file() {
        let (cmds, concat) = build(&[cut("a.mp4", 0.0, 4.0)], "base", "cuts", "final.mp4", true, "ffmpeg");
        assert_eq!(cmds.len(), 1);
        assert!(concat.is_empty());
        let last = cmds.first().and_then(|c| c.last()).cloned().unwrap_or_default();
        assert_eq!(last, join("cuts", "final.mp4"));
        let c0 = cmds.first().cloned().unwrap_or_default();
        assert!(c0.windows(2).any(|w| w == ["-t", "4.000"]));
    }

    #[test]
    fn several_cuts_get_a_concat_command() {
        let (cmds, concat) = build(&[cut("a.mp4", 0.0, 4.0), cut("b.mp4", 1.0, 2.5)], "base", "cuts", "f.mp4", false, "ffmpeg");
        assert_eq!(cmds.len(), 3);
        assert_eq!(concat, vec!["file 'cut_001.mp4'".to_owned(), "file 'cut_002.mp4'".to_owned()]);
    }
}
