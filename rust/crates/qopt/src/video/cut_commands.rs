//! Port of plugins/q-video/skills/cut/scripts/cut_commands.py @a75a22bf85ff.
//!
//! Print the ffmpeg commands for a checked cut list; runs them only with `--run` (never overwrites: `-n`).
//! Exit 0 = printed / done, 1 = the cut list has a FAIL, the sources cannot be joined as they are, or an ffmpeg command
//! failed, 2 = bad arguments or no ffmpeg.
//!
//! Joining needs parts with equal streams (MV-02). With `--size` and `--fps` every part gets the same picture size,
//! frame rate, pixel format and sound; without them `--run` first compares the sources and refuses unequal ones.

use super::cutlist_check::{check, check_lengths, default_base, format_timecode, parse_cutlist, Cut, LENGTH_TOLERANCE};
use super::{is_mp4, join, quote, read_utf8_sig, Finding};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{Re, StaticRe};
use qlib::{obj, out, proc, re_static, text};
use std::path::Path;
use std::time::Duration;

re_static!(SIZE_RX, r"^(\d{2,5})[xX](\d{2,5})$");
re_static!(FPS_RX, r"^(\d{1,3}(?:\.\d{1,3})?|\d{1,6}/\d{1,5})$");
re_static!(STREAM_RX, r"^\s*Stream #\d+:\d+.*?: (Video|Audio): (.*)$");
re_static!(ATTACHED_RX, r"\(attached pic\)");
re_static!(IN_PARENS, r"\([^()]*\)");
re_static!(BIT_RATE, r"^\d+ [kM]b/s$");
re_static!(LENGTH_RX, r"^\s*Duration: (\d+):(\d\d):(\d\d\.\d+)");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&SIZE_RX, &FPS_RX, &STREAM_RX, &ATTACHED_RX, &IN_PARENS, &BIT_RATE, &LENGTH_RX]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

const SPEC: Spec = Spec::new(
    "q video cut-commands",
    &[
        Opt::value("out-dir").help("folder of the parts and of concat.txt (default: cuts)"),
        Opt::value("final").help("a bare name goes into --out-dir; with a folder part, for example ./short.mp4, exactly there"),
        Opt::flag("copy"),
        Opt::value("size").help("WIDTHxHEIGHT every part gets, for example 1280x720 (with --fps)"),
        Opt::value("fps").help("frame rate every part gets, for example 30 or 30000/1001 (with --size)"),
        Opt::value("ffmpeg"),
        Opt::value("base-dir"),
        Opt::flag("run"),
        Opt::flag("json"),
    ],
    &[Pos::one("file")],
);

/// The punctuation `quote` leaves bare on POSIX.
const SAFE: &str = "-_./:=+,@%";

/// What every part of a join must share.
#[derive(Clone)]
struct Equal {
    width: u32,
    height: u32,
    fps: String,
}

#[derive(Clone)]
enum Mode {
    /// `--copy`: no new encoding.
    Copy,
    /// Encode again, keep size, frame rate and sound of the source.
    Encode,
    /// `--size` and `--fps`: encode again to the same streams.
    Equal(Equal),
}

/// `--size` and `--fps` as given; `Err` = what to tell the user.
fn read_mode(copy: bool, size: Option<&str>, fps: Option<&str>) -> Result<Result<Mode, String>, QErr> {
    let (size, fps) = match (size, fps) {
        (None, None) => return Ok(Ok(if copy { Mode::Copy } else { Mode::Encode })),
        (Some(s), Some(f)) => (s, f),
        _ => return Ok(Err("give --size and --fps together".to_owned())),
    };
    if copy {
        return Ok(Err("--size and --fps need a new encoding; leave out --copy".to_owned()));
    }
    let num = |s: &str| s.parse::<u32>().unwrap_or(0);
    let (width, height) =
        re(&SIZE_RX)?.search(text::strip(size)).map_or((0, 0), |m| (num(m.group_str(1)), num(m.group_str(2))));
    if width < 16 || height < 16 || width % 2 != 0 || height % 2 != 0 {
        return Ok(Err(format!(
            "--size {} not usable; give WIDTHxHEIGHT with even numbers of at least 16",
            text::repr(size)
        )));
    }
    let fps = text::strip(fps);
    let rate = match fps.split_once('/') {
        Some((a, b)) => text::py_float(a).zip(text::py_float(b)).map(|(a, b)| a / b),
        None => text::py_float(fps),
    };
    if !re(&FPS_RX)?.is_match(fps) || !rate.is_some_and(|r| (1.0..=240.0).contains(&r)) {
        return Ok(Err(format!(
            "--fps {} not usable; give a number from 1 to 240, or a fraction such as 30000/1001",
            text::repr(fps)
        )));
    }
    Ok(Ok(Mode::Equal(Equal { width, height, fps: fps.to_owned() })))
}

/// The different source files, in the order of the cut list.
fn sources(cuts: &[Cut], base_dir: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in cuts {
        let p = join(base_dir, &c.source);
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// What `ffmpeg -i FILE` says about a file.
#[derive(Debug, PartialEq, Default)]
struct Probe {
    /// The first picture and the first sound stream, without bit rates and stream ids.
    video: Option<String>,
    audio: Option<String>,
    seconds: Option<f64>,
}

impl Probe {
    fn shown(&self) -> String {
        format!("{}; {}", self.video.as_deref().unwrap_or("no picture"), self.audio.as_deref().unwrap_or("no sound"))
    }
}

/// Read the stream lines ffmpeg prints for an input. No ffprobe: only ffmpeg is a stated need of this skill.
fn parse_probe(log: &str) -> Result<Probe, QErr> {
    let mut p = Probe::default();
    for line in text::splitlines(log, false) {
        if p.seconds.is_none()
            && let Some(m) = re(&LENGTH_RX)?.match_start(line)
        {
            let n = |i: usize| text::py_float(m.group_str(i)).unwrap_or(0.0);
            p.seconds = Some(n(1) * 3600.0 + n(2) * 60.0 + n(3));
        }
        let Some(m) = re(&STREAM_RX)?.match_start(line) else {
            continue;
        };
        let (kind, rest) = (m.group_str(1), m.group_str(2));
        if re(&ATTACHED_RX)?.is_match(rest) {
            continue; // cover art
        }
        // "h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1280x720 [SAR 1:1 DAR 16:9], 106 kb/s, 25 fps, 25 tbr"
        let mut plain = rest.to_owned();
        while re(&IN_PARENS)?.is_match(&plain) {
            plain = re(&IN_PARENS)?.sub("", &plain, 0)?;
        }
        let mut kept: Vec<String> = Vec::new();
        for part in plain.split(',').map(text::strip) {
            if part.is_empty()
                || part.ends_with(" tbr")
                || part.ends_with(" tbn")
                || part.ends_with(" tbc")
                || re(&BIT_RATE)?.is_match(part)
            {
                continue;
            }
            kept.push(part.split_whitespace().collect::<Vec<_>>().join(" "));
        }
        let slot = if kind == "Video" { &mut p.video } else { &mut p.audio };
        if slot.is_none() {
            *slot = Some(kept.join(", "));
        }
    }
    Ok(p)
}

fn probe(ffmpeg: &str, file: &str) -> Result<Probe, QErr> {
    let opts = proc::Opts { timeout: Some(Duration::from_secs(60)), ..proc::Opts::default() };
    let args = ["-hide_banner", "-nostdin", "-i", file].map(str::to_owned);
    let res = proc::run(Path::new(ffmpeg), &args, &opts)?;
    parse_probe(&String::from_utf8_lossy(&res.stderr))
}

/// The length of a file in seconds; `None` when ffmpeg does not start or does not tell.
pub(crate) fn length(ffmpeg: &str, file: &str) -> Option<f64> {
    probe(ffmpeg, file).ok()?.seconds
}

fn build(
    cuts: &[Cut],
    base_dir: &str,
    out_dir: &str,
    final_name: &str,
    mode: &Mode,
    ffmpeg: &str,
) -> (Vec<Vec<String>>, Vec<String>) {
    let mut commands: Vec<Vec<String>> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    for (i, cut) in cuts.iter().enumerate() {
        let name = format!("cut_{:03}.mp4", i + 1);
        let mut argv: Vec<String> = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-ss"].map(str::to_owned).to_vec();
        argv.push(format_timecode(cut.start));
        argv.push("-i".to_owned());
        argv.push(join(base_dir, &cut.source));
        if matches!(mode, Mode::Equal(_)) {
            // silence as a second input: the only sound of a clip that has none
            argv.extend(["-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo"].map(str::to_owned));
        }
        argv.push("-t".to_owned());
        argv.push(format!("{:.3}", cut.end - cut.start));
        match mode {
            Mode::Copy => argv.extend(["-c", "copy", "-avoid_negative_ts", "make_zero"].map(str::to_owned)),
            Mode::Encode => argv.extend(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"].map(str::to_owned)),
            Mode::Equal(e) => {
                // `0:a:0?` = the sound of the clip when it has some; it comes first, so the join below picks it
                argv.extend(["-map", "0:v:0", "-map", "0:a:0?", "-map", "1:a:0", "-vf"].map(str::to_owned));
                argv.push(format!(
                    "scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2,pad={w}:{h}:-1:-1,setsar=1,fps={},format=yuv420p",
                    e.fps,
                    w = e.width,
                    h = e.height
                ));
                argv.extend(
                    ["-af", "apad", "-c:v", "libx264", "-c:a", "aac", "-ar", "48000", "-ac", "2"].map(str::to_owned),
                );
            }
        }
        argv.push(join(out_dir, &name));
        commands.push(argv);
        names.push(name);
    }
    let concat: Vec<String> = names.iter().map(|n| format!("file '{n}'")).collect();
    // an equalised part can hold a second, silent sound track; only the join drops it
    if names.len() == 1 && !matches!(mode, Mode::Equal(_)) {
        if let Some(only) = commands.first_mut() {
            only.pop();
            only.extend(faststart(final_name));
            only.push(final_path(out_dir, final_name));
        }
        return (commands, Vec::new());
    }
    let mut c: Vec<String> = [ffmpeg, "-hide_banner", "-loglevel", "error", "-n", "-f", "concat", "-safe", "0", "-i"]
        .map(str::to_owned)
        .to_vec();
    c.push(join(out_dir, "concat.txt"));
    if matches!(mode, Mode::Equal(_)) {
        c.extend(["-map", "0:v:0", "-map", "0:a:0"].map(str::to_owned));
    }
    c.extend(["-c", "copy"].map(str::to_owned));
    c.extend(faststart(final_name));
    c.push(final_path(out_dir, final_name));
    commands.push(c);
    (commands, concat)
}

/// Where the finished file goes: a bare name into the folder of the parts, a name with a folder part exactly there.
/// The user asks for a file by its place; a result left among the parts is not where they look for it.
fn final_path(out_dir: &str, final_name: &str) -> String {
    let folder = Path::new(final_name).parent().is_some_and(|p| !p.as_os_str().is_empty());
    if folder { final_name.to_owned() } else { join(out_dir, final_name) }
}

fn faststart(final_name: &str) -> Vec<String> {
    if is_mp4(final_name) {
        ["-movflags", "+faststart"].map(str::to_owned).to_vec()
    } else {
        Vec::new()
    }
}

fn json_list(c: &[String]) -> Value {
    Value::Array(c.iter().map(|s| Value::from(s.as_str())).collect())
}

const EQUAL_HELP: &str = "a join needs the same picture size, frame rate, pixel format and sound in every part; add --size WIDTHxHEIGHT --fps N (without --copy) to make them equal";
/// Compare the streams of the sources; prints the reason and gives `false` when a join would break.
fn joinable(ffmpeg: &str, files: &[String]) -> Result<bool, QErr> {
    let mut found: Vec<(&String, Probe)> = Vec::new();
    for f in files {
        found.push((f, probe(ffmpeg, f)?));
    }
    let Some((_, first)) = found.first() else {
        return Ok(true);
    };
    let readable = found.iter().all(|(_, p)| p.video.is_some());
    if readable && found.iter().all(|(_, p)| p.video == first.video && p.audio == first.audio) {
        return Ok(true);
    }
    let why = if readable { "the sources differ" } else { "ffmpeg found no picture in a source" };
    out::line(&format!("cut_commands: REFUSED, nothing written: {why}; {EQUAL_HELP}"));
    for (f, p) in found.iter().take(10) {
        out::line(&format!("  {f}: {}", p.shown()));
    }
    Ok(false)
}

/// `q video cut-commands …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let file = a.pos("file").unwrap_or("");
    let out_dir = a.value("out-dir").unwrap_or("cuts");
    let final_name = a.value("final").unwrap_or("final.mp4");
    let run = a.flag("run");
    let mode = match read_mode(a.flag("copy"), a.value("size"), a.value("fps"))? {
        Ok(m) => m,
        Err(msg) => {
            out::line(&format!("cut_commands: {msg}"));
            return Ok(2);
        }
    };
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
    let given = a.value("ffmpeg").filter(|s| !s.is_empty());
    let ffmpeg: Option<String> = given.map(str::to_owned).or_else(|| proc::which("ffmpeg").map(|p| p.to_string_lossy().into_owned()));
    if let Some(ffmpeg) = &ffmpeg {
        findings.extend(check_lengths(&cuts, &base, &|f| length(ffmpeg, f)));
    }
    findings.sort_by_key(|f| (f.level != "FAIL", f.line));
    let fails = findings.iter().filter(|f| f.level == "FAIL").count();
    if fails > 0 || cuts.is_empty() {
        out::line(&format!(
            "cut_commands: REFUSED (the cut list has {} FAIL); run q video cutlist-check on it and fix them first",
            fails.max(1)
        ));
        for f in findings.iter().take(10) {
            out::line(&f.text());
        }
        return Ok(1);
    }
    if run {
        let found = ffmpeg.as_deref().is_some_and(|f| Path::new(f).is_file() || proc::which(f).is_some());
        if !found {
            out::line("cut_commands: ffmpeg not found; pass --ffmpeg <path> or put ffmpeg on PATH");
            return Ok(2);
        }
    }
    let ffmpeg_name = ffmpeg.as_deref().unwrap_or("ffmpeg");
    let (commands, concat) = build(&cuts, &base, out_dir, final_name, &mode, ffmpeg_name);
    let files = sources(&cuts, &base);
    let unequal_risk = files.len() > 1 && !matches!(mode, Mode::Equal(_));
    let mode = match &mode {
        Mode::Copy => "stream copy".to_owned(),
        Mode::Encode => "re-encode H.264/AAC".to_owned(),
        Mode::Equal(e) => format!("re-encode H.264/AAC, every part {}x{} at {} fps", e.width, e.height, e.fps),
    };
    if a.flag("json") {
        let v = obj! {
            "result" => if run { "RUN" } else { "PLAN" },
            "cuts" => cuts.len(),
            "mode" => mode.as_str(),
            "several_sources" => unequal_risk,
            "commands" => Value::Array(commands.iter().map(|c| json_list(c)).collect()),
            "concat_txt" => json_list(&concat),
            "checks" => json_list(&findings.iter().map(Finding::text).collect::<Vec<_>>())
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
        for f in findings.iter().take(10) {
            out::line(&f.text());
        }
        for c in &commands {
            out::line(&quote(c, SAFE));
        }
        if !concat.is_empty() {
            out::line(&format!("# {out_dir}/concat.txt:"));
            out::line(&concat.iter().map(|l| format!("#   {l}")).collect::<Vec<_>>().join("\n"));
        }
        if unequal_risk && !run {
            out::line(&format!("CHECK C06 the cuts come from {} files; {EQUAL_HELP}", files.len()));
        }
    }
    if !run {
        return Ok(0);
    }
    // ffmpeg -n keeps an old file and still ends with 0, so an earlier result would pass for this one
    let mut targets: Vec<String> = commands.iter().filter_map(|c| c.last().cloned()).collect();
    if !concat.is_empty() {
        targets.push(join(out_dir, "concat.txt"));
    }
    if let Some(old) = targets.iter().find(|t| std::fs::symlink_metadata(t).is_ok()) {
        out::line(&format!(
            "cut_commands: {old} already exists, nothing was run; choose another --out-dir, or move the earlier result away"
        ));
        return Ok(2);
    }
    let final_folder = Path::new(final_name).parent().filter(|p| !p.as_os_str().is_empty());
    if let Some(folder) = final_folder.filter(|p| !p.is_dir()) {
        out::line(&format!("cut_commands: the folder {} of --final does not exist, nothing was run", folder.display()));
        return Ok(2);
    }
    if unequal_risk && !joinable(ffmpeg_name, &files)? {
        return Ok(1);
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
    let final_file = final_path(out_dir, final_name);
    out::line(&format!("cut_commands: done; final file {final_file}"));
    let asked: f64 = cuts.iter().map(|c| c.end - c.start).fold(0.0, |a, b| a + b);
    match probe(ffmpeg_name, &final_file)?.seconds {
        Some(real) if (real - asked).abs() > LENGTH_TOLERANCE => out::line(&format!(
            "CHECK C07 the final file is {real:.2} s long, the cut list asks for {asked:.2} s; an out point after the end of a source shortens a part, --copy starts a part at the keyframe before the in point"
        )),
        Some(real) => out::line(&format!(
            "length {real:.2} s, the cut list asks for {asked:.2} s"
        )),
        None => {}
    }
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
        let (cmds, concat) = build(&[cut("a.mp4", 0.0, 4.0)], "base", "cuts", "final.mp4", &Mode::Copy, "ffmpeg");
        assert_eq!(cmds.len(), 1);
        assert!(concat.is_empty());
        let last = cmds.first().and_then(|c| c.last()).cloned().unwrap_or_default();
        assert_eq!(last, join("cuts", "final.mp4"));
        let c0 = cmds.first().cloned().unwrap_or_default();
        assert!(c0.windows(2).any(|w| w == ["-t", "4.000"]));
    }

    #[test]
    fn a_final_name_with_a_folder_goes_exactly_there() {
        assert_eq!(final_path("cuts", "f.mp4"), join("cuts", "f.mp4"));
        for own in ["./f.mp4", "out/f.mp4", "../f.mp4", "/srv/f.mp4"] {
            assert_eq!(final_path("cuts", own), own);
            for n in [1, 2] {
                let cuts: Vec<Cut> = (0..n).map(|_| cut("a.mp4", 0.0, 4.0)).collect();
                let (cmds, _) = build(&cuts, "base", "cuts", own, &Mode::Encode, "ffmpeg");
                assert_eq!(cmds.last().and_then(|c| c.last()).map(String::as_str), Some(own));
            }
        }
    }

    #[test]
    fn several_cuts_get_a_concat_command() {
        let (cmds, concat) =
            build(&[cut("a.mp4", 0.0, 4.0), cut("b.mp4", 1.0, 2.5)], "base", "cuts", "f.mp4", &Mode::Encode, "ffmpeg");
        assert_eq!(cmds.len(), 3);
        assert_eq!(concat, vec!["file 'cut_001.mp4'".to_owned(), "file 'cut_002.mp4'".to_owned()]);
        assert!(cmds.last().is_some_and(|c| c.windows(2).any(|w| w == ["-movflags", "+faststart"])));
        assert!(cmds.first().is_some_and(|c| c.windows(2).any(|w| w == ["-pix_fmt", "yuv420p"])));
    }

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn faststart_only_where_the_container_knows_it() {
        let (cmds, _) = build(&[cut("a.mp4", 0.0, 4.0)], "base", "cuts", "final.mkv", &Mode::Encode, "ffmpeg");
        assert!(!cmds.concat().iter().any(|a| a == "-movflags"));
    }

    #[test]
    fn equal_parts_share_size_rate_and_sound() {
        let mode = read_mode(false, Some("1280x720"), Some("30000/1001")).unwrap().unwrap();
        let (cmds, _) = build(&[cut("a.mp4", 0.0, 4.0)], "base", "cuts", "f.mp4", &mode, "ffmpeg");
        assert_eq!(cmds.len(), 2, "one cut is joined too: the join drops the spare silent track");
        let part = cmds.first().cloned().unwrap_or_default();
        assert!(part.iter().any(|a| a.starts_with("scale=1280:720:") && a.contains("fps=30000/1001,format=yuv420p")));
        assert!(part.iter().any(|a| a == "0:a:0?"));
        assert!(cmds.last().is_some_and(|c| c.windows(2).any(|w| w == ["-map", "0:a:0"])));
    }

    #[test]
    fn size_and_fps_are_checked() {
        let bad = |c, s, f| read_mode(c, s, f).unwrap().is_err();
        assert!(bad(false, Some("1280x720"), None));
        assert!(bad(false, None, Some("30")));
        assert!(bad(true, Some("1280x720"), Some("30")));
        for (s, f) in [
            ("1281x720", "30"),
            ("1280", "30"),
            ("8x8", "30"),
            ("1280x720", "0"),
            ("1280x720", "30/0"),
            ("1280x720", "x"),
        ] {
            assert!(bad(false, Some(s), Some(f)), "{s} {f}");
        }
        assert!(!bad(false, Some("1080X1920"), Some("29.97")));
    }

    #[test]
    fn probe_reads_streams_and_ignores_bit_rates() {
        let log = |kb: &str, id: &str| {
            format!(
                "Input #0, mov,mp4, from 'b.mp4':\n  Duration: 00:01:04.50, start: 0.000000, bitrate: 134 kb/s\n  Stream #0:0{id}(und): Video: h264 (High) (avc1 / 0x31637661), yuv420p(tv, bt709), 1280x720 [SAR 1:1 DAR 16:9], {kb} kb/s, 25 fps, 25 tbr, 12800 tbn (default)\n  Stream #0:1(und): Audio: aac (LC) (mp4a / 0x6134706D), 44100 Hz, mono, fltp, 69 kb/s (default)\n  Stream #0:2: Video: mjpeg, yuvj420p, 300x300, 90k tbr (attached pic)\n"
            )
        };
        let p = parse_probe(&log("106", "[0x1]")).unwrap();
        assert_eq!(p.video.as_deref(), Some("h264, yuv420p, 1280x720 [SAR 1:1 DAR 16:9], 25 fps"));
        assert_eq!(p.audio.as_deref(), Some("aac, 44100 Hz, mono, fltp"));
        assert_eq!(p.seconds, Some(64.5));
        assert_eq!(p, parse_probe(&log("2200", "")).unwrap());
        assert_eq!(parse_probe("a.mp4: Invalid data found\n").unwrap(), Probe::default());
    }
}
