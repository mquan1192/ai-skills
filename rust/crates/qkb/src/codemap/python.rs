//! Symbols, imports and routes of a Python file.

use super::pyast::{self, Def, E, Param, Stmt};
use super::pyunparse::unparse;
use super::util::{from, sl};
use super::{Facts, Sym, clean_sig};
use qlib::re_static;
use qlib::text::{lstrip, strip};
use std::collections::BTreeSet;

re_static!(pub DEF_LINE, r"^(\s*)(?:async\s+)?(def|class)\s+([A-Za-z_]\w*)");
re_static!(pub ROUTE_NAME, r"(?:\w*_)?(route|get|post|put|delete|patch)");

/// `[A-Z][A-Z0-9_]*`: a module constant.
fn is_constant(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase()) && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn param(p: &Param) -> String {
    match &p.annotation {
        Some(a) => format!("{}: {}", p.name, unparse(a)),
        None => p.name.clone(),
    }
}

/// The signature without default values.
fn signature(d: &Def) -> String {
    let Some(p) = &d.params else {
        let bases = d.bases.iter().map(unparse).collect::<Vec<_>>().join(", ");
        return clean_sig(&if bases.is_empty() { format!("class {}", d.name) } else { format!("class {}({bases})", d.name) });
    };
    let mut parts: Vec<String> = p.args.iter().map(param).collect();
    if p.posonly > 0 {
        parts.insert(p.posonly, "/".into());
    }
    match &p.vararg {
        Some(v) => parts.push(format!("*{}", v.name)),
        None if !p.kwonly.is_empty() => parts.push("*".into()),
        None => {}
    }
    parts.extend(p.kwonly.iter().map(param));
    if let Some(k) = &p.kwarg {
        parts.push(format!("**{}", k.name));
    }
    let pre = if d.is_async { "async def" } else { "def" };
    let ret = d.returns.as_ref().map(|r| format!(" -> {}", unparse(r))).unwrap_or_default();
    clean_sig(&format!("{pre} {}({}){ret}", d.name, parts.join(", ")))
}

fn walk(body: &[Stmt], qual: &str, in_class: bool, syms: &mut Vec<Sym>) {
    for s in body {
        match s {
            Stmt::Def(d) => {
                let name = if qual.is_empty() { d.name.clone() } else { format!("{qual}.{}", d.name) };
                let class = d.params.is_none();
                let kind = match (class, in_class) {
                    (true, _) => "class",
                    (false, true) if d.name == "__init__" => "ctor",
                    (false, true) => "method",
                    (false, false) => "func",
                };
                syms.push(Sym::new(&name, kind, d.line, d.begin, d.end, signature(d)));
                walk(&d.body, &name, class, syms);
            }
            Stmt::Assign { names, line, end } if qual.is_empty() => {
                for n in names.iter().filter(|n| is_constant(n)) {
                    syms.push(Sym::new(n, "const", *line, *line, *end, n.clone()));
                }
            }
            _ => {}
        }
    }
}

/// The symbols, and true when the file is not valid Python and was read line by line.
pub fn symbols(text: &str) -> (Vec<Sym>, bool) {
    let Ok(body) = pyast::parse(text) else { return (by_line(text), true) };
    let mut syms = Vec::new();
    walk(&body, "", false, &mut syms);
    (syms, false)
}

/// `len(s.expandtabs())`.
fn expanded_len(s: &str) -> usize {
    let (mut n, mut col) = (0, 0);
    for c in s.chars() {
        let w = if c == '\t' { 8 - col % 8 } else { 1 };
        n += w;
        col = if matches!(c, '\n' | '\r') { 0 } else { col + w };
    }
    n
}

fn by_line(text: &str) -> Vec<Sym> {
    let mut syms = Vec::new();
    let Some(re) = DEF_LINE.get() else { return syms };
    let lines: Vec<&str> = text.split('\n').collect();
    let mut stack: Vec<(usize, &str, bool)> = Vec::new();
    for (k, ln) in lines.iter().enumerate() {
        let Some(m) = re.match_start(ln) else { continue };
        let no = k + 1;
        let indent = expanded_len(m.group_str(1));
        while stack.last().is_some_and(|s| s.0 >= indent) {
            stack.pop();
        }
        let mut name: String = stack.iter().map(|s| format!("{}.", s.1)).collect();
        name.push_str(m.group_str(3));
        let mut end = no;
        for (j, t) in lines.iter().enumerate().skip(no) {
            let body = lstrip(t);
            if body.is_empty() {
                continue;
            }
            let own = sl(t, 0, t.len() - body.len()).chars().count();
            if own <= indent && !body.starts_with(['#', ')', ']']) {
                break;
            }
            end = j + 1;
        }
        let class = m.group_str(2) == "class";
        let kind = if class { "class" } else if stack.last().is_some_and(|s| s.2) { "method" } else { "func" };
        syms.push(Sym::new(&name, kind, no, no, end, clean_sig(strip(ln).trim_end_matches(':'))));
        stack.push((indent, m.group(3).unwrap_or(""), class));
    }
    syms
}

fn collect(body: &[Stmt], imports: &mut BTreeSet<String>, routes: &mut BTreeSet<String>) {
    for s in body {
        match s {
            Stmt::Import(names) => imports.extend(names.iter().cloned()),
            Stmt::ImportFrom(module) => {
                imports.insert(module.clone());
            }
            Stmt::Def(d) => {
                if d.params.is_some() {
                    routes.extend(d.decorators.iter().filter_map(route));
                }
                collect(&d.body, imports, routes);
            }
            Stmt::Other(inner) => collect(inner, imports, routes),
            Stmt::Assign { .. } => {}
        }
    }
}

/// `@app.get("/x")` → `GET /x`.
fn route(e: &E) -> Option<String> {
    let E::Call { func, args, .. } = e else { return None };
    let (E::Attr(_, name) | E::Name(name)) = &**func else { return None };
    let Some(E::Str { value, .. }) = args.first() else { return None };
    ROUTE_NAME.get()?.fullmatch(&name.to_lowercase())?;
    let path: String = value.iter().map(|c| char::from_u32(*c).unwrap_or('\u{fffd}')).collect();
    let verb = name.rfind('_').map_or(name.as_str(), |k| from(name, k + 1));
    Some(format!("{} {path}", verb.to_uppercase()))
}

pub fn facts(text: &str) -> Facts {
    let (mut imports, mut routes) = (BTreeSet::new(), BTreeSet::new());
    if let Ok(body) = pyast::parse(text) {
        collect(&body, &mut imports, &mut routes);
    }
    Facts { imports, routes }
}
