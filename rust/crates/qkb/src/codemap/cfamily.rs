//! Scanner of C, C++, Qt, C#, TypeScript and JavaScript: one pass over the text without literals, a header buffer,
//! and a stack of braces. It reads no types and follows no includes: names and lines are candidates.

use super::util::{byte, from, is_word, one_space, sl};
use super::{Lang, Sym, blank, clean_sig};
use qlib::re_static;
use qlib::re::flags::S;
use qlib::text::{lstrip, rstrip, slice, strip};

re_static!(pub DEFINE, r"^\s*#\s*define\s+([A-Za-z_]\w*)(\([^)]*\))?");
re_static!(pub DIRECTIVE, r"^\s*#\s*(\w+)");
re_static!(pub IF_ZERO, r"^\s*#\s*if\s+(?:0|false)\b");
re_static!(
    pub OPERATOR_TAIL,
    r#"((?:[A-Za-z_]\w*\s*(?:<[^<>;{}]*>)?\s*::\s*)*operator\s*(?:\(\s*\)|\[\s*\]|new\s*\[\s*\]|delete\s*\[\s*\]|new\b|delete\b|\"\s*\"\s*\w+|[^\w\s(]+|[A-Za-z_][\w:<>\s*&]*?))\s*$"#
);
re_static!(
    pub NAME_TAIL,
    r"((?:[A-Za-z_$][\w$]*\s*(?:<[^()<>;{}]*(?:<[^()<>;{}]*>[^()<>;{}]*)*>)?\s*::\s*)*~?\s*[A-Za-z_$][\w$]*)\s*$"
);
// `(?::(?!:).*)?` of the Python pattern, written without look-ahead
re_static!(
    pub CPP_REM,
    r"^(?:(?:const|volatile|noexcept(?:\s*\([^)]*\))?|override|final|mutable|throw\s*\([^)]*\)|&&|&|->\s*[^:{=]+?|=\s*(?:0|default|delete)|Q_DECL_\w+|[A-Z][A-Z0-9_]+)\s*)*(?::(?:[^:].*)?)?$",
    S
);
re_static!(pub CS_REM, r"^(?::\s*(?:base|this)\s*\(.*\))?\s*(?:where\s+.+)?$", S);
re_static!(pub JS_REM, r"^(?::\s*.+)?$", S);
re_static!(
    pub LITERAL_ARG,
    r#"^(?:[-+]?\d[\w.']*|\"…\"|'…'|\"\s*\"|'\s*'|true|false|nullptr|NULL|this|&\w.*|[\w:]*::[\w:]+|\w+\.\w.*|\w+->\w.*)$"#
);
re_static!(
    pub TYPE_HEAD,
    r"^(?:(?:public|private|protected|internal|static|sealed|abstract|partial|readonly|unsafe|new|file|ref|export|default|declare|typedef|final|inline|extern)\s+)*(class|struct|union|interface|enum|record|namespace|module)\b(.*)$",
    S
);
re_static!(pub ACCESS, r"^(?:public|private|protected|internal|signals|slots|Q_SIGNALS|Q_SLOTS)(?:\s+(?:slots|Q_SLOTS))?$");
re_static!(pub QT_MACRO, r"\s*(?:Q_[A-Z_0-9]+|QT_[A-Z_0-9]+|Q_DECL_[A-Z_0-9]+)\b\s*");
re_static!(pub ALLCAPS_CALL, r"\s*[A-Z][A-Z0-9_]{2,}\s*\(");
re_static!(pub TEMPLATE, r"template\s*<");
re_static!(pub EXTERN_C, r#"extern\s+\"\s*\""#);
re_static!(pub EXTERN_BLOCK, r#"extern\s+\"\s*\"\s*$"#);
re_static!(pub ATTRIBUTE, r"(?:__declspec|__attribute__)\s*\(");
re_static!(pub JS_DECORATOR, r"@[\w$.]+");
re_static!(pub TYPE_CUT, r"\bextends\b|\bimplements\b|\bwhere\b|\(|<|=");
re_static!(pub TYPE_TOKEN, r"[A-Za-z_$][\w$.:]*");
re_static!(pub ENUM_CLASS, r"^\s*(?:class|struct)\b");
re_static!(pub WHERE, r"\bwhere\b");
re_static!(pub NO_FUNCTION, r"\b(?:return|else|case|throw|goto|new|delete|co_return)\b");
re_static!(pub INIT_LIST, r"\)\s*(?:noexcept\s*)?:");
re_static!(pub CS_PROPERTY, r"^[\w<>\[\],.?:\s]+?\s+([A-Za-z_]\w*)\s*$");
re_static!(pub CS_NAMESPACE, r"^(?:file\s+)?namespace\s+([\w.]+)$");
re_static!(pub SKIP_STATEMENT, r"^(?:friend|using\s+namespace|class\s+\w+$|struct\s+\w+$|enum\s+(?:class\s+)?\w+$)");
re_static!(pub USING_ALIAS, r"^(?:template\s*<.*>\s*)?using\s+([A-Za-z_]\w*)\s*=", S);
re_static!(pub TYPEDEF_FUNCTION, r"\(\s*\*\s*([A-Za-z_]\w*)\s*\)\s*\(");
re_static!(pub TYPEDEF_NAME, r"([A-Za-z_]\w*)\s*(?:\[[^\]]*\])?\s*$");
re_static!(pub DELEGATE, r"\bdelegate\b");
re_static!(
    pub JS_NEW_STMT,
    r"^\s*(?:export|import|const|let|var|function|class|interface|type|enum|async|abstract|declare|namespace|module|@|if|for|while|switch|try|return|throw|do)\b|^\s*@"
);
re_static!(
    pub JS_COL0,
    r"^(?:export\s|import\s|function\s|class\s|interface\s|type\s|enum\s|const\s|let\s|var\s|declare\s|abstract\s|async\s+function)"
);
re_static!(
    pub JS_MEMBER_START,
    r"^\s*(?:(?:public|private|protected|static|readonly|abstract|override|async|declare|get|set|accessor)\s+)*\*?\s*[#\w$]+\s*[?!]?\s*[(<:=]"
);
re_static!(pub JS_FUNC, r"^(?:async\s+)?function\s*\*?\s*([\w$]+)?\s*");
re_static!(
    pub JS_MEMBER,
    r"^((?:(?:public|private|protected|static|readonly|abstract|override|async|declare|accessor)\s+)*)(?:(get|set)\s+)?\*?\s*([#\w$]+)\s*[?!]?\s*(?:<[^()]*>)?\s*\("
);
re_static!(
    pub JS_ARROW_RHS,
    r"^\s*(?:async\s+)?(?:function\b|(?:<[^()]*>)?\s*\([^()]*(?:\([^()]*\)[^()]*)*\)\s*(?::[^=]+)?=>|[\w$]+\s*=>)",
    S
);
re_static!(pub JS_VAR, r"^(?:export\s+)?(?:declare\s+)?(?:const|let|var)\s+([\w$]+)\s*(?::[^=]+)?=?", S);
re_static!(pub JS_ASSIGN_FN, r"^([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\s*=");
re_static!(pub JS_TYPE, r"^(?:export\s+)?(?:declare\s+)?type\s+([\w$]+)");
re_static!(
    pub JS_DECL_FN,
    r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?(?:async\s+)?function\s*\*?\s*([\w$]+)"
);
// the look-ahead of the Python pattern is a plain group here; group 3 ends where the Python match ended
re_static!(
    pub JS_PROP_ARROW,
    r"^((?:(?:public|private|protected|static|readonly|override|declare)\s+)*)([#\w$]+)\s*[?!]?\s*(?::[^=]+)?(=\s*)(?:async\s+)?(?:\(|[\w$]+\s*=>|function\b)",
    S
);
re_static!(
    pub JS_ABSTRACT,
    r"^((?:(?:public|private|protected|static|abstract|override|declare)\s+)*)([#\w$]+)\s*[?!]?\s*(?:<[^()]*>)?\s*\("
);
re_static!(pub JS_EXPORT, r"^(?:export\s+)?(?:default\s+)?(?:declare\s+)?");
re_static!(pub JS_DEFAULT, r"^export\s+default\s+(?!class\b|function\b|async\s+function\b)");
re_static!(pub JS_GLOBAL, r"^declare\s+global\s*$");
re_static!(pub JS_MODULE_NAME, r#"\s*[\w$.\"']"#);

/// Words that a `(` follows without being a function.
const NON_FUNCTIONS: [&str; 38] = [
    "if", "for", "while", "switch", "catch", "return", "sizeof", "alignof", "using", "lock", "foreach", "fixed", "new",
    "throw", "typeof", "delete", "case", "else", "do", "goto", "co_return", "co_await", "await", "emit", "Q_EMIT",
    "Q_FOREACH", "forever", "static_assert", "defined", "nameof", "default", "checked", "unchecked", "yield", "in", "of",
    "function", "constexpr",
];
/// Calls that stand in front of a function head.
const SKIP_CALLS: [&str; 9] = [
    "decltype", "alignas", "__declspec", "__attribute__", "noexcept", "throw", "Q_DECL_DEPRECATED_X", "Q_DECL_DEPRECATED",
    "Q_REQUIRED_RESULT",
];

fn is(re: &'static qlib::re::StaticRe, s: &str) -> bool {
    re.get().is_some_and(|r| r.is_match(s))
}

fn starts(re: &'static qlib::re::StaticRe, s: &str) -> Option<usize> {
    re.get()?.match_start(s).map(|m| m.end())
}

/// First match anchored at the start: spans of the groups.
fn groups(re: &'static qlib::re::StaticRe, s: &str) -> Option<Vec<Option<(usize, usize)>>> {
    let m = re.get()?.match_start(s)?;
    Some((0..=m.groups_len()).map(|k| m.group_span(k)).collect())
}

fn cut(s: &str, span: Option<(usize, usize)>) -> &str {
    span.map_or("", |(a, b)| sl(s, a, b))
}

/// `[A-Z][A-Z0-9_]+`
fn all_caps(s: &str) -> bool {
    s.len() > 1
        && s.starts_with(|c: char| c.is_ascii_uppercase())
        && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

/// Index of the bracket that closes the one at `i`.
fn match_close(s: &str, i: usize, open: u8, close: u8) -> Option<usize> {
    let mut depth = 0usize;
    for (j, b) in s.bytes().enumerate().skip(i) {
        if b == open {
            depth += 1;
        } else if b == close {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(j);
            }
        }
    }
    None
}

/// `s` ends with `>`: index of its `<`.
fn open_angle(s: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (j, b) in s.bytes().enumerate().rev() {
        match b {
            b'>' => depth += 1,
            b'<' => {
                depth -= 1;
                if depth == 0 {
                    return Some(j);
                }
            }
            b';' | b'{' | b'}' => return None,
            _ => {}
        }
    }
    None
}

/// First `want` at or after `start` outside round and square brackets.
fn outside_brackets(s: &str, start: usize, want: u8) -> Option<usize> {
    let mut depth = 0i64;
    for (j, b) in s.bytes().enumerate().skip(start) {
        match b {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth -= 1,
            _ if depth == 0 && b == want => return Some(j),
            _ => {}
        }
    }
    None
}

/// First `:` that is not part of `::`.
fn single_colon(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    (0..b.len()).find(|k| {
        byte(s, *k) == Some(b':') && byte(s, k + 1) != Some(b':') && k.checked_sub(1).and_then(|p| byte(s, p)) != Some(b':')
    })
}

/// Does `s` start, after spaces, with a `:` that is not `::`?
fn starts_with_colon(s: &str) -> bool {
    lstrip(s).strip_prefix(':').is_some_and(|r| !r.starts_with(':'))
}

/// The part of the text after `)` that belongs to the signature: up to an initializer list or `where`.
fn before_init(rem: &str) -> &str {
    let w = WHERE.get().and_then(|r| r.search(rem)).map(|m| m.start());
    let end = [single_colon(rem), w].into_iter().flatten().min().unwrap_or(rem.len());
    sl(rem, 0, end)
}

fn after_scope(name: &str) -> &str {
    name.rfind("::").map_or(name, |k| from(name, k + 2))
}

struct Head {
    name: String,
    name_at: usize,
    open: usize,
    close: usize,
}

/// The head of a function inside `s[start..]`.
fn find_func(s: &str, start: usize, js: bool) -> Option<Head> {
    let mut i = start;
    while let Some(b) = byte(s, i) {
        match b {
            b'(' => {
                let pre = sl(s, start, i);
                let word = rstrip(pre);
                if let Some(head) = word.strip_suffix("operator")
                    && !head.chars().last().is_some_and(is_word)
                    && lstrip(from(s, i + 1)).starts_with(')')
                {
                    i = match_close(s, i, b'(', b')')? + 1;
                    continue;
                }
                let op = if pre.contains("operator") { OPERATOR_TAIL.get().and_then(|r| r.search(pre)) } else { None };
                let (name, name_at) = if let Some(m) = op {
                    let (a, b) = m.group_span(1)?;
                    (sl(pre, a, b), start + a)
                } else {
                    let mut core = word;
                    if core.ends_with('>') {
                        core = rstrip(sl(core, 0, open_angle(core)?));
                    }
                    let (a, b) = NAME_TAIL.get()?.search(core)?.group_span(1)?;
                    let name = sl(core, a, b);
                    let last = after_scope(name).replace('~', "");
                    let last = strip(&last);
                    if SKIP_CALLS.contains(&last) || last == "Q_INVOKABLE" {
                        i = match_close(s, i, b'(', b')')? + 1;
                        continue;
                    }
                    if NON_FUNCTIONS.contains(&last) {
                        return None;
                    }
                    (name, start + a)
                };
                let close = match_close(s, i, b'(', b')')?;
                let name = if name.contains("operator") {
                    strip(&one_space(name)).to_owned()
                } else {
                    name.chars().filter(|c| !qlib::text::is_space(*c)).collect()
                };
                return Some(Head { name, name_at, open: i, close });
            }
            b'=' if !js => {
                let next = byte(s, i + 1);
                let prev = i.checked_sub(1).and_then(|p| byte(s, p));
                if next.is_some_and(|n| !b"=>".contains(&n))
                    && prev.is_some_and(|p| !b"=!<>+-*/%&|^".contains(&p))
                    && !rstrip(sl(s, start, i)).ends_with("operator")
                {
                    return None;
                }
            }
            b'{' | b';' => return None,
            _ => {}
        }
        i += 1;
    }
    None
}

/// `(start of the code, begin)`: the first skips macros, attributes and `template<…>`, the second macros only.
fn strip_prefix(s: &str, lang: Lang) -> (usize, usize) {
    let mut i = 0;
    let mut begin = None;
    let n = s.len();
    loop {
        while byte(s, i).is_some_and(|b| b" \t\r\n".contains(&b)) {
            i += 1;
        }
        if i >= n {
            return (n, begin.unwrap_or(n));
        }
        let rest = from(s, i);
        if lang == Lang::Cpp {
            if let Some(e) = starts(&QT_MACRO, rest) {
                let mut j = i + e;
                if byte(s, j) == Some(b'(') {
                    let Some(c) = match_close(s, j, b'(', b')') else { return (i, begin.unwrap_or(i)) };
                    j = c + 1;
                }
                if !strip(from(s, j)).is_empty() {
                    i = j;
                    continue;
                }
            }
            if let Some(e) = starts(&ALLCAPS_CALL, rest)
                && let Some(c) = match_close(s, i + e - 1, b'(', b')')
                && lstrip(from(s, c + 1)).starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '~'))
            {
                i = c + 1;
                continue;
            }
        }
        let first = *begin.get_or_insert(i);
        match lang {
            Lang::Cpp if rest.starts_with("[[") => match rest.find("]]") {
                Some(c) => i += c + 2,
                None => return (i, first),
            },
            Lang::Cpp if starts(&TEMPLATE, rest).is_some() => {
                let mut depth = 0i64;
                let mut end = n;
                for (j, b) in s.bytes().enumerate().skip(i) {
                    match b {
                        b'<' => depth += 1,
                        b'>' => {
                            depth -= 1;
                            if depth == 0 {
                                end = j;
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                i = end + 1;
            }
            Lang::Cpp if starts(&EXTERN_C, rest).is_some() => return (i, first),
            Lang::Cpp if let Some(e) = starts(&ATTRIBUTE, rest) => {
                i = match_close(s, i + e - 1, b'(', b')').map_or(n, |c| c + 1);
            }
            Lang::Cs if rest.starts_with('[') => match match_close(s, i, b'[', b']') {
                Some(c) => i = c + 1,
                None => return (i, first),
            },
            Lang::Js if rest.starts_with('@') => {
                let mut j = i + starts(&JS_DECORATOR, rest).unwrap_or(1);
                if byte(s, j) == Some(b'(') {
                    j = match_close(s, j, b'(', b')').map_or(n, |c| c + 1);
                }
                i = j;
            }
            _ => return (i, first),
        }
    }
}

/// The name in what follows `class`, `enum`, `namespace`, …
fn type_name<'a>(keyword: &str, tail: &'a str) -> Option<&'a str> {
    let mut t = tail;
    if matches!(keyword, "enum" | "record")
        && let Some(e) = starts(&ENUM_CLASS, t)
    {
        t = from(t, e);
    }
    let word = TYPE_CUT.get()?.search(t).map(|m| m.start());
    let end = [single_colon(t), word].into_iter().flatten().min().unwrap_or(t.len());
    let mut names = TYPE_TOKEN.get()?.findall(sl(t, 0, end));
    names.retain(|x| !["final", "sealed", "abstract", "alignas"].contains(x));
    if names.len() > 1 {
        // an export macro in front of the name
        let plain: Vec<&str> = names.iter().copied().filter(|x| !all_caps(x)).collect();
        if !plain.is_empty() {
            names = plain;
        }
    }
    names.last().copied()
}

/// Are these call arguments and no parameters? Tells `Type name(1, "x");` from a declaration.
fn looks_like_args(params: &str) -> bool {
    if params.is_empty() || params == "void" {
        return false;
    }
    let mut depth = 0i64;
    let mut parts = vec![String::new()];
    for c in params.chars() {
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(p) = parts.last_mut() {
            p.push(c);
        }
    }
    parts.iter().any(|p| is(&LITERAL_ARG, &super::empty_literals(strip(p))))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    File,
    Namespace,
    Class,
    Other,
}

/// An open brace. `opaque`: a body that is not read, only its braces are counted.
struct Frame {
    opaque: bool,
    sym: Option<usize>,
    qual: Vec<String>,
    class: Option<String>,
    kind: FrameKind,
    depth: usize,
}

struct Scanner {
    lang: Lang,
    syms: Vec<Sym>,
    partial: bool,
    lines: Vec<String>,
    stack: Vec<Frame>,
    /// The text since the last statement, and the line of each of its bytes.
    head: String,
    head_lines: Vec<usize>,
    paren: usize,
    /// Open braces inside the header (an initializer, an object literal), and where the first one stood.
    braces: usize,
    head_cut: Option<usize>,
}

/// Blank the preprocessor lines; keep the first live branch of `#if` / `#elif` / `#else`; record `#define` (C, C++).
fn preprocess(lines: &mut [String], lang: Lang, syms: &mut Vec<Sym>) {
    let mut stack: Vec<(bool, bool)> = Vec::new(); // (live, a branch was taken)
    let mut i = 0;
    while let Some(line) = lines.get(i) {
        if !lstrip(line).starts_with('#') {
            if !stack.iter().all(|s| s.0)
                && let Some(l) = lines.get_mut(i)
            {
                l.clear();
            }
            i += 1;
            continue;
        }
        let mut j = i;
        while j + 1 < lines.len() && lines.get(j).is_some_and(|l| rstrip(l).ends_with('\\')) {
            j += 1;
        }
        let word = groups(&DIRECTIVE, line).map_or("", |g| cut(line, g.get(1).copied().flatten()));
        match word {
            "if" | "ifdef" | "ifndef" => {
                let live = !is(&IF_ZERO, line);
                stack.push((live, live));
            }
            "elif" | "else" => {
                if let Some(s) = stack.last_mut() {
                    *s = (!s.1, true);
                }
            }
            "endif" => {
                stack.pop();
            }
            "define" if lang == Lang::Cpp && stack.iter().all(|s| s.0) => {
                if let Some(g) = groups(&DEFINE, line) {
                    let name = cut(line, g.get(1).copied().flatten());
                    let args = clean_sig(cut(line, g.get(2).copied().flatten()));
                    syms.push(Sym::new(name, "macro", i + 1, i + 1, j + 1, format!("#define {name}{args}")));
                }
            }
            _ => {}
        }
        for l in lines.iter_mut().take(j + 1).skip(i) {
            l.clear();
        }
        i = j + 1;
    }
}

/// The symbols, and true when braces did not match. `None`: nested too deep.
pub fn symbols(text: &str, lang: Lang) -> Option<(Vec<Sym>, bool)> {
    let blanked = match lang {
        Lang::Cpp => blank::cpp(text),
        Lang::Cs => blank::cs(text),
        _ => blank::js(text)?,
    };
    let mut lines: Vec<String> = blanked.split('\n').map(str::to_owned).collect();
    let mut syms = Vec::new();
    if lang != Lang::Js {
        preprocess(&mut lines, lang, &mut syms);
    }
    let file =
        Frame { opaque: false, sym: None, qual: Vec::new(), class: None, kind: FrameKind::File, depth: 0 };
    let mut s = Scanner {
        lang,
        syms,
        partial: false,
        lines,
        stack: vec![file],
        head: String::new(),
        head_lines: Vec::new(),
        paren: 0,
        braces: 0,
        head_cut: None,
    };
    s.run();
    Some((s.syms, s.partial))
}

impl Scanner {
    fn reset(&mut self) {
        self.head.clear();
        self.head_lines.clear();
        self.paren = 0;
        self.braces = 0;
        self.head_cut = None;
    }

    fn take(&mut self, c: char, line: usize) {
        self.head.push(c);
        self.head_lines.resize(self.head.len(), line);
    }

    /// Line of a byte of the header.
    fn line_at(&self, pos: usize) -> usize {
        self.head_lines.get(pos).or(self.head_lines.last()).copied().unwrap_or(0)
    }

    /// Line of the place where `name` stands in the header `s` after `st`.
    fn line_of(&self, s: &str, st: usize, name: &str) -> usize {
        match from(s, st).find(name) {
            Some(k) => self.line_at(st + k),
            None => self.line_at(st.saturating_sub(1)),
        }
    }

    fn at_file(&self) -> bool {
        self.stack.len() <= 1
    }

    fn run(&mut self) {
        let text: Vec<char> = self.lines.join("\n").chars().collect();
        let js = self.lang == Lang::Js;
        let mut line = 1;
        let mut i = 0;
        while let Some(c) = text.get(i).copied() {
            i += 1;
            if let Some(top) = self.stack.last_mut().filter(|t| t.opaque) {
                match c {
                    '{' => top.depth += 1,
                    '}' => {
                        top.depth -= 1;
                        if top.depth == 0 {
                            self.close(line);
                            self.reset();
                        }
                    }
                    '\n' => {
                        line += 1;
                        if js {
                            self.js_newline(line);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            match c {
                '\n' => {
                    line += 1;
                    if !(js && self.js_newline(line)) {
                        self.take(' ', line);
                    }
                    continue;
                }
                '(' | '[' => self.paren += 1,
                ')' | ']' => self.paren = self.paren.saturating_sub(1),
                '{' if self.paren > 0 || self.braces > 0 => self.braces += 1,
                '{' => {
                    let head = std::mem::take(&mut self.head);
                    let more = self.on_open(&head, line);
                    self.head = head;
                    if !more {
                        self.reset();
                        continue;
                    }
                    self.head_cut = Some(self.head.len());
                    self.braces = 1;
                }
                '}' if self.braces > 0 => self.braces -= 1,
                '}' => {
                    if self.at_file() {
                        self.partial = true;
                    } else {
                        self.close(line);
                    }
                    self.reset();
                    continue;
                }
                ';' if self.paren == 0 && self.braces == 0 => {
                    self.statement(line);
                    self.reset();
                    continue;
                }
                ':' if self.lang == Lang::Cpp
                    && self.paren == 0
                    && self.braces == 0
                    && text.get(i) != Some(&':')
                    && i.checked_sub(2).and_then(|k| text.get(k)) != Some(&':') =>
                {
                    let (st, _) = strip_prefix(&self.head, Lang::Cpp);
                    if is(&ACCESS, strip(from(&self.head, st))) {
                        self.reset();
                        continue;
                    }
                }
                _ => {}
            }
            self.take(c, line);
        }
        let last = self.lines.len();
        if js && !strip(&self.head).is_empty() {
            self.statement(last);
        }
        while !self.at_file() {
            self.partial = true;
            self.close(last);
        }
    }

    /// JS: start again at a declaration in column 0; end a statement that has no `;`. True when the header was used.
    fn js_newline(&mut self, line: usize) -> bool {
        let next = self.lines.get(line - 1).cloned().unwrap_or_default();
        let blank = strip(&self.head).is_empty();
        if is(&JS_COL0, &next) && (!self.at_file() || self.paren > 0 || self.braces > 0) {
            self.partial = true;
            if !blank && self.at_file() {
                self.statement(line - 1);
            }
            while !self.at_file() {
                self.close(line - 1);
            }
            self.reset();
            return true;
        }
        let Some(top) = self.stack.last().filter(|t| !t.opaque) else { return false };
        if blank || self.paren > 0 || self.braces > 0 {
            return false;
        }
        let class = top.kind == FrameKind::Class;
        let col0 = top.kind == FrameKind::File
            && next.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '_' | '$' | '@'));
        if !(col0 || is(&JS_NEW_STMT, &next) || (class && (is(&JS_MEMBER_START, &next) || next.starts_with('}')))) {
            return false;
        }
        let prev = rstrip(&self.head);
        if prev.ends_with([',', '(', '=', '+', '-', '*', '/', '&', '|', '?', ':', '.', '<', '[']) || prev.ends_with("=>") {
            return false;
        }
        self.statement(line - 1);
        self.reset();
        true
    }

    fn push(&mut self, opaque: bool, sym: Option<usize>, add: Vec<String>, class: Option<&str>, kind: FrameKind) {
        let (mut qual, mut outer) = (Vec::new(), None);
        if let Some(top) = self.stack.last() {
            qual.clone_from(&top.qual);
            outer.clone_from(&top.class);
        }
        qual.extend(add);
        let class = match class {
            Some(c) => Some(c.to_owned()),
            None if !opaque && kind == FrameKind::Namespace => outer,
            None => None,
        };
        self.stack.push(Frame { opaque, sym, qual, class, kind, depth: 1 });
    }

    /// A body that is not read; `sym` gets its last line.
    fn push_body(&mut self, sym: Option<usize>) {
        self.push(true, sym, Vec::new(), None, FrameKind::Other);
    }

    fn close(&mut self, line: usize) {
        if let Some(k) = self.stack.pop().and_then(|f| f.sym)
            && let Some(s) = self.syms.get_mut(k)
        {
            s.end = line;
        }
    }

    fn add(&mut self, name: &str, kind: &'static str, line: usize, begin: usize, end: usize, sig: String) -> usize {
        self.syms.push(Sym::new(name, kind, line, begin, end, sig));
        self.syms.len() - 1
    }

    fn qualified(&self, name: &str) -> String {
        let sep = if matches!(self.lang, Lang::Cs | Lang::Js) { "." } else { "::" };
        let mut out = String::new();
        for q in self.stack.last().map_or(&[][..], |t| t.qual.as_slice()) {
            out.push_str(q);
            out.push_str(sep);
        }
        out + name
    }

    fn top_class(&self) -> Option<&str> {
        self.stack.last().and_then(|t| t.class.as_deref())
    }

    fn top_kind(&self) -> FrameKind {
        self.stack.last().map_or(FrameKind::File, |t| t.kind)
    }

    fn remainder_ok(&self, rem: &str) -> bool {
        is(if self.lang == Lang::Cpp { &CPP_REM } else { &CS_REM }, strip(rem))
    }

    /// `{` outside a header: open a frame. True = the brace belongs to the header, read on.
    fn on_open(&mut self, s: &str, line: usize) -> bool {
        let lang = self.lang;
        let (st, bg) = strip_prefix(s, lang);
        let body = from(s, st);
        if strip(body).is_empty() {
            self.push_body(None);
            return false;
        }
        let begin = self.line_at(bg);
        if (lang == Lang::Cpp && starts(&EXTERN_BLOCK, body).is_some()) || (lang == Lang::Js && is(&JS_GLOBAL, strip(body))) {
            self.push(false, None, Vec::new(), None, FrameKind::Namespace);
            return false;
        }
        if self.open_type(s, st, line, begin) {
            return false;
        }
        if lang == Lang::Js {
            return self.js_open(st, body, line, begin);
        }
        if let Some(f) = find_func(s, st, false) {
            let rem = from(s, f.close + 1);
            if self.remainder_ok(rem) && self.func_ok(&f.name, strip(sl(s, st, f.name_at))) {
                // a constructor whose initializer list has `member{…}`: the header goes on
                if lang == Lang::Cpp && starts_with_colon(rem) && rstrip(rem).ends_with(|c: char| c == '>' || is_word(c)) {
                    return true;
                }
                let sig = clean_sig(&format!("{} {}", sl(s, st, f.close + 1), before_init(rem)));
                self.open_func(&f, line, begin, sig);
                return false;
            }
        }
        if lang == Lang::Cs
            && self.top_kind() == FrameKind::Class
            && !body.contains(['(', '='])
            && let Some(g) = groups(&CS_PROPERTY, body)
        {
            let name = g.get(1).copied().flatten();
            let at = self.line_at(st + name.map_or(0, |x| x.0));
            let sym = self.add(&self.qualified(cut(body, name)), "property", at, begin, line, clean_sig(body));
            self.push_body(Some(sym));
            return false;
        }
        // a constructor whose initializer list is complete: this is the brace of its body
        if lang == Lang::Cpp
            && let Some(end) = INIT_LIST
                .get()
                .and_then(|r| r.find_iter(s).iter().map(|m| m.end()).find(|e| byte(s, *e) != Some(b':')))
        {
            let head = format!("{} ", sl(s, 0, end - 1));
            if let Some(f) = find_func(&head, st, false)
                && self.func_ok(&f.name, strip(sl(s, st, f.name_at)))
            {
                self.open_func(&f, line, begin, clean_sig(sl(s, st, f.close + 1)));
                return false;
            }
        }
        self.push_body(None);
        false
    }

    fn open_func(&mut self, f: &Head, line: usize, begin: usize, sig: String) {
        let kind = self.func_kind(&f.name);
        let sym = self.add(&self.qualified(&f.name), kind, self.line_at(f.name_at), begin, line, sig);
        self.push_body(Some(sym));
    }

    /// `class`, `enum`, `namespace`, …: true when the header is one of them.
    fn open_type(&mut self, s: &str, st: usize, line: usize, begin: usize) -> bool {
        let body = from(s, st);
        let Some(g) = groups(&TYPE_HEAD, body) else { return false };
        let keyword = cut(body, g.get(1).copied().flatten());
        let tail_at = g.get(2).copied().flatten().map_or(0, |x| x.0);
        let tail = from(body, tail_at);
        let scope = matches!(keyword, "namespace" | "module");
        if !scope && keyword != "record" && tail.contains('(') {
            return false;
        }
        if self.lang == Lang::Js && keyword == "module" && starts(&JS_MODULE_NAME, tail).is_none() {
            return false;
        }
        let name = type_name(keyword, tail);
        if scope {
            let Some(name) = name else {
                self.push(false, None, Vec::new(), None, FrameKind::Namespace);
                return true;
            };
            let parts: Vec<String> = name.split("::").flat_map(|p| p.split('.')).map(str::to_owned).collect();
            let at = self.line_of(s, st + tail_at, parts.first().map_or("", String::as_str));
            let sym = self.add(&self.qualified(name), "namespace", at, begin, line, clean_sig(&format!("{keyword} {name}")));
            self.push(false, Some(sym), parts, None, FrameKind::Namespace);
            return true;
        }
        let Some(name) = name else {
            self.push(keyword == "enum", None, Vec::new(), None, FrameKind::Class);
            return true;
        };
        let at = self.line_at(st + tail_at + tail.find(name).unwrap_or(0));
        let head = if body.contains('{') {
            // Python cut at the brace, or one character before the end when every brace is inside brackets
            outside_brackets(body, 0, b'{').map_or_else(|| slice(body, 0, Some(-1)), |k| sl(body, 0, k))
        } else {
            body
        };
        let kind = ["class", "struct", "union", "interface", "enum", "record"].into_iter().find(|k| *k == keyword).unwrap_or("class");
        let sym = self.add(&self.qualified(name), kind, at, begin, line, clean_sig(head));
        if keyword == "enum" {
            self.push_body(Some(sym));
        } else {
            self.push(false, Some(sym), vec![name.to_owned()], Some(name), FrameKind::Class);
        }
        true
    }

    fn func_ok(&self, name: &str, prefix: &str) -> bool {
        const PLAIN: [&str; 11] = [
            "", "explicit", "virtual", "inline", "constexpr", "static", "public", "private", "protected", "internal",
            "explicit constexpr",
        ];
        let last = after_scope(name);
        if is(&NO_FUNCTION, prefix) || prefix.contains('=') {
            return false;
        }
        if PLAIN.contains(&prefix) || prefix == "Q_INVOKABLE" {
            if self.lang == Lang::Cs {
                return Some(last) == self.top_class() || !prefix.is_empty() || name.contains('~');
            }
            if name.contains("::") {
                let parts: Vec<String> = name.split("::").map(|p| p.replace('~', "")).collect();
                let same = parts.last() == parts.len().checked_sub(2).and_then(|k| parts.get(k));
                return name.contains('~') || same || !prefix.is_empty();
            }
            if self.top_class().is_some_and(|c| !c.is_empty() && last.replace('~', "") == c) {
                return true;
            }
            return !prefix.is_empty() && !all_caps(last);
        }
        !(all_caps(last) && qlib::text::split_ws(prefix).into_iter().all(all_caps))
    }

    fn func_kind(&self, name: &str) -> &'static str {
        let parts: Vec<&str> = name.split("::").flat_map(|p| p.split('.')).collect();
        let last = parts.last().copied().unwrap_or("");
        let class = if parts.len() > 1 { parts.get(parts.len() - 2).copied() } else { self.top_class() };
        if last.starts_with('~') {
            "dtor"
        } else if class.is_some_and(|c| !c.is_empty() && c == last) {
            "ctor"
        } else if parts.len() > 1 || self.top_class().is_some_and(|c| !c.is_empty()) {
            "method"
        } else {
            "func"
        }
    }

    /// The header is a whole statement that ends on `line`.
    fn statement(&mut self, line: usize) {
        let head = std::mem::take(&mut self.head);
        if self.lang == Lang::Js {
            self.js_statement(&head, line);
        } else {
            self.c_statement(&head, line);
        }
        self.head = head;
    }

    fn c_statement(&mut self, s: &str, line: usize) {
        let lang = self.lang;
        let (st, bg) = strip_prefix(s, lang);
        let body = strip(from(s, st));
        if body.is_empty() {
            return;
        }
        let begin = self.line_at(bg);
        if lang == Lang::Cs
            && let Some(g) = groups(&CS_NAMESPACE, body)
        {
            let name = cut(body, g.get(1).copied().flatten());
            if let Some(top) = self.stack.last_mut() {
                top.qual.extend(name.split('.').map(str::to_owned));
            }
            self.add(name, "namespace", self.line_at(st), begin, self.lines.len(), format!("namespace {name}"));
            return;
        }
        if is(&SKIP_STATEMENT, body) {
            return;
        }
        if let Some(g) = groups(&USING_ALIAS, body) {
            let name = cut(body, g.get(1).copied().flatten());
            let sig = clean_sig(body.split('=').next().unwrap_or(""));
            self.add(&self.qualified(name), "type", self.line_of(s, st, name), begin, line, sig);
            return;
        }
        if body.starts_with("typedef") {
            let hit = [&TYPEDEF_FUNCTION, &TYPEDEF_NAME].into_iter().find_map(|r| r.get()?.search(body)?.group(1));
            if let Some(name) = hit {
                self.add(&self.qualified(name), "type", self.line_of(s, st, name), begin, line, clean_sig(&format!("typedef … {name}")));
            }
            return;
        }
        let arrow = if lang == Lang::Cs { outside_brackets(s, st, b'=').filter(|a| from(s, *a).starts_with("=>")) } else { None };
        let work = arrow.map_or(s, |a| sl(s, 0, a));
        if let Some(f) = find_func(&format!("{work} "), st, false) {
            let rem = from(work, f.close + 1);
            let prefix = strip(sl(s, st, f.name_at));
            if self.remainder_ok(rem) && self.func_ok(&f.name, prefix) {
                let params = strip(sl(s, f.open + 1, f.close));
                let class = self.top_class().is_some_and(|c| !c.is_empty());
                if arrow.is_none() && !prefix.is_empty() && (class || !f.name.contains("::")) && looks_like_args(params) {
                    return; // a variable with constructor arguments
                }
                let kind = if lang == Lang::Cs && is(&DELEGATE, prefix) {
                    "delegate"
                } else if arrow.is_some() {
                    self.func_kind(&f.name)
                } else {
                    "decl"
                };
                let sig = clean_sig(&format!("{} {}", sl(s, st, f.close + 1), before_init(rem)));
                self.add(&self.qualified(&f.name), kind, self.line_at(f.name_at), begin, line, sig);
                return;
            }
        }
        if let Some(a) = arrow.filter(|_| self.top_kind() == FrameKind::Class) {
            let head = sl(s, st, a);
            if let Some(g) = groups(&CS_PROPERTY, strip(head)) {
                let name = cut(strip(head), g.get(1).copied().flatten());
                self.add(&self.qualified(name), "property", self.line_of(s, st, name), begin, line, clean_sig(head));
            }
        }
    }

    // ---- TypeScript, JavaScript

    fn js_open(&mut self, st: usize, body: &str, line: usize, begin: usize) -> bool {
        let mut b = strip(body);
        b = from(b, starts(&JS_EXPORT, b).unwrap_or(0));
        if let Some(g) = groups(&JS_FUNC, b) {
            let sym = g.get(1).copied().flatten().map(|x| {
                let name = cut(b, Some(x));
                let at = self.js_line(st, body, name);
                self.add(&self.qualified(name), "func", at, begin, line, clean_sig(b))
            });
            self.push_body(sym);
            return false;
        }
        let arrow = rstrip(b).ends_with("=>");
        if outside_brackets(b, 0, b'=').is_some() && !arrow {
            return true;
        }
        if self.top_kind() == FrameKind::Class
            && let Some(g) = groups(&JS_MEMBER, b)
            && let Some((a, z)) = g.get(3).copied().flatten()
        {
            let name = sl(b, a, z);
            let close = from(b, z).find('(').and_then(|k| match_close(b, z + k, b'(', b')'));
            if !NON_FUNCTIONS.contains(&name) && close.is_some_and(|c| is(&JS_REM, strip(from(b, c + 1)))) {
                let accessor = g.get(2).copied().flatten().is_some();
                let kind = if name == "constructor" { "ctor" } else if accessor { "property" } else { "method" };
                let at = self.js_line(st, body, name);
                let sym = self.add(&self.qualified(name), kind, at, begin, line, clean_sig(b));
                self.push_body(Some(sym));
                return false;
            }
        }
        if arrow {
            return true;
        }
        self.push_body(None);
        false
    }

    fn js_line(&self, st: usize, body: &str, name: &str) -> usize {
        self.line_at(st + body.find(name).unwrap_or(0))
    }

    fn js_statement(&mut self, s: &str, line: usize) {
        let head = self.head_cut.map_or(s, |c| sl(s, 0, c));
        let (st, bg) = strip_prefix(s, Lang::Js);
        let code = from(head, st);
        let b = strip(code);
        if b.is_empty() {
            return;
        }
        let begin = self.line_at(bg);
        let line = line.min(self.line_at(rstrip(s).len().saturating_sub(1)));
        let at = st + code.len() - lstrip(code).len();
        let group = |g: &[Option<(usize, usize)>], k: usize| g.get(k).copied().flatten().unwrap_or((0, 0));
        let arrow = |text: &str| starts(&JS_ARROW_RHS, text);
        match self.top_kind() {
            FrameKind::File | FrameKind::Namespace => {
                if let Some(g) = groups(&JS_TYPE, b) {
                    let x = group(&g, 1);
                    let sig = clean_sig(b.split('=').next().unwrap_or(""));
                    self.add(&self.qualified(cut(b, Some(x))), "type", self.line_at(at + x.0), begin, line, sig);
                } else if let Some(g) = groups(&JS_DECL_FN, b) {
                    let x = group(&g, 1);
                    self.add(&self.qualified(cut(b, Some(x))), "decl", self.line_at(at + x.0), begin, line, clean_sig(b));
                } else if let Some(g) = groups(&JS_VAR, b) {
                    let (x, end) = (group(&g, 1), group(&g, 0).1);
                    let (left, right) = (sl(b, 0, end), from(b, end));
                    let (kind, sig) = match arrow(right) {
                        Some(e) => ("func", format!("{left} {}", sl(right, 0, e))),
                        None => ("const", left.trim_end_matches('=').to_owned()),
                    };
                    self.add(&self.qualified(cut(b, Some(x))), kind, self.line_at(at + x.0), begin, line, clean_sig(&sig));
                } else {
                    self.js_other(b, at, begin, line);
                }
            }
            FrameKind::Class => {
                if let Some(g) = groups(&JS_PROP_ARROW, b) {
                    let (x, end) = (group(&g, 2), group(&g, 3).1);
                    let right = from(b, end);
                    if let Some(e) = arrow(right) {
                        let sig = clean_sig(&format!("{} {}", sl(b, 0, end), sl(right, 0, e)));
                        self.add(&self.qualified(cut(b, Some(x))), "method", self.line_at(at + x.0), begin, line, sig);
                        return;
                    }
                }
                if let Some(g) = groups(&JS_ABSTRACT, b) {
                    let x = group(&g, 2);
                    let name = cut(b, Some(x));
                    if !NON_FUNCTIONS.contains(&name) {
                        self.add(&self.qualified(name), "decl", self.line_at(at + x.0), begin, line, clean_sig(b));
                    }
                }
            }
            FrameKind::Other => {}
        }
    }

    /// `a.b = function`, `export default …`.
    fn js_other(&mut self, b: &str, at: usize, begin: usize, line: usize) {
        if let Some(g) = groups(&JS_ASSIGN_FN, b)
            && let (Some(all), Some(x)) = (g.first().copied().flatten(), g.get(1).copied().flatten())
            && byte(b, all.1) != Some(b'=')
        {
            let end = b.len() - lstrip(from(b, all.1)).len();
            let right = from(b, end);
            if let Some(e) = starts(&JS_ARROW_RHS, right) {
                let sig = clean_sig(&format!("{} {}", sl(b, 0, end), sl(right, 0, e)));
                self.add(&self.qualified(cut(b, Some(x))), "func", self.line_at(at + x.0), begin, line, sig);
                return;
            }
        }
        if is(&JS_DEFAULT, b) {
            let sig = slice(b, 0, Some(120)).split('{').next().unwrap_or("");
            self.add(&self.qualified("default"), "const", self.line_at(at), begin, line, clean_sig(sig));
        }
    }
}
