//! Port of plugins/q-lab/skills/pack/scripts/pack_plugin.py @c8af58d4bf9f.
//!
//! `build PLUGIN_DIR`: check P1–P5, then build one reproducible zip with `SHA256SUMS.txt`; `verify ZIP`: read the zip
//! only and run V1–V6. Nothing is installed, uploaded or sent.

use crate::video::{exc_name, join};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::hash::sha256_read;
use qlib::office::MAX_XML;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{Re, StaticRe};
use qlib::{fs, glob, hash, obj, out, re_static, text};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};

const FORBIDDEN: [&str; 15] = [
    ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx", "*.local.txt",
    "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini",
];
const SKIP_DIRS: [&str; 5] = [".git", "__pycache__", ".probe", "dist", "node_modules"];
const TEXT_EXT: [&str; 14] = [
    ".md", ".py", ".json", ".txt", ".yml", ".yaml", ".sh", ".ps1", ".cmd", ".bat", ".js", ".ts", ".html", ".toml",
];

re_static!(NAME_RX, r"^[a-z0-9]+(-[a-z0-9]+)*$", qlib::re::flags::PY_DOLLAR); // T-2
re_static!(SEMVER, r"^\d+\.\d+\.\d+([-+][\w.]+)?$", qlib::re::flags::PY_DOLLAR); // T-2
re_static!(SECRET_KEY, r"-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----");
re_static!(SECRET_AKIA, concat!(edge!(), r"AKIA[0-9A-Z]{16}", end!()));
re_static!(SECRET_GH, concat!(edge!(), r"gh[pousr]_[A-Za-z0-9]{36,}", end!(), r"|", edge!(), r"github_pat_[A-Za-z0-9_]{20,}"));
re_static!(SECRET_SK, concat!(edge!(), r"sk-[A-Za-z0-9_-]{20,}"));
re_static!(SECRET_XOX, concat!(edge!(), r"xox[baprs]-[A-Za-z0-9-]{10,}"));

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&NAME_RX, &SEMVER, &SECRET_KEY, &SECRET_AKIA, &SECRET_GH, &SECRET_SK, &SECRET_XOX]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, QErr> {
    s.try_get().map_err(|e| QErr::failed(e.msg.clone()))
}

const SPEC_BUILD: Spec = Spec::new(
    "q lab pack-plugin build",
    &[Opt::value("out"), Opt::flag("replace"), Opt::flag("apply"), Opt::flag("json")],
    &[Pos::one("plugin")],
);
const SPEC_VERIFY: Spec = Spec::new("q lab pack-plugin verify", &[Opt::flag("json")], &[Pos::one("zip")]);

fn sha256(data: &[u8]) -> String {
    hash::sha256_hex(data)
}

/// `os.path.basename` of a name (both separators on Windows).
fn basename(p: &str) -> &str {
    let cut = if cfg!(windows) { p.rfind(['/', '\\']) } else { p.rfind('/') };
    cut.map_or(p, |i| p.get(i + 1..).unwrap_or(""))
}

fn forbidden(name: &str) -> bool {
    let low = name.to_lowercase();
    FORBIDDEN.iter().any(|pat| glob::fnmatch(&low, pat))
}

/// `str(value)` of a JSON value.
fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => pyjson::repr(other),
    }
}

/// `walk()`: `[(relative "/" path, full path)]` sorted; skips `SKIP_DIRS` and `*.pyc`; a link to a folder is listed, not entered.
fn walk(folder: &Path) -> Vec<(String, PathBuf)> {
    fn go(current: &Path, prefix: &str, out: &mut Vec<(String, PathBuf)>) {
        let Ok(rd) = std::fs::read_dir(current) else { return };
        let mut dirs = Vec::new();
        let mut files = Vec::new();
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if e.path().is_dir() {
                dirs.push(name);
            } else {
                files.push(name);
            }
        }
        dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
        dirs.sort();
        files.sort();
        let mut enter = Vec::new();
        for d in dirs {
            let full = current.join(&d);
            if fs::is_link(&full) {
                out.push((format!("{prefix}{d}"), full));
            } else {
                enter.push(d);
            }
        }
        for name in files {
            if !name.ends_with(".pyc") {
                out.push((format!("{prefix}{name}"), current.join(&name)));
            }
        }
        for d in enter {
            go(&current.join(&d), &format!("{prefix}{d}/"), out);
        }
    }
    let mut out = Vec::new();
    go(folder, "", &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// `frontmatter()`: the `key: value` lines between the two `---` lines; `None` = no frontmatter.
fn frontmatter(src: &str) -> Option<Vec<(String, String)>> {
    let rest = src.strip_prefix("---\r\n").or_else(|| src.strip_prefix("---\n"))?;
    let mut end = None;
    for (i, _) in rest.char_indices() {
        let tail = rest.get(i..).unwrap_or("");
        if tail.starts_with("\r\n---") || tail.starts_with("\n---") {
            end = Some(i);
            break;
        }
    }
    let body = rest.get(..end?)?;
    let mut data: Vec<(String, String)> = Vec::new();
    for line in text::splitlines(body, false) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let mut chars = key.chars();
        let first_ok = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
        if !first_ok || !chars.all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            continue;
        }
        let v = text::strip(value).trim_matches(['"', '\'']).to_owned();
        match data.iter_mut().find(|(k, _)| k == key) {
            Some(slot) => slot.1 = v,
            None => data.push((key.to_owned(), v)),
        }
    }
    Some(data)
}

fn get<'a>(fm: &'a [(String, String)], key: &str) -> Option<&'a str> {
    fm.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

/// What `check_plugin` returns.
struct Checked {
    refused: Vec<String>,
    name: String,
    version: String,
    files: Vec<(String, PathBuf)>,
}

fn read_lossy(path: &Path) -> Result<String, QErr> {
    Ok(String::from_utf8_lossy(&std::fs::read(path)?).into_owned())
}

fn check_plugin(folder: &Path) -> Result<Checked, QErr> {
    let mut refused: Vec<String> = Vec::new();
    let (mut name, mut version): (String, Option<String>) = (String::new(), None);
    let files = walk(folder);
    let manifest = folder.join(".claude-plugin").join("plugin.json");
    match pyjson::load_file(&manifest) {
        Ok(meta) => {
            let pick = |key: &str| meta.get(key).filter(|v| pyjson::truthy(v)).map(py_str).unwrap_or_default();
            name = pick("name");
            let v = pick("version");
            version = Some(v.clone());
            if !re(&NAME_RX)?.is_match(&name) {
                refused.push(format!(
                    "P1 plugin.json name {} must be lower case letters, digits and hyphens",
                    text::repr(&name)
                ));
            }
            if !re(&SEMVER)?.is_match(&v) {
                refused.push(format!("P1 plugin.json version {} must be MAJOR.MINOR.PATCH", text::repr(&v)));
            }
        }
        Err(_) => refused.push(
            "P1 .claude-plugin/plugin.json is missing or not valid JSON; a folder without it is no plugin".to_owned(),
        ),
    }
    for (rel, full) in &files {
        if fs::is_link(full) {
            refused.push(format!("P2 {rel} is a symbolic link; copy the file instead"));
        } else if forbidden(basename(rel)) {
            refused.push(format!("P2 {rel} must not ship (secret, key, log or local file)"));
        } else if TEXT_EXT.iter().any(|e| rel.ends_with(e)) {
            let body = read_lossy(full)?;
            let rxs = [&SECRET_KEY, &SECRET_AKIA, &SECRET_GH, &SECRET_SK, &SECRET_XOX];
            let mut hit = false;
            for rx in rxs {
                if re(rx)?.search(&body).is_some() {
                    hit = true;
                    break;
                }
            }
            if hit {
                refused.push(format!("P5 {rel} looks like it holds a secret; value not shown"));
            }
        }
    }
    let skills = folder.join("skills");
    if skills.is_dir() {
        let mut entries: Vec<String> = std::fs::read_dir(&skills)?
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        entries.sort();
        for entry in entries {
            let dir = skills.join(&entry);
            let path = dir.join("SKILL.md");
            if dir.is_dir() && !path.is_file() {
                refused.push(format!("P3 skills/{entry} has no SKILL.md"));
            } else if path.is_file() {
                let body = fs::universal_newlines(&read_lossy(&path)?);
                let ok = frontmatter(&body)
                    .is_some_and(|fm| get(&fm, "name") == Some(entry.as_str()) && get(&fm, "description").is_some_and(|d| !d.is_empty()));
                if !ok {
                    refused.push(format!(
                        "P3 skills/{entry}/SKILL.md needs a frontmatter with name {entry} and a description"
                    ));
                }
            }
        }
    }
    let mpath = folder.join("MANIFEST.json");
    if mpath.is_file() {
        check_manifest(&mpath, version.as_deref(), &files, &mut refused);
    }
    Ok(Checked { refused, name, version: version.unwrap_or_default(), files })
}

/// P4: `MANIFEST.json` lists the same version and the same SHA-256 for every file, and no file is missing from it.
fn check_manifest(mpath: &Path, version: Option<&str>, files: &[(String, PathBuf)], refused: &mut Vec<String>) {
    let invalid = "P4 MANIFEST.json is not valid".to_owned();
    let Ok(man) = pyjson::load_file(mpath) else {
        refused.push(invalid);
        return;
    };
    let Value::Object(man) = man else {
        refused.push(invalid);
        return;
    };
    let listed = match man.get("files") {
        Some(v) if pyjson::truthy(v) => match v {
            Value::Object(m) => m.clone(),
            _ => {
                refused.push(invalid);
                return;
            }
        },
        _ => pyjson::Map::new(),
    };
    let mver = man.get("version").cloned().unwrap_or(Value::Null);
    let same = match version {
        Some(v) => mver.as_str() == Some(v),
        None => mver.is_null(),
    };
    if !same {
        refused.push(format!(
            "P4 MANIFEST.json version {} differs from plugin.json {}",
            pyjson::repr(&mver),
            version.map_or_else(|| "None".to_owned(), text::repr)
        ));
    }
    let actual: Vec<&(String, PathBuf)> =
        files.iter().filter(|(rel, full)| rel != "MANIFEST.json" && !fs::is_link(full)).collect();
    let mut all: Vec<String> = listed.keys().cloned().collect();
    all.extend(actual.iter().map(|(r, _)| r.clone()));
    all.sort();
    all.dedup();
    for rel in all {
        let found = actual.iter().find(|(r, _)| *r == rel);
        match (found, listed.get(&rel)) {
            (None, _) => refused.push(format!("P4 MANIFEST.json lists {rel} but the file is missing")),
            (Some(_), None) => refused.push(format!(
                "P4 {rel} is not listed in MANIFEST.json (a stray file would ship unchecked)"
            )),
            (Some((_, full)), Some(entry)) => {
                let Value::Object(entry) = entry else {
                    refused.push(invalid);
                    return;
                };
                let want = entry.get("sha256");
                let got = std::fs::read(full).map(|b| sha256(&b)).unwrap_or_default();
                if want.and_then(Value::as_str) != Some(got.as_str()) {
                    refused.push(format!("P4 {rel} differs from MANIFEST.json; regenerate the manifest"));
                }
            }
        }
    }
}

/// The zip as bytes: fixed time stamp, order and attributes, so the same files give the same bytes.
fn build_zip(files: &[(String, PathBuf)], top: &str) -> Result<Vec<u8>, QErr> {
    let mut writer = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let time = zip::DateTime::from_date_and_time(1980, 1, 1, 0, 0, 0).map_err(|e| QErr::failed(e.to_string()))?;
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(9))
        .last_modified_time(time)
        .unix_permissions(0o644);
    for (rel, full) in files {
        writer.start_file(format!("{top}/{rel}"), options).map_err(|e| QErr::failed(e.to_string()))?;
        writer.write_all(&std::fs::read(full)?)?;
    }
    let cursor = writer.finish().map_err(|e| QErr::failed(e.to_string()))?;
    let mut bytes = cursor.into_inner();
    patch_central_directory(&mut bytes);
    Ok(bytes)
}

/// Python writes `create_system = 3` (Unix) and `external_attr = 0o644 << 16` for every member; the `zip` crate writes the
/// host system and adds the regular-file bit. Both fields sit in the central directory, so they are set there.
fn patch_central_directory(b: &mut [u8]) {
    const EOCD: [u8; 4] = *b"PK\x05\x06";
    const CENTRAL: [u8; 4] = *b"PK\x01\x02";
    let le16 = |b: &[u8], at: usize| {
        b.get(at..at + 2).and_then(|x| <[u8; 2]>::try_from(x).ok()).map_or(0, |x| usize::from(u16::from_le_bytes(x)))
    };
    let le32 = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .and_then(|x| <[u8; 4]>::try_from(x).ok())
            .and_then(|x| usize::try_from(u32::from_le_bytes(x)).ok())
            .unwrap_or(0)
    };
    let Some(end) = b.windows(4).rposition(|w| w == EOCD) else { return };
    let (count, mut at) = (le16(b, end + 10), le32(b, end + 16));
    for _ in 0..count {
        if b.get(at..at + 4) != Some(&CENTRAL[..]) {
            return;
        }
        let next = at + 46 + le16(b, at + 28) + le16(b, at + 30) + le16(b, at + 32);
        if let Some(slot) = b.get_mut(at + 5) {
            *slot = 3;
        }
        if let Some(slot) = b.get_mut(at + 38..at + 42) {
            slot.copy_from_slice(&(0o644u32 << 16).to_le_bytes());
        }
        at = next;
    }
}

fn slashes(p: &str) -> String {
    if cfg!(windows) { p.replace('\\', "/") } else { p.to_owned() }
}

const BIN_WARNING: &str = "A plugin with a top-level bin/ folder cannot be uploaded to claude.ai or Cowork.";

fn cmd_build(a: &args::Args) -> Result<i32, QErr> {
    let plugin = a.pos("plugin").unwrap_or("");
    let folder = fs::abspath(Path::new(plugin));
    if !folder.is_dir() {
        out::line(&format!("ERROR not a folder: {plugin}; give the plugin folder"));
        return Ok(2);
    }
    let checked = check_plugin(&folder)?;
    if !checked.refused.is_empty() {
        for line in &checked.refused {
            out::line(&format!("REFUSED {line}"));
        }
        out::line(&format!("pack_plugin: REFUSED ({} problem(s)); nothing written", checked.refused.len()));
        return Ok(1);
    }
    let top = format!("{}-v{}", checked.name, checked.version);
    let out_dir = fs::abspath(Path::new(a.value("out").filter(|s| !s.is_empty()).unwrap_or("dist")));
    let out_s = out_dir.to_string_lossy().into_owned();
    let folder_s = folder.to_string_lossy().into_owned();
    let inside = fs::normcase(&out_s).starts_with(&format!("{}{}", fs::normcase(&folder_s), std::path::MAIN_SEPARATOR));
    if inside && out_dir.file_name().is_none_or(|n| n != "dist") {
        out::line("ERROR --out must be outside the plugin folder (or a folder named dist)");
        return Ok(2);
    }
    let zpath = join(&out_s, &format!("{top}.zip"));
    let tmp = format!("{zpath}.tmp");
    let data = build_zip(&checked.files, &top)?;
    let digest = sha256(&data);
    let warning = folder.join("bin").is_dir().then_some(BIN_WARNING);
    let mut state = "new";
    if Path::new(&zpath).exists() {
        let same = std::fs::read(&zpath)? == data;
        state = if same { "unchanged" } else { "differs" };
        if !same && !a.flag("replace") {
            out::line(&format!("REFUSED {zpath} exists and differs; add --replace to overwrite it"));
            return Ok(1);
        }
    }
    let apply = a.flag("apply");
    if apply {
        std::fs::create_dir_all(&out_dir)?;
        if state != "unchanged" {
            std::fs::write(&tmp, &data)?;
            std::fs::rename(&tmp, &zpath)?;
        }
        let mut names: Vec<String> =
            std::fs::read_dir(&out_dir)?.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        let mut sums: Vec<String> = Vec::new();
        for entry in names.iter().filter(|n| n.ends_with(".zip")) {
            sums.push(format!("{}  {entry}", sha256(&std::fs::read(out_dir.join(entry))?)));
        }
        fs::write_text_lf(&out_dir.join("SHA256SUMS.txt"), &(sums.join("\n") + "\n"))?;
    }
    if a.flag("json") {
        let v = obj! {
            "result" => if apply { "WRITTEN" } else { "DRY RUN" },
            "zip" => zpath.as_str(),
            "files" => checked.files.len(),
            "bytes" => data.len(),
            "sha256" => digest.as_str(),
            "state" => state,
            "warnings" => Value::Array(warning.iter().map(|w| Value::from(*w)).collect())
        };
        out::line(&pyjson::dumps(&v, Opts::default()));
    } else {
        out::line(&format!(
            "pack_plugin: {} {} ({} file(s), {} bytes, SHA-256 {}, {})",
            if apply { "WRITTEN" } else { "DRY RUN (nothing written)" },
            slashes(&zpath),
            checked.files.len(),
            data.len(),
            digest.get(..12).unwrap_or(""),
            state
        ));
        if let Some(w) = warning {
            out::line(&format!("WARN {w}"));
        }
        if !apply {
            out::line("to write: repeat the command with --apply");
        }
    }
    Ok(0)
}

/// A JSON file of the archive; `None` also when it is larger than an Office file may be.
fn read_entry(z: &mut zip::ZipArchive<Cursor<Vec<u8>>>, name: &str) -> Option<Vec<u8>> {
    let mut b = Vec::new();
    z.by_name(name).ok()?.take(MAX_XML + 1).read_to_end(&mut b).ok()?;
    (b.len() as u64 <= MAX_XML).then_some(b)
}

fn cmd_verify(a: &args::Args) -> Result<i32, QErr> {
    let zip_arg = a.pos("zip").unwrap_or("");
    let path = fs::abspath(Path::new(zip_arg));
    let mut results: Vec<(&str, bool, String)> = Vec::new();
    let raw = match std::fs::read(&path) {
        Ok(b) => b,
        Err(e) => {
            out::line(&format!("ERROR cannot read {zip_arg} ({})", exc_name(&e)));
            return Ok(2);
        }
    };
    let Ok(mut z) = zip::ZipArchive::new(Cursor::new(raw.clone())) else {
        out::line(&format!("ERROR cannot read {zip_arg} (BadZipFile)"));
        return Ok(2);
    };
    let file_name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let stem = file_name.rsplit_once('.').filter(|(s, _)| !s.is_empty()).map_or(file_name.clone(), |(s, _)| s.to_owned());
    let mut namelist: Vec<String> = Vec::new();
    for i in 0..z.len() {
        if let Ok(f) = z.by_index_raw(i)
            && let Ok(n) = f.name()
        {
            namelist.push(n.into_owned());
        }
    }
    let names: Vec<&String> = namelist.iter().filter(|n| !n.ends_with('/')).collect();
    let unsafe_names: Vec<&&String> = names
        .iter()
        .filter(|n| {
            n.starts_with(['/', '\\'])
                || n.split('/').any(|p| p == "..")
                || (text::len(n) > 1 && n.chars().nth(1) == Some(':'))
        })
        .collect();
    results.push((
        "V1",
        unsafe_names.is_empty(),
        format!("member names stay inside the zip{}", unsafe_names.first().map_or(String::new(), |n| format!(": {n}"))),
    ));
    let tops: std::collections::BTreeSet<&str> = names.iter().map(|n| n.split('/').next().unwrap_or("")).collect();
    results.push(("V2", tops.len() == 1 && tops.contains(stem.as_str()), format!("one top folder named {stem}")));
    let bad: Vec<&&String> = names.iter().filter(|n| forbidden(basename(n))).collect();
    results.push((
        "V3",
        bad.is_empty(),
        format!("no forbidden file{}", bad.first().map_or(String::new(), |n| format!(": {n}"))),
    ));
    let version = if stem.contains("-v") { stem.rsplit("-v").next().unwrap_or("").to_owned() } else { String::new() };
    let meta = read_entry(&mut z, &format!("{stem}/.claude-plugin/plugin.json"))
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| pyjson::loads(&s).ok());
    let v4 = match &meta {
        Some(Value::Object(m)) if !m.is_empty() => {
            m.get("version").map(py_str).as_deref() == Some(version.as_str())
                && format!("{}-v{version}", m.get("name").map_or("None".to_owned(), py_str)) == stem
        }
        _ => false,
    };
    results.push(("V4", v4, "plugin.json name and version match the zip name".to_owned()));
    let mkey = format!("{stem}/MANIFEST.json");
    if namelist.contains(&mkey) {
        results.push(verify_manifest(&mut z, &namelist, &names, &stem, &mkey));
    }
    let sums = path.parent().map(|p| p.join("SHA256SUMS.txt")).unwrap_or_default();
    if sums.is_file() {
        let body = read_lossy(&sums)?;
        let mut want: Vec<(String, String)> = Vec::new();
        for l in text::splitlines(&fs::universal_newlines(&body), false) {
            if let Some((digest, name)) = l.split_once("  ") {
                let item = (text::strip(name).to_owned(), digest.to_owned());
                match want.iter_mut().find(|(k, _)| *k == item.0) {
                    Some(slot) => slot.1 = item.1,
                    None => want.push(item),
                }
            }
        }
        let ok = want.iter().find(|(k, _)| *k == file_name).is_some_and(|(_, d)| *d == sha256(&raw));
        results.push(("V6", ok, "SHA256SUMS.txt holds the SHA-256 of the zip".to_owned()));
    }
    let failed = results.iter().filter(|r| !r.1).count();
    if a.flag("json") {
        let checks: Vec<Value> =
            results.iter().map(|(c, ok, t)| obj! {"code" => *c, "ok" => *ok, "text" => t.as_str()}).collect();
        let v = obj! {"result" => if failed > 0 { "FAIL" } else { "OK" }, "checks" => Value::Array(checks)};
        out::line(&pyjson::dumps(&v, Opts::default()));
    } else {
        out::line(&format!(
            "pack_plugin verify: {} ({} of {} check(s) passed)",
            if failed > 0 { "FAIL" } else { "OK" },
            results.len() - failed,
            results.len()
        ));
        for (code, ok, t) in &results {
            out::line(&format!("{} {code} {t}", if *ok { "PASS" } else { "FAIL" }));
        }
    }
    Ok(i32::from(failed > 0))
}

/// V5: `MANIFEST.json` inside the zip matches every file.
fn verify_manifest(
    z: &mut zip::ZipArchive<Cursor<Vec<u8>>>,
    namelist: &[String],
    names: &[&String],
    stem: &str,
    mkey: &str,
) -> (&'static str, bool, String) {
    let head = "MANIFEST.json matches every file";
    let invalid = ("V5", false, "MANIFEST.json is not valid".to_owned());
    let Some(Ok(Value::Object(man))) =
        read_entry(z, mkey).and_then(|b| String::from_utf8(b).ok()).map(|s| pyjson::loads(&s))
    else {
        return invalid;
    };
    let listed = match man.get("files") {
        Some(v) if pyjson::truthy(v) => match v {
            Value::Object(m) => m.clone(),
            _ => return invalid,
        },
        _ => pyjson::Map::new(),
    };
    let mut wrong: Vec<String> = Vec::new();
    for (r, v) in &listed {
        let Value::Object(entry) = v else { return invalid };
        let member = format!("{stem}/{r}");
        let ok = namelist.contains(&member)
            && z.by_name(&member).ok().and_then(|f| sha256_read(f).ok()).is_some_and(|sum| entry.get("sha256").and_then(Value::as_str) == Some(sum.as_str()));
        if !ok {
            wrong.push(r.clone());
        }
    }
    let extra: Vec<&String> = names
        .iter()
        .copied()
        .filter(|n| n.as_str() != mkey && !listed.contains_key(text::slice(n, isize::try_from(text::len(stem) + 1).unwrap_or(0), None)))
        .collect();
    let first = wrong.first().cloned().or_else(|| extra.first().map(|s| (*s).clone()));
    let ok = wrong.is_empty() && extra.is_empty();
    ("V5", ok, format!("{head}{}", first.map_or(String::new(), |f| format!(": {f}"))))
}

/// `q lab pack-plugin …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some((command, rest)) = argv.split_first() else {
        return Err(QErr::usage("q lab pack-plugin: error: the following arguments are required: command"));
    };
    match command.as_str() {
        "build" => match args::parse(&SPEC_BUILD, rest)? {
            Some(a) => cmd_build(&a),
            None => Ok(0),
        },
        "verify" => match args::parse(&SPEC_VERIFY, rest)? {
            Some(a) => cmd_verify(&a),
            None => Ok(0),
        },
        "-h" | "--help" => {
            out::line("usage: q lab pack-plugin [-h] {build,verify} ...");
            Ok(0)
        }
        other => Err(QErr::usage(format!(
            "q lab pack-plugin: error: argument command: invalid choice: '{other}' (choose from 'build', 'verify')"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn frontmatter_reads_keys() {
        let fm = frontmatter("---\nname: x\ndescription: \"Hello: world\"\n---\nbody").unwrap_or_default();
        assert_eq!(get(&fm, "name"), Some("x"));
        assert_eq!(get(&fm, "description"), Some("Hello: world"));
        assert!(frontmatter("no frontmatter").is_none());
        assert!(frontmatter("---\nname: x\n").is_none());
    }

    #[test]
    fn forbidden_names() {
        assert!(forbidden(".env"));
        assert!(forbidden("Server.KEY"));
        assert!(forbidden("a.local.json"));
        assert!(!forbidden("plugin.json"));
    }

    #[test]
    fn build_then_verify() {
        let d = fs::temp_dir("pp_").unwrap_or_default();
        let plugin = d.join("demo");
        std::fs::create_dir_all(plugin.join(".claude-plugin")).unwrap_or_default();
        std::fs::create_dir_all(plugin.join("skills").join("s1")).unwrap_or_default();
        std::fs::write(plugin.join(".claude-plugin").join("plugin.json"), "{\"name\": \"demo\", \"version\": \"1.0.0\"}")
            .unwrap_or_default();
        std::fs::write(plugin.join("skills").join("s1").join("SKILL.md"), "---\nname: s1\ndescription: d\n---\nx\n")
            .unwrap_or_default();
        let run = |w: &[&str]| {
            let v: Vec<String> = w.iter().map(|s| (*s).to_owned()).collect();
            let (o, _e, c) = out::capture(|| main(&v).unwrap_or(99));
            (o, c)
        };
        let p = plugin.to_string_lossy().into_owned();
        let o = d.join("out").to_string_lossy().into_owned();
        let (text1, c) = run(&["build", &p, "--out", &o, "--apply"]);
        assert_eq!(c, 0, "{text1}");
        let zip_path = d.join("out").join("demo-v1.0.0.zip").to_string_lossy().into_owned();
        let (text2, c) = run(&["verify", &zip_path]);
        assert_eq!(c, 0, "{text2}");
        assert!(text2.contains("5 of 5 check(s) passed"));
        let (text3, c) = run(&["build", &p, "--out", &o, "--apply"]);
        assert_eq!(c, 0);
        assert!(text3.contains("unchanged"));
        assert!(!text3.contains("WARN"));
        std::fs::create_dir_all(plugin.join("bin")).unwrap_or_default();
        std::fs::write(plugin.join("bin").join("tool"), "x").unwrap_or_default();
        let (text4, c) = run(&["build", &p, "--out", &o]);
        assert_ne!(c, 99);
        assert!(c == 1 && text4.contains("differs"), "{text4}");
        let (text5, c) = run(&["build", &p, "--out", &o, "--replace"]);
        assert_eq!(c, 0);
        assert!(text5.contains("WARN A plugin with a top-level bin/ folder cannot be uploaded to claude.ai or Cowork."));
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }
}
