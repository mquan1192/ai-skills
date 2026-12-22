//! Port of plugins/q-lab/skills/lint/scripts/skill_lint.py @1a50cb63fe93 (RS-15).
//!
//! Read-only quality check of skills and plugins (SKILL.md, references, scripts, plugin.json). Nothing is written
//! except `--out`. Exit 0 = no error, 1 = at least one error (or a warning with `--strict`), 2 = wrong arguments or
//! an unreadable PATH. The Python `ast.parse` of rule QL25 is replaced by `pysyntax` (CHOICE-17).

use crate::video::{dirname, join, kept, os_error_text, save_report};
use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::{flags, Re, StaticRe};
use qlib::{fs, glob, obj, out, re_static, text};
use std::path::Path;

const SUMMARY_LINES: usize = 40;
const MAX_CHARS: usize = 30000;
const TEXT_EXT: [&str; 16] = [
    ".md", ".py", ".json", ".txt", ".yml", ".yaml", ".sh", ".ps1", ".cmd", ".bat", ".js", ".ts", ".html", ".css",
    ".toml", ".csv",
];
const FORBIDDEN: [&str; 15] = [
    ".env", ".env.*", "*.pem", "*.key", "*.p12", "*.pfx", "id_rsa*", "id_ed25519*", "*.kdbx", "*.local.txt",
    "*.local.json", "*.log", ".ds_store", "thumbs.db", "desktop.ini",
];
const SKIP_DIRS: [&str; 5] = [".git", "__pycache__", "node_modules", ".probe", "dist"];
/// The fields of the Claude Code frontmatter reference (checked 2026-12-22); `version` is none of them.
const KNOWN_KEYS: [&str; 20] = [
    "name",
    "description",
    "argument-hint",
    "disable-model-invocation",
    "user-invocable",
    "allowed-tools",
    "license",
    "metadata",
    "compatibility",
    "model",
    "when_to_use",
    "paths",
    "effort",
    "context",
    "agent",
    "hooks",
    "shell",
    "arguments",
    "disallowed-tools",
    "background",
];
const BOOLEAN_KEYS: [&str; 2] = ["disable-model-invocation", "user-invocable"];

re_static!(NAME_RX, r"^[a-z0-9]+(-[a-z0-9]+)*$", flags::PY_DOLLAR); // T-2: `$` before a final newline
re_static!(
    CUE_RX,
    r"use (it )?(when|for|to|before|after)|when (the user|you|asked)|dùng (trước |sau )?(khi|để|cho)|khi (cần|người dùng)|使う|使用|とき|場合|用途",
    flags::I
);
re_static!(
    SIDE_RX,
    r"\b(publish|deploy|release|delete|remove|send|install|migrate|push|overwrite|upload)\b|xuất bản|phát hành|xóa|gửi|cài đặt|削除|公開|送信",
    flags::I
);
re_static!(
    PLACEHOLDER_RX,
    r"\b(TODO|FIXME|TBD|XXX)\b|\[(plugin|mode|job|constraint|what|when)\]|\[describe[^\]\n]*\]|<(replace|fill)[^>\n]*>|Lorem ipsum",
    flags::I
);
re_static!(IGNORE_RX, r"lint-ignore:\s*(QL\d+)");
re_static!(SECRET_KEY, r"-----BEGIN (RSA |EC |OPENSSH |DSA |PGP )?PRIVATE KEY-----");
re_static!(SECRET_AKIA, concat!(edge!(), r"AKIA[0-9A-Z]{16}", end!()));
re_static!(SECRET_GH, concat!(edge!(), r"gh[pousr]_[A-Za-z0-9]{36,}", end!(), r"|", edge!(), r"github_pat_[A-Za-z0-9_]{20,}"));
re_static!(SECRET_SK, concat!(edge!(), r"sk-[A-Za-z0-9_-]{20,}"));
re_static!(SECRET_XOX, concat!(edge!(), r"xox[baprs]-[A-Za-z0-9-]{10,}"));
re_static!(
    SECRET_ASSIGNED,
    concat!(edge!(), r#"(password|passwd|secret|api[_-]?key|token)\b\s*[:=]\s*["'][^"'\s]{8,}["']"#),
    flags::I
);
re_static!(PATH_RX, r#"[A-Za-z]:\\Users\\[^\\\s"']+|/hom[e]/[a-z][\w.-]*/|/Use[r]s/[A-Za-z][\w.-]*/"#);
re_static!(
    NET_RX,
    r"\b(urllib\.request|http\.client|requests\.(get|post|put)|socket\.socket|urlopen|Invoke-WebRequest|Invoke-RestMethod|curl |wget )",
    flags::I
);
re_static!(LINK_RX, r"\]\(([^)\s#]+)(?:#[^)\s]*)?\)");
re_static!(TICK_RX, r"`((?:references|scripts|assets|templates|examples|evals)/[^`\s<>*{}$]+)`");
re_static!(FENCE_RX, r"^\s*(```|~~~)");
// `$1`, `$ARGUMENTS[1]`: replaced by an argument of the skill; `\$1` stays
re_static!(ARG_RX, r"(?<!\\)\$(?:\d+|ARGUMENTS\[\d+\])");
re_static!(LIST_ITEM, r"^\s*(?:[-*+]|\d+[.)]|\|)");
re_static!(MD_LINK, r"\[[^\]\n]*\]\([^)\n]*\)");
re_static!(TICKS, r"`[^`\n]*`");
re_static!(FM_LINE, r"^([A-Za-z][\w-]*):\s?(.*)$");
re_static!(TOOLS_BASH, r"(^|[\s,\[])Bash(\(\*\))?($|[\s,\]])");
re_static!(TOC_RX, r"table of contents|contents|mục lục|目次|\]\(#");
re_static!(SCHEME_RX, r"^[a-z]+:");
re_static!(SEMVER_RX, r"^\d+\.\d+\.\d+([-+][\w.]+)?$", flags::PY_DOLLAR);

/// Every static pattern, for the R-3 test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &NAME_RX,
        &CUE_RX,
        &SIDE_RX,
        &PLACEHOLDER_RX,
        &IGNORE_RX,
        &SECRET_KEY,
        &SECRET_AKIA,
        &SECRET_GH,
        &SECRET_SK,
        &SECRET_XOX,
        &SECRET_ASSIGNED,
        &PATH_RX,
        &NET_RX,
        &LINK_RX,
        &TICK_RX,
        &FENCE_RX,
        &FM_LINE,
        &TOOLS_BASH,
        &TOC_RX,
        &SCHEME_RX,
        &SEMVER_RX,
        &ARG_RX,
        &LIST_ITEM,
        &MD_LINK,
        &TICKS,
    ]
}

fn re(s: &'static StaticRe) -> Result<&'static Re, Fail> {
    s.try_get().map_err(|e| Fail::Msg(e.msg.clone()))
}

const SPEC: Spec = Spec::new(
    "q lab skill-lint",
    &[
        Opt::flag("strict"),
        Opt::flag("json"),
        Opt::value("out"),
        Opt::flag("force").help("overwrite an existing --out file"),
        Opt::value("limit").int(),
        Opt::value("max-desc").int(),
        Opt::value("desc-warn").int(),
        Opt::value("body-lines").int(),
        Opt::value("body-bytes").int(),
        Opt::value("budget").int(),
        Opt::append("forbid-name"),
    ],
    &[Pos::one("path")],
);

/// What stops a run: `Msg` = Python `OSError` / `ValueError` (printed as `ERROR …`, exit 2); `Crash` = an exception
/// the script does not catch (traceback on stderr, exit 1; CHOICE-18).
enum Fail {
    Msg(String),
    Crash(String),
}

struct Settings {
    strict: bool,
    json: bool,
    out: Option<String>,
    force: bool,
    limit: i64,
    max_desc: i64,
    desc_warn: i64,
    body_lines: i64,
    body_bytes: i64,
    budget: i64,
    forbid: Vec<String>,
}

struct Finding {
    code: &'static str,
    level: &'static str,
    at: String,
    message: String,
    fix: String,
}

#[derive(Clone)]
enum Val {
    Str(String),
    Bool(bool),
}

type Data = Vec<(String, Val)>;

fn get<'a>(data: &'a Data, key: &str) -> Option<&'a Val> {
    data.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// `str(data.get(key, default))` for the two kinds of values the frontmatter holds.
fn val_str(v: Option<&Val>, missing: &str) -> String {
    match v {
        Some(Val::Str(s)) => s.clone(),
        Some(Val::Bool(b)) => text::py_bool(*b).to_owned(),
        None => missing.to_owned(),
    }
}

struct Lint {
    items: Vec<Finding>,
}

impl Lint {
    fn add(&mut self, code: &'static str, level: &'static str, at: &str, message: String, fix: &str) {
        self.items.push(Finding { code, level, at: at.to_owned(), message, fix: fix.to_owned() });
    }
}

fn read_text(path: &str) -> Result<(String, Vec<u8>), Fail> {
    let data = std::fs::read(path).map_err(|e| Fail::Msg(os_error_text(&e, path)))?;
    Ok((String::from_utf8_lossy(&data).into_owned(), data))
}

fn basename(p: &str) -> &str {
    p.rsplit(['/', '\\']).next().unwrap_or(p)
}

fn is_file(p: &str) -> bool {
    Path::new(p).is_file()
}

fn is_dir(p: &str) -> bool {
    Path::new(p).is_dir()
}

fn parse_scalar(value: &str) -> Val {
    let chars: Vec<char> = value.chars().collect();
    if let (Some(&first), Some(&last)) = (chars.first(), chars.last())
        && chars.len() >= 2
        && first == last
        && (first == '"' || first == '\'')
    {
        let inner: String = chars.get(1..chars.len() - 1).unwrap_or(&[]).iter().collect();
        return Val::Str(if first == '"' {
            inner.replace("\\\"", "\"").replace("\\\\", "\\")
        } else {
            inner.replace("''", "'")
        });
    }
    match value {
        "true" => Val::Bool(true),
        "false" => Val::Bool(false),
        _ => Val::Str(value.to_owned()),
    }
}

/// `(dict, body, error)`: minimal YAML, as the Python docstring says.
fn split_frontmatter(src: &str) -> Result<(Result<Data, String>, String), Fail> {
    let norm = src.replace("\r\n", "\n");
    let lines: Vec<&str> = norm.split('\n').collect();
    if lines.first().is_none_or(|l| text::strip(l) != "---") {
        return Ok((Err("no frontmatter (the first line must be ---)".to_owned()), String::new()));
    }
    let Some(end) = (1..lines.len()).find(|&i| lines.get(i).is_some_and(|l| text::strip(l) == "---")) else {
        return Ok((Err("frontmatter has no closing ---".to_owned()), String::new()));
    };
    let mut data: Data = Vec::new();
    for raw in lines.get(1..end).unwrap_or(&[]) {
        if text::strip(raw).is_empty() || text::lstrip(raw).starts_with('#') {
            continue;
        }
        if raw.starts_with([' ', '\t']) && !data.is_empty() {
            let Some(last) = data.last_mut() else { continue };
            let head = match &last.1 {
                Val::Str(s) if s.is_empty() => String::new(),
                Val::Str(s) => format!("{s}\n"),
                Val::Bool(true) => {
                    return Err(Fail::Crash("TypeError: unsupported operand type(s) for +: 'bool' and 'str'".to_owned()));
                }
                Val::Bool(false) => String::new(),
            };
            last.1 = Val::Str(format!("{head}{}", text::strip(raw)));
            continue;
        }
        let Some(m) = re(&FM_LINE)?.match_start(raw) else {
            return Ok((
                Err(format!("frontmatter line not understood: {}", text::slice(raw, 0, Some(40)))),
                String::new(),
            ));
        };
        let (key, value) = (m.group_str(1).to_owned(), text::strip(m.group_str(2)).to_owned());
        if data.iter().any(|(k, _)| *k == key) {
            return Ok((Err(format!("frontmatter key twice: {key}")), String::new()));
        }
        let block = ["|", ">", "|-", ">-", "|+", ">+"].contains(&value.as_str());
        data.push((key, if block { Val::Str(String::new()) } else { parse_scalar(&value) }));
    }
    Ok((Ok(data), lines.get(end + 1..).unwrap_or(&[]).join("\n")))
}

fn walk_files(folder: &str) -> Vec<String> {
    let mut out = Vec::new();
    fs::walk(Path::new(folder), &mut |w| {
        w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()));
        w.dirs.sort();
        let mut files = w.files.to_vec();
        files.sort();
        let dir = w.dir.to_string_lossy().into_owned();
        for name in files {
            out.push(join(&dir, &name));
        }
    });
    out
}

fn rel(path: &str, base: &str) -> String {
    fs::relpath(Path::new(path), Path::new(base))
        .unwrap_or_else(|_| path.to_owned())
        .replace(std::path::MAIN_SEPARATOR, "/")
}

/// Skill folders for a skill folder, a plugin folder or a folder of skill folders (depth <= 3).
fn find_skills(path: &str) -> Vec<String> {
    if is_file(&join(path, "SKILL.md")) {
        return vec![path.to_owned()];
    }
    let mut found: Vec<String> = Vec::new();
    fs::walk(Path::new(path), &mut |w| {
        w.dirs.retain(|d| !SKIP_DIRS.contains(&d.as_str()) && d != ".claude-plugin");
        w.dirs.sort();
        let current = w.dir.to_string_lossy().into_owned();
        if current != path && w.files.iter().any(|f| f == "SKILL.md") {
            found.push(current.clone());
            w.dirs.clear();
        }
        let tail = current.get(path.len()..).unwrap_or("");
        if tail.matches(std::path::MAIN_SEPARATOR).count() >= 3 {
            w.dirs.clear();
        }
    });
    found
}

/// QL01–QL07. `None` = the frontmatter cannot be read (the skill is skipped).
fn check_frontmatter(
    f: &mut Lint,
    skill: &str,
    base: &str,
    o: &Settings,
    descs: &mut Vec<(usize, bool)>,
) -> Result<Option<(Data, String, String)>, Fail> {
    let at = rel(&join(skill, "SKILL.md"), base);
    let (src, _raw) = read_text(&join(skill, "SKILL.md"))?;
    let (parsed, body) = split_frontmatter(&src)?;
    let data = match parsed {
        Ok(d) => d,
        Err(error) => {
            f.add("QL01", "ERROR", &at, error, "start the file with a frontmatter block: ---, name, description, ---");
            return Ok(None);
        }
    };
    let name_v = get(&data, "name");
    let folder = basename(skill);
    match name_v {
        Some(Val::Str(name)) if !name.is_empty() => {
            if name != folder {
                f.add(
                    "QL02",
                    "ERROR",
                    &at,
                    format!("name {} differs from the folder name {}", text::repr(name), text::repr(folder)),
                    "rename the folder or the name so they are equal",
                );
            }
            let len = text::len(name);
            if !re(&NAME_RX)?.is_match(name) || len > 64 {
                f.add(
                    "QL02",
                    "ERROR",
                    &at,
                    "name must be lower case letters, digits and single hyphens, up to 64 characters".to_owned(),
                    "for example: invoice-check",
                );
            } else if len > 20 {
                f.add("QL02", "WARN", &at, format!("name is longer than 20 characters ({len})"), "shorten it");
            }
            let lower = name.to_lowercase();
            for word in ["claude", "anthropic"].iter().map(|w| (*w).to_owned()).chain(o.forbid.iter().cloned()) {
                if lower.contains(&word.to_lowercase()) {
                    f.add(
                        "QL02",
                        "ERROR",
                        &at,
                        format!("name contains the reserved word {}", text::repr(&word)),
                        "choose another name",
                    );
                }
            }
        }
        _ => f.add("QL02", "ERROR", &at, "name is missing".to_owned(), &format!("add name: {folder}")),
    }
    let mut desc = String::new();
    match get(&data, "description") {
        Some(Val::Str(d)) if !text::strip(d).is_empty() => {
            desc.clone_from(d);
            let n = i64::try_from(text::len(d)).unwrap_or(i64::MAX);
            if n > o.max_desc {
                f.add(
                    "QL03",
                    "ERROR",
                    &at,
                    format!("description has {n} characters, the limit is {}", o.max_desc),
                    "shorten it; keep what and when, drop the steps",
                );
            } else if n > o.desc_warn {
                f.add(
                    "QL03",
                    "WARN",
                    &at,
                    format!("description has {n} characters, the target is {}", o.desc_warn),
                    "shorten it",
                );
            }
            if n < 40 {
                f.add(
                    "QL03",
                    "WARN",
                    &at,
                    format!("description is very short ({n} characters)"),
                    "say what the skill does and when to use it",
                );
            }
            if d.contains('<') || d.contains('>') {
                f.add("QL03", "ERROR", &at, "description contains < or >".to_owned(), "remove the angle brackets");
            }
            let cue = format!("{d} {}", val_str(get(&data, "when_to_use"), ""));
            if !re(&CUE_RX)?.is_match(&cue) {
                f.add(
                    "QL04",
                    "WARN",
                    &at,
                    "description has no when-to-use cue".to_owned(),
                    "add a sentence such as 'Use when ...' (or 'Dùng khi ...')",
                );
            }
        }
        _ => f.add(
            "QL03",
            "ERROR",
            &at,
            "description is missing or empty".to_owned(),
            "say what the skill does and when to use it",
        ),
    }
    for key in BOOLEAN_KEYS {
        if let Some(Val::Str(_)) = get(&data, key) {
            f.add("QL05", "ERROR", &at, format!("{key} must be true or false"), "write true or false without quotes");
        }
    }
    for (key, _) in &data {
        if !KNOWN_KEYS.contains(&key.as_str()) {
            f.add("QL05", "WARN", &at, format!("unknown frontmatter key {key}"), "remove it or check the spelling");
        }
    }
    if let Some(Val::Str(needs)) = get(&data, "compatibility")
        && text::len(needs) > 500
    {
        f.add(
            "QL05",
            "WARN",
            &at,
            format!("compatibility has {} characters, the limit is 500", text::len(needs)),
            "shorten it",
        );
    }
    let manual = matches!(get(&data, "disable-model-invocation"), Some(Val::Bool(true)));
    if !manual {
        let name_part = match name_v {
            Some(Val::Str(s)) => s.clone(),
            Some(Val::Bool(true)) => {
                return Err(Fail::Crash("TypeError: unsupported operand type(s) for +: 'bool' and 'str'".to_owned()));
            }
            _ => String::new(),
        };
        if re(&SIDE_RX)?.is_match(&format!("{name_part} {desc}")) {
            f.add(
                "QL06",
                "WARN",
                &at,
                "the name or description suggests a side effect but the skill can run by itself".to_owned(),
                "add disable-model-invocation: true if it publishes, deletes, sends or installs",
            );
        }
    }
    if let Some(Val::Str(tools)) = get(&data, "allowed-tools")
        && re(&TOOLS_BASH)?.is_match(tools)
    {
        f.add(
            "QL07",
            "WARN",
            &at,
            "allowed-tools lists Bash without a command pattern".to_owned(),
            "list the commands, for example Bash(python:*)",
        );
    }
    descs.push((text::len(&desc), manual));
    Ok(Some((data, src, body)))
}

/// Words of a line besides links, code and markup; a Japanese character counts as half a word.
fn own_words(line: &str) -> Result<usize, Fail> {
    let msg = |e: QErr| Fail::Msg(e.msg);
    let bare = re(&TICKS)?.sub(" ", &re(&MD_LINK)?.sub(" ", line, 0).map_err(msg)?, 0).map_err(msg)?;
    let cjk = |c: char| ('\u{3040}'..='\u{30ff}').contains(&c) || ('\u{3400}'..='\u{9fff}').contains(&c);
    let words = bare.split(|c: char| !c.is_alphanumeric() || cjk(c)).filter(|w| !w.is_empty()).count();
    Ok(words + bare.chars().filter(|c| cjk(*c)).count() / 2)
}

/// A table row such as `| effects | [glass](references/glass.md) |`: its first cell says when.
fn row_label(line: &str) -> Result<bool, Fail> {
    match line.trim().strip_prefix('|').and_then(|r| r.split_once('|')) {
        Some((first, _)) if !first.contains("references/") => Ok(own_words(first)? >= 1),
        _ => Ok(false),
    }
}

/// QL10, QL11, QL15, QL16.
fn check_body(f: &mut Lint, skill: &str, base: &str, o: &Settings, src: &str, body: &str) -> Result<(), Fail> {
    let at = rel(&join(skill, "SKILL.md"), base);
    let lines = i64::try_from(src.matches('\n').count() + 1).unwrap_or(i64::MAX);
    let size = i64::try_from(src.len()).unwrap_or(i64::MAX);
    if lines > 500 || size > 20000 {
        f.add(
            "QL10",
            "ERROR",
            &at,
            format!("SKILL.md has {lines} lines and {size} bytes (limits 500 and 20000)"),
            "move detail into references/",
        );
    } else if lines > o.body_lines || size > o.body_bytes {
        f.add(
            "QL10",
            "WARN",
            &at,
            format!("SKILL.md has {lines} lines and {size} bytes (target {} and {})", o.body_lines, o.body_bytes),
            "move detail into references/",
        );
    }
    let mut fence: Option<String> = None;
    let mut seen: Vec<String> = Vec::new();
    // reference -> some line says when to read it
    let mut refs: Vec<(String, bool)> = Vec::new();
    // the line above a list, `Read before you edit:`, speaks for its items
    let mut lead = false;
    let mut args: Vec<String> = Vec::new();
    for line in body.split('\n') {
        if let Some(m) = re(&FENCE_RX)?.match_start(line) {
            let mark = m.group_str(1).to_owned();
            fence = if fence.as_deref() == Some(mark.as_str()) { None } else { fence.or(Some(mark)) };
            continue;
        }
        if fence.is_some() {
            for a in re(&ARG_RX)?.findall(line) {
                if !args.iter().any(|x| x == a) {
                    args.push(a.to_owned());
                }
            }
            continue;
        }
        let item = re(&LIST_ITEM)?.is_match(line);
        if !item && !text::strip(line).is_empty() {
            lead = text::rstrip(line).ends_with([':', '：']) && own_words(line)? >= 2;
        }
        let mut targets: Vec<String> =
            re(&LINK_RX)?.find_iter(line).iter().map(|m| m.group_str(1).to_owned()).collect();
        targets.extend(re(&TICK_RX)?.findall(line).into_iter().map(str::to_owned));
        for target in targets {
            let target = target.trim_end_matches(['.', ',', ';', ':']).to_owned();
            if target.starts_with("references/") {
                let told = own_words(line)? >= 2 || (item && lead) || row_label(line)?;
                match refs.iter_mut().find(|(t, _)| *t == target) {
                    Some(slot) => slot.1 |= told,
                    None => refs.push((target.clone(), told)),
                }
            }
            if re(&SCHEME_RX)?.match_start(&target).is_some()
                || target.starts_with(['/', '#', '~'])
                || seen.contains(&target)
            {
                continue;
            }
            seen.push(target.clone());
            let mut p = skill.to_owned();
            for part in target.split('/') {
                p = join(&p, part);
            }
            if !Path::new(&p).exists() {
                f.add(
                    "QL11",
                    "ERROR",
                    &at,
                    format!("names a file that does not exist: {target}"),
                    "create the file or correct the path",
                );
            }
        }
    }
    let skip = re(&IGNORE_RX)?.findall(body);
    if !args.is_empty() && !skip.contains(&"QL15") {
        f.add(
            "QL15",
            "WARN",
            &at,
            format!("{} in a code block is replaced by an argument of the skill ($0 is the first)", args.join(", ")),
            "write \\$1 when the shell or awk needs it; for a wanted argument add <!-- lint-ignore: QL15 -->",
        );
    }
    for (target, _) in refs.iter().filter(|(_, told)| !told) {
        f.add(
            "QL16",
            "WARN",
            &at,
            format!("names {target} without saying when to read it"),
            "add the condition, for example: before you change a rule, read this file",
        );
    }
    Ok(())
}

/// QL12, QL13, QL14, QL20–QL25.
fn check_files(f: &mut Lint, skill: &str, base: &str, mention: &str) -> Result<(), Fail> {
    let mut pieces: Vec<String> = Vec::new();
    for path in walk_files(skill) {
        let name = basename(&path).to_owned();
        let at = rel(&path, base);
        let part = rel(&path, skill);
        if fs::is_link(Path::new(&path)) {
            f.add("QL21", "ERROR", &at, "symbolic link".to_owned(), "copy the file instead of linking it");
            continue;
        }
        let lower = name.to_lowercase();
        if FORBIDDEN.iter().any(|pat| glob::fnmatch(&lower, pat)) {
            f.add(
                "QL21",
                "ERROR",
                &at,
                "file that must not ship (secret, key, log or local file)".to_owned(),
                "delete it and rotate the secret if it was real",
            );
            continue;
        }
        if !TEXT_EXT.iter().any(|e| lower.ends_with(e)) {
            continue;
        }
        let (body, raw) = read_text(&path)?;
        let skip: Vec<&str> = re(&IGNORE_RX)?.findall(&body);
        if raw.windows(2).any(|w| w == b"\r\n") {
            f.add("QL20", "WARN", &at, "CRLF line endings".to_owned(), "save the file with LF line endings");
        }
        for (label, rx) in [
            ("private key", &SECRET_KEY),
            ("AWS access key id", &SECRET_AKIA),
            ("GitHub token", &SECRET_GH),
            ("API key (sk-)", &SECRET_SK),
            ("Slack token", &SECRET_XOX),
            ("assigned secret", &SECRET_ASSIGNED),
        ] {
            if re(rx)?.is_match(&body) {
                f.add(
                    "QL22",
                    "ERROR",
                    &at,
                    format!("looks like a secret ({label}); the value is not shown"),
                    "remove it, use [MASKED], and rotate it if it was real",
                );
                break;
            }
        }
        if re(&PATH_RX)?.is_match(&body) {
            f.add(
                "QL23",
                "WARN",
                &at,
                "contains a machine path (a user folder)".to_owned(),
                "use a relative path or a placeholder",
            );
        }
        if part.starts_with("scripts/") && name.ends_with(".py") {
            if let Some(line) = pysyntax::error_line(&body) {
                f.add("QL25", "ERROR", &at, format!("Python syntax error at line {line}"), "fix the syntax");
            }
            if re(&NET_RX)?.is_match(&body) && !skip.contains(&"QL24") {
                f.add(
                    "QL24",
                    "WARN",
                    &at,
                    "the script calls the network or an outside program".to_owned(),
                    "a skill script should work offline; get the owner's agreement first",
                );
            }
        }
        if let Some(sub) = part.strip_prefix("references/") {
            if sub.contains('/') {
                f.add(
                    "QL13",
                    "WARN",
                    &at,
                    "reference nested below references/ (depth more than one)".to_owned(),
                    "keep references one level deep",
                );
            }
            if raw.len() > 8192 {
                f.add("QL13", "WARN", &at, format!("reference has {} bytes (target 8192)", raw.len()), "split it");
            }
            let top = body.split('\n').take(40).collect::<Vec<_>>().join("\n").to_lowercase();
            if body.matches('\n').count() > 100 && !re(&TOC_RX)?.is_match(&top) {
                f.add("QL13", "WARN", &at, "long reference without a table of contents".to_owned(), "add one at the top");
            }
        }
        if name.ends_with(".md") {
            let shown = body.split('\n').filter(|l| !l.starts_with("argument-hint:")).collect::<Vec<_>>().join("\n");
            if let Some(m) = re(&PLACEHOLDER_RX)?.search(&shown) {
                f.add(
                    "QL14",
                    "WARN",
                    &at,
                    format!("unfinished placeholder text ({})", text::slice(m.as_str(), 0, Some(20))),
                    "finish or delete it",
                );
            }
            pieces.push(body);
        }
    }
    pieces.push(mention.to_owned());
    let joined = pieces.join("\n");
    for path in walk_files(skill) {
        let part = rel(&path, skill);
        let top = part.split('/').next().unwrap_or("");
        if ["references", "scripts", "assets"].contains(&top)
            && part.contains('/')
            && !part.ends_with(".pyc")
            && !joined.contains(basename(&path))
            && !joined.contains(&part)
        {
            f.add(
                "QL12",
                "WARN",
                &rel(&path, base),
                "bundled file is not mentioned in the skill".to_owned(),
                "name it in SKILL.md with the condition to read or run it, or delete it",
            );
        }
    }
    Ok(())
}

fn py_type(v: &Value) -> &'static str {
    match v {
        Value::Null => "NoneType",
        Value::Bool(_) => "bool",
        Value::Number(n) if n.is_i64() || n.is_u64() => "int",
        Value::Number(_) => "float",
        Value::String(_) => "str",
        Value::Array(_) => "list",
        Value::Object(_) => "dict",
    }
}

fn py_str(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        other => pyjson::repr(other),
    }
}

/// QL30, QL31. `false` = the folder has no `.claude-plugin/plugin.json`.
fn check_plugin(f: &mut Lint, path: &str) -> Result<bool, Fail> {
    let manifest = join(&join(path, ".claude-plugin"), "plugin.json");
    if !is_file(&manifest) {
        return Ok(false);
    }
    let at = ".claude-plugin/plugin.json";
    let (body, _raw) = read_text(&manifest)?;
    let Ok(data) = pyjson::loads(&body) else {
        f.add("QL30", "ERROR", at, "not valid JSON".to_owned(), "fix the JSON");
        return Ok(true);
    };
    let Value::Object(map) = &data else {
        return Err(Fail::Crash(format!("AttributeError: '{}' object has no attribute 'get'", py_type(&data))));
    };
    for key in ["name", "description", "version"] {
        if !map.get(key).is_some_and(pyjson::truthy) {
            f.add(
                "QL30",
                if key == "name" { "ERROR" } else { "WARN" },
                at,
                format!("{key} is missing"),
                &format!("add {key}"),
            );
        }
    }
    if let Some(name) = map.get("name").filter(|v| pyjson::truthy(v))
        && !re(&NAME_RX)?.is_match(&py_str(name))
    {
        f.add(
            "QL30",
            "ERROR",
            at,
            "plugin name is not kebab-case".to_owned(),
            "use lower case letters, digits and hyphens",
        );
    }
    if let Some(version) = map.get("version").filter(|v| pyjson::truthy(v))
        && !re(&SEMVER_RX)?.is_match(&py_str(version))
    {
        f.add(
            "QL30",
            "WARN",
            at,
            format!("version {} is not SemVer", pyjson::repr(version)),
            "use MAJOR.MINOR.PATCH",
        );
    }
    if is_dir(&join(path, "bin")) {
        f.add(
            "QL34",
            "WARN",
            "bin",
            "a plugin with a top-level bin/ folder cannot be uploaded to claude.ai or Cowork".to_owned(),
            "move it, or keep it when the plugin is only for Claude Code",
        );
    }
    for folder in ["skills", "agents", "commands", "hooks"] {
        if is_dir(&join(&join(path, ".claude-plugin"), folder)) {
            f.add(
                "QL31",
                "ERROR",
                &format!(".claude-plugin/{folder}"),
                "component folder inside .claude-plugin/".to_owned(),
                "move it next to .claude-plugin/, at the plugin root",
            );
        }
    }
    Ok(true)
}

/// `(findings, skill count, always-on characters)`.
fn lint(path: &str, o: &Settings) -> Result<(Vec<Finding>, usize, usize), Fail> {
    let mut f = Lint { items: Vec::new() };
    let mut descs: Vec<(usize, bool)> = Vec::new();
    let base = if is_file(&join(path, "SKILL.md")) { dirname(path) } else { path.to_owned() };
    let is_plugin = check_plugin(&mut f, path)?;
    let skills = find_skills(path);
    if skills.is_empty() && !is_plugin {
        return Err(Fail::Msg(format!(
            "no SKILL.md found under {path}; give a skill folder, a plugin folder or a folder of skills"
        )));
    }
    let mut names: Vec<(String, String)> = Vec::new();
    for skill in &skills {
        let Some((data, src, body)) = check_frontmatter(&mut f, skill, &base, o, &mut descs)? else {
            continue;
        };
        check_body(&mut f, skill, &base, o, &src, &body)?;
        check_files(&mut f, skill, &base, &src)?;
        let key = val_str(get(&data, "name"), "None");
        if let Some((_, first)) = names.iter().find(|(k, _)| *k == key) {
            f.add("QL32", "WARN", &rel(skill, &base), format!("same skill name as {first}"), "rename one of them");
        }
        let here = rel(skill, &base);
        match names.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = here,
            None => names.push((key, here)),
        }
    }
    let always: usize = descs.iter().filter(|(_, manual)| !manual).map(|(n, _)| *n).sum();
    if o.budget != 0 && i64::try_from(always).unwrap_or(i64::MAX) > o.budget {
        let at = if path != base { rel(path, &base) } else { ".".to_owned() };
        f.add(
            "QL33",
            "WARN",
            &at,
            format!("descriptions of skills the model may call add up to {always} characters (budget {})", o.budget),
            "shorten descriptions or make a skill manual-only",
        );
    }
    Ok((f.items, skills.len(), always))
}

fn is_bad(i: &Finding, strict: bool) -> bool {
    i.level == "ERROR" || (strict && i.level == "WARN")
}

fn finding_value(i: &Finding) -> Value {
    obj! {"code" => i.code, "level" => i.level, "where" => i.at.as_str(), "message" => i.message.as_str(), "fix" => i.fix.as_str()}
}

struct Summary {
    errors: usize,
    warnings: usize,
    skills: usize,
    always: usize,
    fail: bool,
}

fn summary(items: &[Finding], skills: usize, always: usize, strict: bool) -> Summary {
    Summary {
        errors: items.iter().filter(|i| i.level == "ERROR").count(),
        warnings: items.iter().filter(|i| i.level == "WARN").count(),
        skills,
        always,
        fail: items.iter().any(|i| is_bad(i, strict)),
    }
}

fn result_value(s: &Summary, total: usize, strict: bool, shown: &[&Finding]) -> Value {
    obj! {
        "result" => if s.fail { "FAIL" } else { "OK" },
        "skills" => s.skills,
        "errors" => s.errors,
        "warnings" => s.warnings,
        "always_on_chars" => s.always,
        "strict" => strict,
        "total" => total,
        "findings" => Value::Array(shown.iter().map(|i| finding_value(i)).collect()),
        "truncated" => shown.len() < total
    }
}

fn line_of(i: &Finding) -> String {
    format!("{} {} {}: {}; fix: {}", i.level, i.code, i.at, i.message, i.fix)
}

fn headline(s: &Summary) -> String {
    format!(
        "skill_lint: {} ({} error(s), {} warning(s) in {} skill(s); descriptions the model may call: {} characters)",
        if s.fail { "FAIL" } else { "OK" },
        s.errors,
        s.warnings,
        s.skills,
        s.always
    )
}

fn render(items: &[&Finding], s: &Summary, o: &Settings, argv_path: &str) -> String {
    let total = items.len();
    if o.json {
        let mut shown: Vec<&Finding> = items.iter().take(usize::try_from(o.limit.max(0)).unwrap_or(usize::MAX)).copied().collect();
        loop {
            let mut data = result_value(s, total, o.strict, &shown);
            if shown.len() < total
                && let Value::Object(m) = &mut data
            {
                m.insert("next".to_owned(), Value::from(format!("q lab skill-lint {argv_path} --json --out FILE")));
            }
            let rendered = pyjson::dumps(&data, Opts::utf8());
            if text::len(&rendered) <= MAX_CHARS || shown.is_empty() {
                return rendered;
            }
            shown.truncate(shown.len() / 2);
        }
    }
    let tail: Vec<String> = o.out.iter().map(|p| format!("full report: {p}")).collect();
    let cap = i64::try_from(SUMMARY_LINES.saturating_sub(2 + tail.len())).unwrap_or(0);
    let mut room = usize::try_from(o.limit.min(cap).max(0)).unwrap_or(0);
    loop {
        let shown: Vec<&Finding> = items.iter().take(room).copied().collect();
        let mut lines = vec![headline(s)];
        lines.extend(shown.iter().map(|i| line_of(i)));
        if shown.len() < total {
            lines.push(format!(
                "{} more finding(s); next: q lab skill-lint {argv_path} --out FILE",
                total - shown.len()
            ));
        }
        lines.extend(tail.iter().cloned());
        let rendered = lines.join("\n");
        if text::len(&rendered) <= MAX_CHARS || room == 0 {
            return rendered;
        }
        room /= 2;
    }
}

fn settings(a: &args::Args) -> Settings {
    Settings {
        strict: a.flag("strict"),
        json: a.flag("json"),
        out: a.value("out").filter(|s| !s.is_empty()).map(str::to_owned),
        force: a.flag("force"),
        limit: a.int("limit").unwrap_or(20),
        max_desc: a.int("max-desc").unwrap_or(1024),
        desc_warn: a.int("desc-warn").unwrap_or(500),
        body_lines: a.int("body-lines").unwrap_or(150),
        body_bytes: a.int("body-bytes").unwrap_or(6144),
        budget: a.int("budget").unwrap_or(0),
        forbid: a.values("forbid-name").to_vec(),
    }
}

fn run(o: &Settings, shown_path: &str, path: &str) -> Result<i32, Fail> {
    let (mut items, count, always) = lint(path, o)?;
    items.sort_by(|x, y| ((x.level != "ERROR"), x.code, &x.at).cmp(&((y.level != "ERROR"), y.code, &y.at)));
    let refs: Vec<&Finding> = items.iter().collect();
    let s = summary(&items, count, always, o.strict);
    if let Some(out_path) = &o.out {
        let body = if o.json {
            pyjson::dumps(&result_value(&s, items.len(), o.strict, &refs), Opts::utf8().indent(1)) + "\n"
        } else {
            let mut lines = vec![headline(&s)];
            lines.extend(items.iter().map(line_of));
            lines.join("\n") + "\n"
        };
        save_report(out_path, &body, o.force)
            .map_err(|e| Fail::Msg(os_error_text(&e, out_path)))?
            .ok_or_else(|| Fail::Msg(kept(out_path)))?;
    }
    out::line(&render(&refs, &s, o, shown_path));
    Ok(i32::from(s.fail))
}

/// `q lab skill-lint …`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(a) = args::parse(&SPEC, argv)? else {
        return Ok(0);
    };
    let o = settings(&a);
    let given = a.pos("path").unwrap_or("");
    if !is_dir(given) {
        out::line(&format!("ERROR not a folder: {given}; give a skill folder, a plugin folder or a folder of skills"));
        return Ok(2);
    }
    let path = fs::abspath(Path::new(given)).to_string_lossy().into_owned();
    match run(&o, given, &path) {
        Ok(code) => Ok(code),
        Err(Fail::Msg(m)) => {
            out::line(&format!("ERROR {m}"));
            Ok(2)
        }
        Err(Fail::Crash(m)) => {
            out::err_line(&format!("Traceback (most recent call last):\n{m}"));
            Ok(1)
        }
    }
}

/// `ast.parse` stand-in for QL25 (CHOICE-17): a tokeniser with Python 3.12's tokenizer errors plus a few statement
/// checks that are certain (missing `:`, missing block, stray indent, `name name`, dangling operator). It reports the
/// line of the first error, as `SyntaxError.lineno` does, and stays silent on anything it is not sure about.
mod pysyntax {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum K {
        Name,
        Num,
        Str,
        Op,
        Newline,
        Indent,
        Dedent,
    }

    struct Tok {
        k: K,
        s: String,
        line: usize,
        depth: usize,
    }

    struct Lex {
        toks: Vec<Tok>,
        hard: Option<usize>,
        eof_bracket: Option<usize>,
        unsure: bool,
        nlines: usize,
    }

    const KEYWORDS: [&str; 35] = [
        "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda", "nonlocal",
        "not", "or", "pass", "raise", "return", "try", "while", "with", "yield",
    ];
    const SOFT: [&str; 3] = ["match", "case", "type"];
    const COMPOUND: [&str; 11] = ["if", "elif", "else", "while", "for", "try", "except", "finally", "with", "def", "class"];
    const OPS3: [&str; 5] = ["**=", "//=", ">>=", "<<=", "..."];
    const OPS2: [&str; 19] = [
        "->", ":=", "==", "!=", "<=", ">=", "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "@=", "**", "//", "<<", ">>",
    ];
    const TRAILING: [&str; 29] = [
        "=", "+", "-", "/", "//", "%", "**", "@", "&", "|", "^", "<<", ">>", "<", ">", "<=", ">=", "==", "!=", ".",
        "->", "+=", "-=", "*=", "/=", "//=", "%=", ":=", "~",
    ];

    fn ident_char(c: char) -> bool {
        c.is_ascii_alphanumeric()
            || c == '_'
            || (!c.is_ascii() && !c.is_whitespace() && !c.is_control() && c != '\u{feff}' && c != '\u{fffd}')
    }

    fn is_prefix(word: &str) -> bool {
        let w = word.to_ascii_lowercase();
        matches!(w.as_str(), "r" | "u" | "b" | "f" | "br" | "rb" | "fr" | "rf")
    }

    enum StrEnd {
        Done(usize),
        Unterminated,
        Unsure,
    }

    fn is_open(c: char) -> bool {
        matches!(c, '(' | '[' | '{')
    }

    fn matches_pair(open: char, close: char) -> bool {
        matches!((open, close), ('(', ')') | ('[', ']') | ('{', '}'))
    }

    /// Body of a string starting at `i` (after the opening quotes); the index after the closing quotes.
    fn scan_str(c: &[char], mut i: usize, q: char, triple: bool, f: bool, line: &mut usize) -> StrEnd {
        loop {
            let Some(&ch) = c.get(i) else { return StrEnd::Unterminated };
            match ch {
                '\\' => {
                    if c.get(i + 1) == Some(&'\n') {
                        *line += 1;
                    }
                    i += 2;
                }
                '\n' => {
                    if !triple {
                        return StrEnd::Unterminated;
                    }
                    *line += 1;
                    i += 1;
                }
                _ if ch == q => {
                    if !triple {
                        return StrEnd::Done(i + 1);
                    }
                    if c.get(i + 1) == Some(&q) && c.get(i + 2) == Some(&q) {
                        return StrEnd::Done(i + 3);
                    }
                    i += 1;
                }
                '{' if f => {
                    if c.get(i + 1) == Some(&'{') {
                        i += 2;
                    } else {
                        match scan_field(c, i + 1, line) {
                            Some(next) => i = next,
                            None => return StrEnd::Unsure,
                        }
                    }
                }
                _ => i += 1,
            }
        }
    }

    /// A replacement field of an f-string (PEP 701: any quotes inside); the index after its `}`.
    fn scan_field(c: &[char], mut i: usize, line: &mut usize) -> Option<usize> {
        let mut depth = 1usize;
        loop {
            let ch = *c.get(i)?;
            match ch {
                '\'' | '"' => {
                    let triple = c.get(i + 1) == Some(&ch) && c.get(i + 2) == Some(&ch);
                    let start = if triple { i + 3 } else { i + 1 };
                    let mut k = i;
                    let mut word = String::new();
                    while k > 0 {
                        match c.get(k - 1) {
                            Some(p) if p.is_ascii_alphabetic() => {
                                word.insert(0, *p);
                                k -= 1;
                            }
                            _ => break,
                        }
                    }
                    let nested_f = is_prefix(&word) && word.to_ascii_lowercase().contains('f');
                    match scan_str(c, start, ch, triple, nested_f, line) {
                        StrEnd::Done(next) => i = next,
                        _ => return None,
                    }
                }
                '(' | '[' | '{' => {
                    depth += 1;
                    i += 1;
                }
                ')' | ']' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return None;
                    }
                    i += 1;
                }
                '}' => {
                    depth -= 1;
                    i += 1;
                    if depth == 0 {
                        return Some(i);
                    }
                }
                '#' => return None,
                '\n' => {
                    *line += 1;
                    i += 1;
                }
                ':' if depth == 1 => return scan_spec(c, i + 1, line),
                _ => i += 1,
            }
        }
    }

    /// The format spec after `:` up to the `}` that closes the field.
    fn scan_spec(c: &[char], mut i: usize, line: &mut usize) -> Option<usize> {
        loop {
            match *c.get(i)? {
                '}' => return Some(i + 1),
                '{' => i = scan_field(c, i + 1, line)?,
                '\n' => {
                    *line += 1;
                    i += 1;
                }
                _ => i += 1,
            }
        }
    }

    fn push(lx: &mut Lex, k: K, s: &str, line: usize, depth: usize) {
        lx.toks.push(Tok { k, s: s.to_owned(), line, depth });
    }

    fn lex(src: &str) -> Lex {
        let c: Vec<char> = src.chars().collect();
        let nlines = src.matches('\n').count() + usize::from(!src.is_empty() && !src.ends_with('\n'));
        let mut lx = Lex { toks: Vec::new(), hard: None, eof_bracket: None, unsure: false, nlines };
        let mut stack: Vec<(char, usize)> = Vec::new();
        let mut indents: Vec<usize> = vec![0];
        let (mut i, mut line, mut line_start) = (0usize, 1usize, true);
        'main: loop {
            if line_start && stack.is_empty() {
                let (mut col, mut j) = (0usize, i);
                while let Some(&ch) = c.get(j) {
                    match ch {
                        ' ' => col += 1,
                        '\t' => col = (col / 8 + 1) * 8,
                        '\u{c}' => col = 0,
                        _ => break,
                    }
                    j += 1;
                }
                match c.get(j) {
                    None => break 'main,
                    Some('\n') => {
                        i = j + 1;
                        line += 1;
                        continue 'main;
                    }
                    Some('#') => {
                        while c.get(j).is_some_and(|&x| x != '\n') {
                            j += 1;
                        }
                        i = j;
                        if c.get(j) == Some(&'\n') {
                            i += 1;
                            line += 1;
                        }
                        continue 'main;
                    }
                    _ => {}
                }
                i = j;
                line_start = false;
                let top = indents.last().copied().unwrap_or(0);
                if col > top {
                    indents.push(col);
                    push(&mut lx, K::Indent, "", line, 0);
                } else if col < top {
                    while indents.last().is_some_and(|&t| t > col) {
                        indents.pop();
                        push(&mut lx, K::Dedent, "", line, 0);
                    }
                    if indents.last().copied().unwrap_or(0) != col {
                        lx.hard = Some(line);
                        break 'main;
                    }
                }
            }
            let Some(&ch) = c.get(i) else { break 'main };
            let depth = stack.len();
            match ch {
                ' ' | '\t' | '\u{c}' => i += 1,
                '\n' => {
                    if stack.is_empty() {
                        push(&mut lx, K::Newline, "", line, 0);
                        line_start = true;
                    }
                    line += 1;
                    i += 1;
                }
                '#' => {
                    while c.get(i).is_some_and(|&x| x != '\n') {
                        i += 1;
                    }
                }
                '\\' => {
                    if c.get(i + 1) == Some(&'\n') && c.get(i + 2).is_some() {
                        i += 2;
                        line += 1;
                    } else {
                        lx.hard = Some(line);
                        break 'main;
                    }
                }
                '(' | '[' | '{' => {
                    push(&mut lx, K::Op, &ch.to_string(), line, depth);
                    stack.push((ch, line));
                    i += 1;
                }
                ')' | ']' | '}' => {
                    match stack.pop() {
                        Some((open, _)) if matches_pair(open, ch) => {}
                        _ => {
                            lx.hard = Some(line);
                            break 'main;
                        }
                    }
                    push(&mut lx, K::Op, &ch.to_string(), line, stack.len());
                    i += 1;
                }
                '\'' | '"' => match string_at(&c, i, i, &mut line) {
                    Ok((next, start_line)) => {
                        push(&mut lx, K::Str, "", start_line, depth);
                        i = next;
                    }
                    Err(unsure) => {
                        if unsure {
                            lx.unsure = true;
                        } else {
                            lx.hard = Some(line);
                        }
                        break 'main;
                    }
                },
                _ if ch.is_ascii_digit() || (ch == '.' && c.get(i + 1).is_some_and(char::is_ascii_digit)) => {
                    let start = i;
                    let hex = ch == '0' && matches!(c.get(i + 1), Some('x' | 'X'));
                    while let Some(&x) = c.get(i) {
                        let sign = matches!(x, '+' | '-')
                            && !hex
                            && i > start
                            && matches!(c.get(i - 1), Some('e' | 'E'));
                        if x.is_ascii_alphanumeric() || x == '_' || x == '.' || sign {
                            i += 1;
                        } else {
                            break;
                        }
                    }
                    push(&mut lx, K::Num, "", line, depth);
                }
                _ if ident_char(ch) => {
                    let start = i;
                    while c.get(i).is_some_and(|&x| ident_char(x)) {
                        i += 1;
                    }
                    let word: String = c.get(start..i).unwrap_or(&[]).iter().collect();
                    if matches!(c.get(i), Some('\'' | '"')) && is_prefix(&word) {
                        match string_at(&c, i, start, &mut line) {
                            Ok((next, start_line)) => {
                                push(&mut lx, K::Str, "", start_line, depth);
                                i = next;
                            }
                            Err(unsure) => {
                                if unsure {
                                    lx.unsure = true;
                                } else {
                                    lx.hard = Some(line);
                                }
                                break 'main;
                            }
                        }
                    } else {
                        push(&mut lx, K::Name, &word, line, depth);
                    }
                }
                _ if ch.is_ascii() && !ch.is_control() => {
                    let three: String = c.get(i..i + 3).unwrap_or(&[]).iter().collect();
                    let two: String = c.get(i..i + 2).unwrap_or(&[]).iter().collect();
                    let op = if OPS3.contains(&three.as_str()) {
                        three
                    } else if OPS2.contains(&two.as_str()) {
                        two
                    } else if "+-*/%@&|^~<>=:;,.".contains(ch) {
                        ch.to_string()
                    } else {
                        lx.hard = Some(line);
                        break 'main;
                    };
                    i += op.chars().count();
                    push(&mut lx, K::Op, &op, line, depth);
                }
                _ => {
                    lx.hard = Some(line);
                    break 'main;
                }
            }
        }
        if lx.hard.is_none() && !lx.unsure {
            if let Some(&(_, l)) = stack.last() {
                lx.eof_bracket = Some(l);
            } else {
                if lx.toks.last().is_some_and(|t| t.k != K::Newline) {
                    push(&mut lx, K::Newline, "", line, 0);
                }
                for _ in 1..indents.len() {
                    push(&mut lx, K::Dedent, "", nlines.max(1), 0);
                }
            }
        }
        lx
    }

    /// A string whose quote is at `quote` (its prefix starts at `start`): `(index after it, line it starts on)`;
    /// `Err(true)` = not sure (an f-string), `Err(false)` = unterminated.
    fn string_at(c: &[char], quote: usize, start: usize, line: &mut usize) -> Result<(usize, usize), bool> {
        let Some(&q) = c.get(quote) else { return Err(true) };
        let prefix: String = c.get(start..quote).unwrap_or(&[]).iter().collect();
        let triple = c.get(quote + 1) == Some(&q) && c.get(quote + 2) == Some(&q);
        let body = if triple { quote + 3 } else { quote + 1 };
        let start_line = *line;
        let f = prefix.to_ascii_lowercase().contains('f');
        match scan_str(c, body, q, triple, f, line) {
            StrEnd::Done(next) => Ok((next, start_line)),
            StrEnd::Unterminated => {
                *line = start_line;
                Err(f)
            }
            StrEnd::Unsure => Err(true),
        }
    }

    fn atom(t: &Tok) -> Option<char> {
        match t.k {
            K::Name if !KEYWORDS.contains(&t.s.as_str()) && !SOFT.contains(&t.s.as_str()) => Some('A'),
            K::Num => Some('N'),
            K::Str => Some('S'),
            _ => None,
        }
    }

    fn plain_name(t: &Tok) -> bool {
        t.k == K::Name && !KEYWORDS.contains(&t.s.as_str())
    }

    fn is_op(t: &Tok, s: &str) -> bool {
        t.k == K::Op && t.s == s
    }

    /// The first certain statement error: its line.
    fn parse_error(toks: &[Tok], eof_line: usize) -> Option<usize> {
        let mut i = 0;
        let mut expect_block = false;
        while i < toks.len() {
            let mut indent_line: Option<usize> = None;
            while let Some(t) = toks.get(i) {
                match t.k {
                    K::Indent => indent_line = Some(t.line),
                    K::Dedent => {}
                    _ => break,
                }
                i += 1;
            }
            if expect_block {
                if indent_line.is_none() {
                    return Some(toks.get(i).map_or(eof_line, |t| t.line));
                }
            } else if let Some(l) = indent_line {
                return Some(l);
            }
            expect_block = false;
            if i >= toks.len() {
                break;
            }
            let start = i;
            while toks.get(i).is_some_and(|t| t.k != K::Newline) {
                i += 1;
            }
            let lt = toks.get(start..i).unwrap_or(&[]);
            let nl_line = toks.get(i).map_or(eof_line, |t| t.line);
            i += 1;
            if let Some(l) = check_line(lt, nl_line) {
                return Some(l);
            }
            expect_block = lt.last().is_some_and(|t| is_op(t, ":") && t.depth == 0);
        }
        expect_block.then_some(eof_line)
    }

    fn check_line(lt: &[Tok], nl_line: usize) -> Option<usize> {
        let first = lt.first()?;
        let head = if first.k == K::Name && first.s == "async" { lt.get(1) } else { Some(first) };
        if let Some(h) = head.filter(|h| h.k == K::Name && COMPOUND.contains(&h.s.as_str())) {
            let mut pending = 0usize;
            let mut found = false;
            for t in lt.iter().filter(|t| t.depth == 0) {
                if t.k == K::Name && t.s == "lambda" {
                    pending += 1;
                } else if is_op(t, ":") {
                    if pending > 0 {
                        pending -= 1;
                    } else {
                        found = true;
                        break;
                    }
                }
            }
            if !found {
                return Some(nl_line);
            }
            if h.s == "def" || h.s == "class" {
                let at = usize::from(first.s == "async");
                if let Some(n) = lt.get(at + 1)
                    && !plain_name(n)
                {
                    return Some(n.line);
                }
            }
        }
        for w in lt.windows(2) {
            let (Some(a), Some(b)) = (w.first(), w.get(1)) else { continue };
            if (is_op(a, "(") || is_op(a, "{")) && is_op(b, ":") {
                return Some(b.line);
            }
            if a.k == K::Op && (is_open(first_char(a)) || is_op(a, ",")) && is_op(b, ",") {
                return Some(b.line);
            }
            if a.k == K::Op && TRAILING.contains(&a.s.as_str()) && is_op(b, ";") {
                return Some(b.line);
            }
            if let (Some(x), Some(y)) = (atom(a), atom(b)) {
                let bad = match (x, y) {
                    ('S', 'S') => false,
                    (_, 'A' | 'N') => true,
                    ('A' | 'N', 'S') => true,
                    _ => false,
                };
                if bad {
                    return Some(b.line);
                }
            }
        }
        let last = lt.last()?;
        if last.k == K::Op && TRAILING.contains(&last.s.as_str()) {
            return Some(nl_line);
        }
        None
    }

    fn first_char(t: &Tok) -> char {
        t.s.chars().next().unwrap_or(' ')
    }

    /// `Some(line)` when Python's `ast.parse` would raise `SyntaxError` ("None" for a null byte); `None` otherwise.
    pub(super) fn error_line(src: &str) -> Option<String> {
        if src.contains('\0') {
            return Some("None".to_owned());
        }
        let norm = src.replace("\r\n", "\n").replace('\r', "\n");
        let lx = lex(&norm);
        if lx.unsure {
            return None;
        }
        if let Some(l) = lx.hard {
            return Some(l.to_string());
        }
        if let Some(l) = parse_error(&lx.toks, lx.nlines.max(1)) {
            return Some(l.to_string());
        }
        lx.eof_bracket.map(|l| l.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(words: &[&str]) -> (String, i32) {
        let v: Vec<String> = words.iter().map(|s| (*s).to_owned()).collect();
        let (o, _e, c) = out::capture(|| main(&v).unwrap_or(99));
        (o, c)
    }

    fn skill(dir: &Path, name: &str, desc: &str, body: &str) -> String {
        let folder = dir.join(name);
        std::fs::create_dir_all(&folder).unwrap_or_default();
        std::fs::write(folder.join("SKILL.md"), format!("---\nname: {name}\ndescription: \"{desc}\"\n---\n{body}"))
            .unwrap_or_default();
        folder.to_string_lossy().into_owned()
    }

    const GOOD: &str = "Check invoices against a price list. Use when the user gives an invoice file. Kiểm hóa đơn.";

    #[test]
    fn patterns_compile() {
        assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    }

    #[test]
    fn frontmatter_scalars() {
        assert!(matches!(parse_scalar("\"a\\\"b\""), Val::Str(s) if s == "a\"b"));
        assert!(matches!(parse_scalar("'it''s'"), Val::Str(s) if s == "it's"));
        assert!(matches!(parse_scalar("true"), Val::Bool(true)));
        assert!(matches!(parse_scalar("\"true\""), Val::Str(s) if s == "true"));
        let (r, body) = split_frontmatter("---\nname: x\nnote: |\n  a\n  b\n---\nbody\n").unwrap_or_else(|_| (Err(String::new()), String::new()));
        assert_eq!(body, "body\n");
        let data = r.unwrap_or_default();
        assert!(matches!(get(&data, "note"), Some(Val::Str(s)) if s == "a\nb"));
        let (r, _) = split_frontmatter("---\nname: x\nname: y\n---\n").unwrap_or_else(|_| (Ok(Vec::new()), String::new()));
        assert!(matches!(r, Err(e) if e == "frontmatter key twice: name"));
    }

    #[test]
    fn clean_skill_passes_and_bad_one_fails() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let ok = skill(&d, "invoice-check", GOOD, "# t\n");
        let (o, c) = run(&[&ok]);
        assert_eq!(c, 0, "{o}");
        assert!(o.starts_with("skill_lint: OK (0 error(s), 0 warning(s) in 1 skill(s); descriptions the model may call: "));
        let bad = skill(&d, "Bad", "x", "# t\n");
        let (o, c) = run(&[&bad, "--json"]);
        assert_eq!(c, 1);
        assert!(o.contains("\"code\": \"QL02\""));
        let missing = d.join("nope").to_string_lossy().into_owned();
        assert_eq!(run(&[&missing]).1, 2);
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn rules_fire() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let s = skill(&d, "demo-skill", GOOD, "# t\n\nRun `scripts/bad.py` and `references/gone.md`.\n");
        let scripts = Path::new(&s).join("scripts");
        std::fs::create_dir_all(&scripts).unwrap_or_default();
        std::fs::write(scripts.join("bad.py"), "def broken(:\n").unwrap_or_default();
        std::fs::write(scripts.join("note.md"), "TODO later\r\n").unwrap_or_default();
        let (o, c) = run(&[&s]);
        assert_eq!(c, 1);
        assert!(o.contains("ERROR QL25 demo-skill/scripts/bad.py: Python syntax error at line 1; fix: fix the syntax"));
        assert!(o.contains("ERROR QL11 demo-skill/SKILL.md: names a file that does not exist: references/gone.md"));
        assert!(o.contains("WARN QL14 demo-skill/scripts/note.md: unfinished placeholder text (TODO)"));
        assert!(o.contains("WARN QL20 demo-skill/scripts/note.md: CRLF line endings"));
        let (o2, c2) = run(&[&s, "--limit", "1"]);
        assert_eq!(c2, 1);
        assert!(o2.contains("more finding(s); next: q lab skill-lint"));
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn frontmatter_keys_of_the_reference() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let with = |keys: &str| {
            let s = skill(&d, "demo-skill", GOOD, "# t\n");
            let p = Path::new(&s).join("SKILL.md");
            let body =
                std::fs::read_to_string(&p).unwrap_or_default().replace("\n---\n#", &format!("\n{keys}\n---\n#"));
            std::fs::write(&p, body).unwrap_or_default();
            run(&[&s]).0
        };
        assert!(
            with("arguments: [issue]\ndisallowed-tools: Bash\nbackground: false").contains("0 error(s), 0 warning(s)")
        );
        assert!(with("version: 1.0.0").contains("WARN QL05 demo-skill/SKILL.md: unknown frontmatter key version"));
        assert!(with(&format!("compatibility: {}", "x".repeat(501))).contains("QL05"));
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn arguments_in_a_code_block() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let out = |body: &str| run(&[&skill(&d, "demo-skill", GOOD, body)]).0;
        assert!(out("# t\n\n```\nawk '{print $1, $2}' f\n```\n")
            .contains("WARN QL15 demo-skill/SKILL.md: $1, $2 in a code block"));
        for fine in [
            "# t\n\n```\nawk '{print \\$1}' f; echo $HOME\n```\n",
            "# t\n\nThe first word is $0.\n",
            "# t\n<!-- lint-ignore: QL15 -->\n```\ngh pr view $0\n```\n",
        ] {
            assert!(!out(fine).contains("QL15"), "{fine}");
        }
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn a_reference_needs_its_condition() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let refs = d.join("demo-skill").join("references");
        std::fs::create_dir_all(&refs).unwrap_or_default();
        std::fs::write(refs.join("a.md"), "# a\n").unwrap_or_default();
        let out = |body: &str| run(&[&skill(&d, "demo-skill", GOOD, body)]).0;
        for bare in [
            "- `references/a.md`\n",
            "See [a](references/a.md).\n",
            "Files:\n\n- [a](references/a.md)\n",
            "| [a](references/a.md) | x |\n",
        ] {
            assert!(out(bare).contains("WARN QL16 demo-skill/SKILL.md: names references/a.md without"), "{bare}");
        }
        for told in [
            "Before you change a rule, read `references/a.md`.\n",
            "Read before you edit:\n\n- `references/a.md`\n",
            "規則を変える前に `references/a.md` を読む。\n",
            "- `references/a.md`\n\nFor tables see `references/a.md`.\n",
            "| a table is wrong | `references/a.md` |\n",
            "| Mode | Read |\n|---|---|\n| effects | [glass](references/a.md) |\n",
        ] {
            assert!(!out(told).contains("QL16"), "{told}");
        }
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn bin_at_the_plugin_root() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        std::fs::create_dir_all(d.join(".claude-plugin")).unwrap_or_default();
        std::fs::write(
            d.join(".claude-plugin").join("plugin.json"),
            "{\"name\": \"demo\", \"description\": \"d\", \"version\": \"1.0.0\"}",
        )
        .unwrap_or_default();
        let p = d.to_string_lossy().into_owned();
        assert!(!run(&[&p]).0.contains("QL34"));
        std::fs::create_dir_all(d.join("bin")).unwrap_or_default();
        let (o, c) = run(&[&p]);
        assert!(o.contains("WARN QL34 bin:") && c == 0, "{o}");
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    /// AS-020 (no when-to-use cue) and AS-023 (a bundled file nobody names) are QL04 and QL12.
    #[test]
    fn cue_and_unnamed_file() {
        let d = fs::temp_dir("sl_").unwrap_or_default();
        let s = skill(&d, "demo-skill", "Checks invoices against a list of prices and reports the gaps.", "# t\n");
        std::fs::create_dir_all(Path::new(&s).join("assets")).unwrap_or_default();
        std::fs::write(Path::new(&s).join("assets").join("list.csv"), "a\n").unwrap_or_default();
        let o = run(&[&s]).0;
        assert!(o.contains("QL04") && o.contains("QL12"), "{o}");
        std::fs::remove_dir_all(&d).unwrap_or_default();
    }

    #[test]
    fn python_syntax_lines() {
        let cases: [(&str, Option<&str>); 24] = [
            ("x = 1 2\ny = 'unterminated\n", Some("2")),
            ("x = 1 2\ny = (1,\n", Some("1")),
            ("a = 1\nfoo(1,\n  2\n", Some("2")),
            ("a = (1,\nb = [2,\n", Some("2")),
            ("a = 1\nb = '''abc\n\n", Some("2")),
            ("a = 1\nb = 'abc\nc = 2\n", Some("2")),
            ("def f():\n", Some("1")),
            ("def f():\n\n# c\n", Some("3")),
            ("def f():\nx = 1\n", Some("2")),
            ("x = 1\n  y = 2\n", Some("2")),
            ("if 1:\n    x = 1\n  y = 2\n", Some("3")),
            ("if x\n    y\n", Some("1")),
            ("if (a and\n  b)\n    y\n", Some("2")),
            ("print 'x'\n", Some("1")),
            ("x y\nz = (\n", Some("1")),
            ("x = f\"{d[\"a\"]}\"\n", None),
            ("x = (1]\n", Some("1")),
            ("x = 1)\n", Some("1")),
            ("x = 1 \\\n", Some("1")),
            ("x = 1\0\n", Some("None")),
            ("\u{feff}x = 1\n", Some("1")),
            ("x = \n", Some("1")),
            ("x = 1\ny = \n", Some("2")),
            ("def broken(:\n", Some("1")),
        ];
        for (src, want) in cases {
            assert_eq!(pysyntax::error_line(src).as_deref(), want, "{src:?}");
        }
        let fine = "import os\n\n@dec\nclass A(B):\n    x: int = 1\n    def f(self, *a, **k) -> int:\n        return [i for i in range(3) if i][::2]\n\nmatch xs:\n    case 1:\n        pass\nprint(f\"{a:>{w}} {b!r}\", end='')\nz = lambda q: q\nif a: b = 1; c = 2\nelse: pass\n";
        assert_eq!(pysyntax::error_line(fine), None);
    }
}
