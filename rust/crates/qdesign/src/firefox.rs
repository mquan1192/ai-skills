//! Firefox for `q design render-check --full`: the engine that differs most from Chrome and Edge. It has no switch that
//! prints the DOM, only one that takes a picture, so the probe paints its answer as black and white cells (`dots` in
//! `data/page-look.js`) and this file reads them back. The picture is taken right after the load event: what a page builds
//! later is not seen. The profile is thrown away and sends every request to a proxy that does not exist.

use crate::html_to_pdf::{TempDir, as_uri, seconds};
use crate::png;
use qlib::err::QErr;
use qlib::pyjson::{self, Value};
use qlib::{fs, proc};
use std::path::Path;

const INSTALLED: &[(&str, &str)] = if cfg!(windows) {
    &[("ProgramFiles", r"\Mozilla Firefox\firefox.exe"), ("ProgramFiles(x86)", r"\Mozilla Firefox\firefox.exe")]
} else if cfg!(target_os = "macos") {
    &[("", "/Applications/Firefox.app/Contents/MacOS/firefox")]
} else {
    &[]
};
const PREFS: &str = concat!(
    "user_pref(\"network.proxy.type\", 1);\nuser_pref(\"network.proxy.http\", \"0.0.0.0\");\n",
    "user_pref(\"network.proxy.http_port\", 9);\nuser_pref(\"network.proxy.ssl\", \"0.0.0.0\");\n",
    "user_pref(\"network.proxy.ssl_port\", 9);\nuser_pref(\"network.proxy.socks\", \"0.0.0.0\");\n",
    "user_pref(\"network.proxy.socks_port\", 9);\nuser_pref(\"network.proxy.no_proxies_on\", \"\");\n",
    "user_pref(\"network.dns.disablePrefetch\", true);\nuser_pref(\"network.captive-portal-service.enabled\", false);\n",
    "user_pref(\"network.connectivity-service.enabled\", false);\nuser_pref(\"services.settings.server\", \"data:,\");\n",
    "user_pref(\"app.normandy.enabled\", false);\nuser_pref(\"app.update.auto\", false);\n",
    "user_pref(\"datareporting.policy.dataSubmissionEnabled\", false);\nuser_pref(\"browser.region.update.enabled\", false);\n",
    "user_pref(\"browser.shell.checkDefaultBrowser\", false);\nuser_pref(\"layout.css.devPixelsPerPx\", \"1.0\");\n",
);

/// `--firefox`, the usual install paths, then PATH. `Err` = the path that was given names no file.
pub(crate) fn find(explicit: Option<&str>) -> Result<Option<String>, String> {
    if let Some(given) = explicit.filter(|g| !g.is_empty()) {
        return if Path::new(given).is_file() { Ok(Some(given.to_owned())) } else { Err(format!("--firefox names no file: {given}")) };
    }
    let installed = INSTALLED.iter().find_map(|(var, rest)| {
        let base = if var.is_empty() { String::new() } else { std::env::var(var).ok()? };
        Some(format!("{base}{rest}")).filter(|p| Path::new(p).is_file())
    });
    Ok(installed.or_else(|| proc::which("firefox").map(|p| p.to_string_lossy().into_owned())))
}

/// The bytes that `dots` painted: a `Q`, their number in three bytes, then the text.
fn read_cells(img: &png::Image) -> Option<String> {
    let cells = img.rows.iter().skip(1).step_by(2).flat_map(|row| row.iter().take(img.width / 2 * 2).skip(1).step_by(2));
    let mut bits = cells.map(|[r, _, _]| u8::from(*r > 127));
    let mut byte = || (0..8).try_fold(0_u8, |b, _| Some(b << 1 | bits.next()?));
    let head = [byte()?, byte()?, byte()?, byte()?];
    let [b'Q', a, b, c] = head else { return None };
    let len = u32::from_be_bytes([0, a, b, c]);
    let text: Option<Vec<u8>> = (0..len).map(|_| byte()).collect();
    String::from_utf8(text?).ok()
}

/// The probe result of `page` (probes already in it) at `size`; `None` when Firefox gave no picture, or one without it.
pub(crate) fn render(browser: &str, page: &str, (width, height): (i64, i64), timeout: i64) -> Result<Option<Value>, QErr> {
    let (work, profile) = (TempDir::new("q-render-")?, TempDir::new("q-render-profile-")?);
    let (file, shot) = (work.file("page.html"), work.file("page.png"));
    fs::write_text_native(&file, page)?;
    fs::write_text_lf(&profile.file("user.js"), PREFS)?;
    let cmd: Vec<String> = vec![
        "--headless".into(),
        "--no-remote".into(),
        "--profile".into(),
        profile.file("").to_string_lossy().into_owned(),
        format!("--window-size={width},{height}"),
        "--screenshot".into(),
        shot.to_string_lossy().into_owned(),
        as_uri(&file),
    ];
    let _ = proc::run(Path::new(browser), &cmd, &proc::Opts { timeout: seconds(timeout), ..Default::default() });
    let img = std::fs::read(&shot).ok().and_then(|b| png::read(&b).ok());
    Ok(img.and_then(|i| read_cells(&i)).and_then(|t| pyjson::loads(&t).ok()).filter(Value::is_object))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells_are_read_back() {
        // as `dots` paints: cells of 2 px, 30 to a line in a picture that is one pixel wider
        let text = "{\"iw\": 61, \"t\": \"một\"}";
        let mut bytes = vec![b'Q', 0, 0, u8::try_from(text.len()).unwrap_or(0)];
        bytes.extend(text.bytes());
        let bits: Vec<bool> = bytes.iter().flat_map(|b| (0..8).map(move |k| b >> (7 - k) & 1 == 1)).collect();
        let mut img = png::Image { width: 61, rows: Vec::new() };
        for line in bits.chunks(30) {
            let mut row: Vec<png::Rgb> = line.iter().flat_map(|on| [[if *on { 255 } else { 0 }; 3]; 2]).collect();
            row.resize(61, [0; 3]);
            img.rows.extend([row.clone(), row]);
        }
        assert_eq!(read_cells(&img).as_deref(), Some(text));
        img.rows.truncate(4);
        assert_eq!(read_cells(&img), None);
        assert_eq!(read_cells(&png::Image { width: 4, rows: vec![vec![[255; 3]; 4]; 4] }), None);
    }

    #[test]
    fn a_wrong_path_is_said() {
        assert_eq!(find(Some("/no/such/firefox")), Err("--firefox names no file: /no/such/firefox".to_owned()));
    }
}
