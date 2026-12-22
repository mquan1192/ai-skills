//! Port of plugins/q-video/skills/render/scripts/render_plan.py @a75a22bf85ff.
//!
//! Plan, and with `--run` perform, "HTML scenes -> PNG frames -> MP4" with an installed Edge / Chrome (headless)
//! and ffmpeg. Without `--run` it checks the scenes and prints the commands; it starts nothing.
//! Exit 0 = planned / done, 1 = a scene FAIL or a command failed, 2 = bad arguments or ffmpeg missing with
//! `--run`, 3 = no Edge or Chrome found.

use super::{is_mp4, join, quote, read_utf8_sig};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::proc;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::flags::I;
use qlib::re::{Re, StaticRe};
use qlib::{fs, num, obj, out, re_static, text};
use std::path::Path;
use std::time::Duration;

const BROWSER_NAMES: &[&str] = &["msedge", "microsoft-edge", "google-chrome", "chrome", "chromium", "chromium-browser"];
const STANDARD_PATHS: &[&str] = &[
    r"%PROGRAMFILES(X86)%\Microsoft\Edge\Application\msedge.exe",
    r"%PROGRAMFILES%\Microsoft\Edge\Application\msedge.exe",
    r"%PROGRAMFILES%\Google\Chrome\Application\chrome.exe",
    r"%PROGRAMFILES(X86)%\Google\Chrome\Application\chrome.exe",
    r"%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/usr/bin/microsoft-edge",
    "/usr/bin/google-chrome",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
];
const NO_BROWSER_HELP: &str = "no Edge or Chrome found; install Microsoft Edge or Google Chrome, or pass --browser <path of msedge.exe / chrome> (checked: --browser, the standard install folders, PATH)";
/// The punctuation `quote` leaves bare on POSIX.
const SAFE: &str = "-_./:=+,@%*~&?";

re_static!(
    EXTERNAL_RX,
    r#"(?:\b(?:src|href|poster|action)\s*=\s*["']?\s*(?:https?:)?//|url\(\s*["']?\s*(?:https?:)?//|@import\s+(?:url\()?\s*["']?\s*(?:https?:)?//|\bsrcset\s*=\s*(?:"(?:[^"]*[\s,])?|'(?:[^']*[\s,])?)(?:https?:)?//|\b(?:fetch|import)\s*[(]\s*["'`]\s*(?:https?:)?//|\b(?:from|import)\s*["']\s*(?:https?:)?//)"#,
    I
);
// the target of a link is not loaded
re_static!(LINK_TAG, r"<a\b[^>]*>", I);
re_static!(TIME_RX, r"URLSearchParams|location\.(?:search|hash|href)", I);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&EXTERNAL_RX, &LINK_TAG, &TIME_RX]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

/// The scene asks the network for something when it is opened.
fn loads_from_network(src: &str) -> Result<bool, QErr> {
    let without_links = re(&LINK_TAG)?.sub("<a>", src, 0)?;
    Ok(re(&EXTERNAL_RX)?.is_match(&without_links))
}

const SPEC: Spec = Spec::new(
    "q video render-plan",
    &[
        Opt::value("duration"),
        Opt::value("durations"),
        Opt::value("fps").int(),
        Opt::value("width").int(),
        Opt::value("height").int(),
        Opt::value("work"),
        Opt::value("out"),
        Opt::value("audio"),
        Opt::value("browser"),
        Opt::value("chrome"),
        Opt::value("ffmpeg"),
        Opt::flag("no-sandbox"),
        Opt::flag("run"),
        Opt::flag("json"),
    ],
    &[Pos::one_or_more("scenes")],
);

/// `(level, code, message)` for one scene file.
fn check_scene(path: &str) -> Result<Vec<(&'static str, &'static str, String)>, QErr> {
    let src = match read_utf8_sig(path) {
        Ok(s) => s,
        Err(name) => {
            return Ok(vec![("FAIL", "R01", format!("cannot read the scene ({name}); give an existing UTF-8 HTML file"))]);
        }
    };
    let mut out = Vec::new();
    let time = re(&TIME_RX)?;
    if loads_from_network(&src)? {
        out.push((
            "FAIL",
            "R03",
            "the scene loads something from the network (http:// or https:// or //host); copy the asset next to the scene and use a relative path".to_owned(),
        ));
    }
    if time.search(&src).is_none() {
        out.push((
            "CHECK",
            "R04",
            "the scene never reads ?t= from the URL; every frame will look the same unless the scene is static".to_owned(),
        ));
    }
    Ok(out)
}

/// `(scene index, frame number from 1, local time in seconds)`.
fn frame_plan(durations: &[f64], fps: i64) -> Result<Vec<(usize, i64, f64)>, QErr> {
    let mut frames = Vec::new();
    let mut n = 0i64;
    for (i, dur) in durations.iter().enumerate() {
        let count = num::round_int(dur * fps as f64)
            .ok_or_else(|| QErr::failed("OverflowError: cannot convert float infinity to integer"))?;
        for k in 0..count.max(0) {
            n += 1;
            frames.push((i, n, k as f64 / fps as f64));
        }
    }
    Ok(frames)
}

/// `Path.as_uri()` of an absolute path.
fn as_uri(abs: &str) -> String {
    let (prefix, path) = if cfg!(windows) {
        let b = abs.as_bytes();
        if b.get(1) == Some(&b':') {
            (format!("file:///{}", abs.get(..2).unwrap_or("")), abs.get(2..).unwrap_or("").replace('\\', "/"))
        } else {
            ("file:".to_owned(), abs.replace('\\', "/"))
        }
    } else {
        ("file://".to_owned(), abs.to_owned())
    };
    let mut enc = String::new();
    for b in path.bytes() {
        if b.is_ascii_alphanumeric() || b"_.-~/".contains(&b) {
            enc.push(char::from(b));
        } else {
            enc.push_str(&format!("%{b:02X}"));
        }
    }
    prefix + &enc
}

struct Shot<'a> {
    chrome: &'a str,
    fps: i64,
    width: i64,
    height: i64,
    no_sandbox: bool,
    profile: &'a str,
}

fn chrome_argv(s: &Shot<'_>, scene: &str, t: f64, n: i64, png: &str) -> Vec<String> {
    let url = format!("{}?t={t:.4}&frame={n}&fps={}", as_uri(&fs::abspath(Path::new(scene)).to_string_lossy()), s.fps);
    let mut argv: Vec<String> = vec![
        s.chrome.to_owned(),
        "--headless".to_owned(),
        "--disable-gpu".to_owned(),
        "--no-first-run".to_owned(),
        format!("--user-data-dir={}", s.profile),
        "--hide-scrollbars".to_owned(),
        "--force-device-scale-factor=1".to_owned(),
        format!("--window-size={},{}", s.width, s.height),
        "--virtual-time-budget=600".to_owned(),
        "--host-resolver-rules=MAP * ~NOTFOUND".to_owned(),
        format!("--screenshot={png}"),
    ];
    if s.no_sandbox {
        argv.insert(2, "--no-sandbox".to_owned());
    }
    argv.push(url);
    argv
}

fn ffmpeg_argv(ffmpeg: &str, work: &str, fps: i64, audio: Option<&str>, out_file: &str) -> Vec<String> {
    let mut argv: Vec<String> = ["-hide_banner", "-loglevel", "error", "-n", "-framerate"].map(str::to_owned).to_vec();
    argv.insert(0, ffmpeg.to_owned());
    argv.push(fps.to_string());
    argv.push("-i".to_owned());
    argv.push(join(work, "f_%06d.png"));
    if let Some(a) = audio {
        argv.push("-i".to_owned());
        argv.push(a.to_owned());
    }
    // PNG is RGB: choose BT.709 for the conversion and say so in the file, or players guess and shift the colours
    argv.extend(
        ["-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p", "-c:v", "libx264", "-crf", "18"]
            .map(str::to_owned),
    );
    argv.extend(["-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-r"].map(str::to_owned));
    argv.push(fps.to_string());
    if audio.is_some() {
        // silence after a short sound file, so `-shortest` ends at the last picture
        argv.extend(["-c:a", "aac", "-af", "apad", "-shortest"].map(str::to_owned));
    }
    if is_mp4(out_file) {
        argv.extend(["-movflags", "+faststart"].map(str::to_owned));
    }
    argv.push(out_file.to_owned());
    argv
}

/// `(width, height)` of a PNG, `None` when the file is not one.
fn png_size(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    let mut f = std::fs::File::open(path).ok()?;
    let mut got = 0;
    while got < head.len() {
        let n = f.read(head.get_mut(got..)?).ok()?;
        if n == 0 {
            break;
        }
        got += n;
    }
    let head = head.get(..got)?;
    if head.get(..8)? != b"\x89PNG\r\n\x1a\n" {
        return None;
    }
    let w = u32::from_be_bytes(head.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(head.get(20..24)?.try_into().ok()?);
    Some((w, h))
}

fn find_program(given: Option<&str>, names: &[&str]) -> Option<String> {
    if let Some(g) = given {
        return if Path::new(g).is_file() { Some(g.to_owned()) } else { proc::which(g).map(|p| p.to_string_lossy().into_owned()) };
    }
    names.iter().find_map(|n| proc::which(n)).map(|p| p.to_string_lossy().into_owned())
}

/// `os.path.expandvars` for `%NAME%` (Windows); a name that is not set stays as it is.
fn expand_vars(raw: &str) -> String {
    if !cfg!(windows) {
        return raw.to_owned();
    }
    let mut out = String::new();
    let mut rest = raw;
    while let Some(i) = rest.find('%') {
        out.push_str(rest.get(..i).unwrap_or(""));
        let tail = rest.get(i + 1..).unwrap_or("");
        match tail.find('%') {
            Some(j) => {
                let name = tail.get(..j).unwrap_or("");
                match std::env::var(name) {
                    Ok(v) if !name.is_empty() => out.push_str(&v),
                    _ => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = tail.get(j + 1..).unwrap_or("");
            }
            None => {
                out.push('%');
                rest = tail;
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Path of an installed Edge / Chrome: `--browser` first, then the standard install paths, then PATH.
fn find_browser(given: Option<&str>) -> Option<String> {
    if given.is_some() {
        return find_program(given, &[]);
    }
    for raw in STANDARD_PATHS {
        let path = expand_vars(raw);
        if !path.contains('%') && Path::new(&path).is_file() {
            return Some(path);
        }
    }
    find_program(None, BROWSER_NAMES)
}

fn json_list(c: &[String]) -> Value {
    Value::Array(c.iter().map(|s| Value::from(s.as_str())).collect())
}

fn float_arg(v: &str, name: &str) -> Result<f64, QErr> {
    text::py_float(v).ok_or_else(|| QErr::usage(format!("q video render-plan: argument --{name}: invalid float value: '{v}'")))
}

/// `q video render-plan …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let scenes: Vec<String> = a.pos_all("scenes").to_vec();
    let duration = match a.value("duration") {
        Some(v) => float_arg(v, "duration")?,
        None => 3.0,
    };
    let fps = a.int("fps").unwrap_or(30);
    let width = a.int("width").unwrap_or(1280);
    let height = a.int("height").unwrap_or(720);
    let work_arg = a.value("work").unwrap_or("render-frames");
    let out_file = a.value("out").unwrap_or("video.mp4");
    let audio = a.value("audio").filter(|s| !s.is_empty());
    let browser_arg = a.value("browser").or_else(|| a.value("chrome")).filter(|s| !s.is_empty());
    let no_sandbox = a.flag("no-sandbox");
    let run = a.flag("run");
    let mut problems: Vec<String> = Vec::new();
    if !(1..=120).contains(&fps) {
        problems.push("--fps must be between 1 and 120".to_owned());
    }
    if width < 16 || height < 16 || width % 2 != 0 || height % 2 != 0 {
        problems.push("--width and --height must be even numbers of at least 16 (H.264 yuv420p needs even sizes)".to_owned());
    }
    let mut durations = vec![duration; scenes.len()];
    if let Some(list) = a.value("durations").filter(|s| !s.is_empty()) {
        let parsed: Option<Vec<f64>> = list.split(',').map(text::py_float).collect();
        match parsed {
            Some(v) => durations = v,
            None => problems.push("--durations must be numbers separated by commas, for example 3,2.5".to_owned()),
        }
        if durations.len() != scenes.len() {
            problems.push(format!(
                "--durations has {} value(s) for {} scene(s); give one per scene",
                durations.len(),
                scenes.len()
            ));
        }
    }
    if durations.iter().any(|d| *d <= 0.0) {
        problems.push("every duration must be more than 0 seconds".to_owned());
    }
    if !problems.is_empty() {
        out::line(&format!("render_plan: bad arguments: {}", problems.join("; ")));
        return Ok(2);
    }
    let mut findings: Vec<(&'static str, &'static str, String, String)> = Vec::new();
    for scene in &scenes {
        for (level, code, msg) in check_scene(scene)? {
            findings.push((level, code, scene.clone(), msg));
        }
    }
    let fails = findings.iter().filter(|f| f.0 == "FAIL").count();
    let frames = frame_plan(&durations, fps)?;
    let Some(chrome) = find_browser(browser_arg) else {
        out::line(&format!("render_plan: {NO_BROWSER_HELP}"));
        return Ok(3);
    };
    let profile = join(&std::env::temp_dir().to_string_lossy(), "q-video-profile-NEW");
    let ffmpeg = find_program(a.value("ffmpeg").filter(|s| !s.is_empty()), &["ffmpeg"]);
    let total: f64 = durations.iter().fold(0.0, |a, b| a + b);
    let verdict = if fails > 0 {
        "FAIL"
    } else if run {
        "RUN"
    } else {
        "PLAN, nothing runs without --run"
    };
    let head = format!(
        "render_plan: {verdict} ({} scene(s), {} frame(s), {total:.1} s at {fps} fps, {width}x{height}; {fails} FAIL, {} CHECK)",
        scenes.len(),
        frames.len(),
        findings.len() - fails
    );
    let work = fs::abspath(Path::new(work_arg)).to_string_lossy().into_owned();
    let pngs: Vec<String> = frames.iter().map(|(_, n, _)| join(&work, &format!("f_{n:06}.png"))).collect();
    let shot = Shot { chrome: &chrome, fps, width, height, no_sandbox, profile: &profile };
    let commands: Vec<Vec<String>> = frames
        .iter()
        .zip(&pngs)
        .filter_map(|((i, n, t), png)| scenes.get(*i).map(|sc| chrome_argv(&shot, sc, *t, *n, png)))
        .collect();
    let final_cmd = ffmpeg_argv(ffmpeg.as_deref().unwrap_or("<ffmpeg>"), &work, fps, audio, out_file);
    if a.flag("json") {
        let list: Vec<Value> = findings
            .iter()
            .map(|(l, c, s, m)| obj! {"level" => *l, "code" => *c, "scene" => s.as_str(), "message" => m.as_str()})
            .collect();
        let v = obj! {
            "result" => if fails > 0 { "FAIL" } else if run { "RUN" } else { "PLAN" },
            "frames" => frames.len(),
            "findings" => Value::Array(list),
            "chrome" => chrome.as_str(),
            "ffmpeg" => ffmpeg.as_deref().map_or(Value::Null, Value::from),
            "first_chrome_command" => commands.first().map_or(Value::Null, |c| json_list(c)),
            "ffmpeg_command" => json_list(&final_cmd)
        };
        out::line(&pyjson::dumps(&v, Opts::utf8()));
    } else {
        out::line(&head);
        for (level, code, scene, msg) in findings.iter().take(20) {
            out::line(&format!("{level} {code} {scene}: {msg}"));
        }
        if let Some(first) = commands.first() {
            out::line(&quote(first, SAFE));
            if commands.len() > 1 {
                out::line(&format!("# ... {} more Chromium commands, same form; ?t= and the PNG name change", commands.len() - 1));
            }
        }
        out::line(&quote(&final_cmd, SAFE));
        if ffmpeg.is_none() {
            out::line("CHECK R05 ffmpeg not found; pass --ffmpeg <path> or put it on PATH (never downloaded by this script)");
        }
        if let Some(sound) = audio {
            out::line(&format!(
                "sound: {sound}; the video is {:.2} s long, a shorter sound ends in silence, a longer one is cut there",
                frames.len() as f64 / fps as f64
            ));
        }
    }
    if fails > 0 {
        return Ok(1);
    }
    if !run {
        return Ok(0);
    }
    if ffmpeg.is_none() {
        out::line("render_plan: --run needs ffmpeg; see CHECK R05 above");
        return Ok(2);
    }
    if let Some(sound) = audio.filter(|s| !Path::new(s).is_file()) {
        out::line(&format!("render_plan: --audio {sound} not found; nothing was rendered"));
        return Ok(2);
    }
    if Path::new(out_file).exists() {
        out::line(&format!("render_plan: {out_file} already exists; choose another --out (ffmpeg never overwrites)"));
        return Ok(1);
    }
    std::fs::create_dir_all(work_arg)?;
    let profile_dir = fs::temp_dir("q-video-profile-")?;
    let profile_dir_s = profile_dir.to_string_lossy().into_owned();
    let r = run_all(&frames, &commands, &pngs, &final_cmd, (width, height), work_arg, out_file, (&profile, &profile_dir_s), LIMITS);
    let _ = std::fs::remove_dir_all(&profile_dir);
    r
}

/// How long the browser may take for the first frame and for each later one. The first start reads the whole program
/// from the disk: 10 to 27 s measured on the Linux machines of GitHub, more than 60 s next to a large build; the
/// starts after it took less than 1 s.
const LIMITS: (Duration, Duration) = (Duration::from_secs(180), Duration::from_secs(60));

#[allow(clippy::too_many_arguments)]
fn run_all(
    frames: &[(usize, i64, f64)],
    commands: &[Vec<String>],
    pngs: &[String],
    final_cmd: &[String],
    size: (i64, i64),
    work: &str,
    out_file: &str,
    (profile, profile_dir): (&str, &str),
    (first_limit, limit): (Duration, Duration),
) -> Result<i32, QErr> {
    let (width, height) = size;
    let old = format!("--user-data-dir={profile}");
    let mut wait = first_limit;
    for (((_, n, _), cmd), png) in frames.iter().zip(commands).zip(pngs) {
        let swapped: Vec<String> =
            cmd.iter().map(|a| if *a == old { format!("--user-data-dir={profile_dir}") } else { a.clone() }).collect();
        let Some((prog, rest)) = swapped.split_first() else { continue };
        let opts = proc::Opts { timeout: Some(wait), ..proc::Opts::default() };
        let res = proc::run(Path::new(prog), rest, &opts)?;
        if res.timed_out {
            let secs = wait.as_secs();
            out::line(&format!("render_plan: the browser did not finish frame {n} in {secs} s; try another --browser or --no-sandbox"));
            return Ok(1);
        }
        wait = limit;
        let code = res.code.unwrap_or(-1);
        if code != 0 || !Path::new(png).is_file() {
            out::line(&format!(
                "render_plan: Chromium failed on frame {n} (exit {code}); try --no-sandbox if it runs as root or in a container"
            ));
            return Ok(1);
        }
        let size = png_size(Path::new(png));
        if size.map(|(w, h)| (i64::from(w), i64::from(h))) != Some((width, height)) {
            let got = size.map_or_else(|| "not a PNG".to_owned(), |(w, h)| format!("{w}x{h}"));
            out::line(&format!("render_plan: frame {n} is {got}, expected {width}x{height}; the window size was not honoured"));
            return Ok(1);
        }
    }
    out::flush(); // ffmpeg writes to the same terminal
    let code = match final_cmd.split_first() {
        Some((prog, rest)) => std::process::Command::new(prog).args(rest).status()?.code().unwrap_or(-1),
        None => 0,
    };
    if code != 0 {
        out::line(&format!("render_plan: ffmpeg exited with {code}"));
        return Ok(1);
    }
    out::line(&format!("render_plan: done; {out_file} (frames kept in {work}; delete the folder when you no longer need it)"));
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn frames_and_uri() {
        let f = frame_plan(&[1.0, 0.5], 4).unwrap_or_default();
        assert_eq!(f.len(), 6);
        assert_eq!(f.get(5), Some(&(1, 6, 0.25)));
        if cfg!(windows) {
            assert_eq!(as_uri(&"C:/a b/é.html".replace('/', "\\")), "file:///C:/a%20b/%C3%A9.html");
        } else {
            assert_eq!(as_uri("/a b/é.html"), "file:///a%20b/%C3%A9.html");
        }
    }

    #[test]
    fn colours_are_tagged_and_short_sound_is_padded() {
        let cmd = ffmpeg_argv("ffmpeg", "w", 30, Some("a.wav"), "v.mp4").join(" ");
        assert!(cmd.contains("scale=out_color_matrix=bt709:out_range=tv,format=yuv420p"));
        assert!(cmd.contains("-colorspace bt709 -color_primaries bt709 -color_trc bt709"));
        assert!(cmd.contains("-af apad -shortest"));
        assert!(cmd.ends_with("-movflags +faststart v.mp4"));
        let silent = ffmpeg_argv("ffmpeg", "w", 30, None, "v.mkv").join(" ");
        assert!(!silent.contains("apad") && !silent.contains("-movflags"));
    }

    /// A browser that is slow only at its first start is waited for; the shorter limit holds for the next frames.
    #[cfg(unix)]
    #[test]
    fn the_first_frame_may_take_longer() -> Result<(), QErr> {
        let dir = fs::temp_dir("q-video-test-")?;
        let at = |name: &str| dir.join(name).to_string_lossy().into_owned();
        // 24 bytes are enough for the size check: signature, IHDR, 16 x 16
        let png = r"\211PNG\r\n\032\n\000\000\000\rIHDR\000\000\000\020\000\000\000\020";
        std::fs::write(at("slow.sh"), format!("sleep 1; printf '{png}' >\"$1\"\n"))?;
        std::fs::write(at("stuck.sh"), "exec sleep 20\n")?;
        let pngs = vec![at("1.png"), at("2.png")];
        let commands = vec![
            vec!["/bin/sh".to_owned(), at("slow.sh"), at("1.png")],
            vec!["/bin/sh".to_owned(), at("stuck.sh"), at("2.png")],
        ];
        let limits = (Duration::from_secs(60), Duration::from_millis(100));
        let frames = [(0, 1, 0.0), (0, 2, 0.5)];
        let code = run_all(&frames, &commands, &pngs, &[], (16, 16), "w", "v.mp4", ("a", "b"), limits)?;
        assert_eq!((code, Path::new(&at("1.png")).is_file(), Path::new(&at("2.png")).exists()), (1, true, false));
        std::fs::remove_dir_all(&dir)?;
        Ok(())
    }

    #[test]
    fn external_and_time_checks() {
        let loads = [
            "<img src=\"https://x/y.png\">",
            "<link rel=stylesheet href=//x/y.css>",
            "<img srcset=\"a.png 1x, https://x/b.png 2x\">",
            "<img srcset='https://x/b.png 2x'>",
            "fetch('https://x/d.json')",
            "fetch(`https://x/d.json`)",
            "const m = await import(\"https://x/m.js\")",
            "import gsap from \"https://x/gsap.js\"",
            "import \"https://x/gsap.js\"",
            "<a href=\"https://x/\"><img src=\"https://x/y.png\"></a>",
        ];
        for s in loads {
            assert!(loads_from_network(s).unwrap(), "{s}");
        }
        let local = [
            "<img src=\"a.png\">",
            "<a href=\"https://x/docs\">docs</a>",
            "<A class=b\n href='https://x/docs'>docs</A>",
            "<img srcset=\"a.png 1x, img//b.png 2x\">",
            "fetch('data.json')",
            "<p>from https://x/ with love</p>",
        ];
        for s in local {
            assert!(!loads_from_network(s).unwrap(), "{s}");
        }
        assert_eq!(TIME_RX.get().map(|r| r.is_match("new URLSearchParams(location.search)")), Some(true));
    }
}
