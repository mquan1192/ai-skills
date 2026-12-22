//! `q setup fetch [--target windows-x64|linux-x64|all] [--from <URL|folder>]`: get the binaries that the `bin/` of
//! the running `q` lacks.
//!
//! The only code of this crate that uses the network, and only when the user types the command. The checksum comes
//! from `bin/SHA256SUMS`, never from the place the file comes from.

use crate::core::plug;
use crate::core::{InstallError, Res, safe_join, sha256_file};
use crate::env::{self, Machine, SUMS, Target};
use qlib::args::{Opt, Spec};
use qlib::err::QErr;
use qlib::i18n::Strings;
use qlib::{fs as qfs, out, proc};
use std::path::{Path, PathBuf};
use std::time::Duration;

const SPEC: Spec = Spec::new(
    "q setup fetch",
    &[
        Opt::value("target")
            .choices(&["windows-x64", "linux-x64", "all"])
            .help("which binary (default: every one that is not there yet)"),
        Opt::value("from").help("release URL or local folder that holds q-windows-x64.exe / q-linux-x64"),
    ],
    &[],
);
/// Stops a download program that ignores its own limit (seconds).
const LIMIT: u64 = 60;
const POWERSHELL: &str = "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
     [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
     Invoke-WebRequest -UseBasicParsing -TimeoutSec 40 -Uri $env:QKIT_FETCH_URL -OutFile $env:QKIT_FETCH_TO";

enum Source {
    Url(String),
    Folder(PathBuf),
}

fn source_of(text: &str) -> Source {
    let low = text.to_ascii_lowercase();
    if low.starts_with("https://") || low.starts_with("http://") {
        Source::Url(text.trim_end_matches('/').to_owned())
    } else {
        Source::Folder(qfs::abspath(Path::new(text)))
    }
}

/// `--from`, else `QKIT_BIN_SOURCE`, else the first line of `bin/SOURCE` that is not a comment.
fn find_source(from: Option<&str>, m: &Machine, bin: &Path) -> Option<Source> {
    let line = || {
        let text = std::fs::read_to_string(bin.join("SOURCE")).ok()?;
        text.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with('#')).map(str::to_owned)
    };
    let given = from.or(m.bin_source.as_deref()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    given.or_else(line).map(|s| source_of(&s))
}

/// Why a download gave no file; the text is one line of the download program.
#[derive(Debug, PartialEq)]
enum Failure {
    /// HTTP 404 or 410: the address is wrong or the release has no such file.
    NotFound,
    /// The server answered with an error, but the program does not say which one.
    Answer(String),
    /// No answer, or one that a proxy or a network rule can give (403).
    Network(String),
}

/// What the exit of a download program means. `curl -f` ends with 22 on every HTTP error and names the status;
/// `wget -q` ends with 8 on every one and says nothing; PowerShell only has its message.
fn failure(tool: &str, r: &proc::Output) -> Failure {
    let text = String::from_utf8_lossy(&r.stderr);
    let line = text.lines().map(str::trim).find(|l| !l.is_empty());
    let shown = match (r.timed_out, line) {
        (true, _) => format!("{tool}: {LIMIT} s"),
        (_, Some(l)) => l.to_owned(),
        _ => format!("{tool}: exit {}", r.code.unwrap_or(-1)),
    };
    let gone = |before: &str| ["404", "410"].iter().any(|c| text.contains(&format!("{before}{c}")));
    match (tool, r.code) {
        _ if r.timed_out => Failure::Network(shown),
        ("curl", Some(22)) if gone("error: ") => Failure::NotFound,
        ("wget", Some(8)) => Failure::Answer(shown),
        ("powershell", _) if gone("(") || gone("success: ") => Failure::NotFound,
        _ => Failure::Network(shown),
    }
}

/// Download with a program of the machine; the first one found is used.
fn download(url: &str, to: &Path) -> Result<(), Failure> {
    let path = to.to_string_lossy().into_owned();
    let curl = ["-fsSL", "--connect-timeout", "5", "--max-time", "40", "-o", &path, url];
    let wget = ["-q", "-O", &path, url];
    let shell = ["-NoProfile", "-NonInteractive", "-Command", POWERSHELL];
    let mut tools: Vec<(&str, &[&str])> = vec![("curl", &curl), ("wget", &wget)];
    if cfg!(windows) {
        tools.push(("powershell", &shell));
    }
    let var = |k: &str, v: &str| (k.to_owned(), Some(v.to_owned()));
    let o = proc::Opts {
        timeout: Some(Duration::from_secs(LIMIT)),
        env: vec![var("QKIT_FETCH_URL", url), var("QKIT_FETCH_TO", &path)],
        ..proc::Opts::default()
    };
    for (name, args) in tools {
        let Some(r) = proc::which(name).and_then(|p| proc::run(&p, args, &o).ok()) else { continue };
        if r.code == Some(0) && to.is_file() {
            return Ok(());
        }
        return Err(failure(name, &r));
    }
    Err(Failure::Network("curl, wget: not found".to_owned()))
}

#[cfg(unix)]
fn run_bit(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
}

#[cfg(not(unix))]
fn run_bit(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

/// Bring the file of `t` to `dest`: a temporary file in the same folder, the checksum, then a rename. What was there
/// stays on every error.
fn bring(t: Target, from: &Source, want: &str, dest: &Path, cloud: bool) -> Res<()> {
    let written = |e: std::io::Error| {
        InstallError::new("setup.fetch_write", &[("path", t.file()), ("error", &e.to_string())])
    };
    let Some(folder) = dest.parent() else { return Err(InstallError::raw(t.file())) };
    let had_folder = folder.is_dir();
    std::fs::create_dir_all(folder).map_err(written)?;
    let tmp = folder.join(format!(".q-fetch-{}.tmp", qlib::rand::token_hex(8)?));
    let get = || -> Res<()> {
        match from {
            Source::Url(base) => {
                let url = format!("{base}/{}", t.asset());
                let network = if cloud { "setup.fetch_net_cloud" } else { "setup.fetch_net_local" };
                download(&url, &tmp).map_err(|e| match e {
                    Failure::NotFound => InstallError::new("setup.fetch_not_found", &[("url", &url)]),
                    Failure::Answer(e) => InstallError::new("setup.fetch_answer", &[("url", &url), ("error", &e)]),
                    Failure::Network(e) => InstallError::new(network, &[("url", &url), ("error", &e)]),
                })?;
            }
            Source::Folder(dir) => {
                let file = dir.join(t.asset());
                if !file.is_file() {
                    return Err(InstallError::new("setup.fetch_no_file", &[("path", &file.to_string_lossy())]));
                }
                std::fs::copy(&file, &tmp).map_err(written)?;
            }
        }
        if !sha256_file(&tmp)?.eq_ignore_ascii_case(want) {
            return Err(InstallError::new("setup.fetch_mismatch", &[("asset", t.asset())]));
        }
        run_bit(&tmp).and_then(|()| std::fs::rename(&tmp, dest)).map_err(written)
    };
    let done = get();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
        if !had_folder {
            let _ = std::fs::remove_dir(folder); // refuses a folder that is not empty
        }
    }
    done
}

/// `q setup fetch …`. Exit 0 every wanted binary is there, 1 one is not, 2 bad use.
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = qlib::args::parse(&SPEC, argv)? else { return Ok(0) };
    if a.value("from").is_some_and(|f| f.trim().is_empty()) {
        return Err(QErr::usage("q setup fetch: argument --from: a URL or a folder is needed"));
    }
    let strings = plug::strings_here(Path::new("."));
    Ok(fetch(a.value("target"), a.value("from"), &strings).unwrap_or_else(|e| plug::failed(&e, &strings)))
}

fn fetch(target: Option<&str>, from: Option<&str>, strings: &Strings) -> Res<i32> {
    let say = |key: &str, fields: &[(&str, &str)]| out::line(&strings.t(key, fields));
    let m = Machine::current();
    let bin = m.root().ok_or_else(|| InstallError::new("setup.bin_missing", &[]))?.join("bin");
    let there = env::binaries(&bin);
    let ok = |t: Target| there.iter().any(|b| b.target == Some(t) && b.matches == Some(true));
    let wanted: Vec<Target> = match target {
        None => Target::ALL.into_iter().filter(|t| !ok(*t)).collect(),
        Some(name) => Target::ALL.into_iter().filter(|t| name == "all" || t.name() == name).collect(),
    };
    if wanted.is_empty() {
        say("setup.fetch_nothing", &[("path", &bin.to_string_lossy())]);
        return Ok(0);
    }
    let raw = crate::core::read_bytes(&bin.join(SUMS))?;
    let text = String::from_utf8_lossy(&raw);
    let one = |t: Target| -> Res<()> {
        if ok(t) {
            say("setup.fetch_present", &[("path", t.file())]);
            return Ok(());
        }
        let Some((want, _)) = env::sums(&text).find(|(_, n)| *n == t.file()) else {
            return Err(InstallError::new("setup.fetch_unpublished", &[("target", t.name())]));
        };
        let dest = safe_join(&bin, t.file())?;
        let source = find_source(from, &m, &bin).ok_or_else(|| InstallError::new("setup.fetch_no_source", &[]))?;
        bring(t, &source, want, &dest, m.cloud())?;
        say("setup.fetch_done", &[("path", t.file())]);
        // into a project's own bin/; from a kit, `q setup apply` writes the project's copy and says it then
        if let Some(project) = bin.ancestors().nth(3).filter(|_| bin.ends_with(env::FOLDER_BIN)) {
            let written = format!("{}/{}", env::FOLDER_BIN, t.file());
            plug::run_bit_note(project, &[written], strings).iter().for_each(|l| out::line(l));
        }
        Ok(())
    };
    let mut code = 0;
    for t in wanted {
        if let Err(e) = one(t) {
            code = plug::failed(&e, strings);
        }
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_exit_of_a_download_program_means() {
        let of = |tool: &str, code: i32, text: &str| {
            failure(tool, &proc::Output { code: Some(code), stderr: text.as_bytes().to_vec(), ..proc::Output::default() })
        };
        let curl = |status: &str| format!("curl: (22) The requested URL returned error: {status}\n");
        assert_eq!(of("curl", 22, &curl("404")), Failure::NotFound);
        assert_eq!(of("curl", 22, &curl("410")), Failure::NotFound);
        for (code, text) in [(22, curl("403")), (22, curl("503")), (6, "curl: (6) Could not resolve host: x\n".into())] {
            assert_eq!(of("curl", code, &text), Failure::Network(text.trim().into()));
        }
        assert_eq!(of("curl", 56, "curl: (56) CONNECT tunnel failed, error: 404"), {
            Failure::Network("curl: (56) CONNECT tunnel failed, error: 404".into())
        });
        assert_eq!(of("wget", 8, ""), Failure::Answer("wget: exit 8".into()));
        assert_eq!(of("wget", 4, ""), Failure::Network("wget: exit 4".into()));
        assert_eq!(of("powershell", 1, "The remote server returned an error: (404) Not Found."), Failure::NotFound);
        let core = "Response status code does not indicate success: 404 (Not Found).";
        assert_eq!(of("powershell", 1, core), Failure::NotFound);
        assert!(matches!(of("powershell", 1, "The remote name could not be resolved: 'x'"), Failure::Network(_)));
        let late = proc::Output { timed_out: true, ..proc::Output::default() };
        assert_eq!(failure("curl", &late), Failure::Network(format!("curl: {LIMIT} s")));
    }
}
