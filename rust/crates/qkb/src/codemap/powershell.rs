//! Functions, filters, workflows and classes of a PowerShell file.

use super::util::byte;
use super::{Sym, blank, clean_sig};
use qlib::re::flags::I;
use qlib::re_static;

re_static!(pub HEAD, r"^\s*(function|filter|workflow|class)\s+([\w\-:.]+)\s*(\([^)]*\))?", I);

/// The symbols, and true when a body has no closing brace.
pub fn symbols(text: &str) -> (Vec<Sym>, bool) {
    let code = blank::powershell(text);
    let (mut syms, mut partial) = (Vec::new(), false);
    let Some(re) = HEAD.get() else { return (syms, partial) };
    let last = code.split('\n').count();
    let mut at = 0;
    for (k, line) in code.split('\n').enumerate() {
        let start = at;
        at += line.len() + 1;
        let Some(m) = re.match_start(line) else { continue };
        let no = k + 1;
        let end = match body_end(&code, start + m.end()) {
            Body::None => no,
            Body::Open => {
                partial = true;
                last
            }
            Body::Ends(line) => line,
        };
        let word = m.group_str(1).to_lowercase();
        let name = m.group_str(2);
        let kind = if word == "class" { "class" } else { "func" };
        syms.push(Sym::new(name, kind, no, no, end, clean_sig(&format!("{word} {name}{}", m.group_str(3)))));
    }
    (syms, partial)
}

enum Body {
    None,
    Open,
    Ends(usize),
}

/// The line of the brace that closes the first block at or after `start`.
fn body_end(code: &str, start: usize) -> Body {
    let mut depth = 0usize;
    for k in start..code.len() {
        match byte(code, k) {
            Some(b'{') => depth += 1,
            Some(b'}') if depth > 0 => {
                depth -= 1;
                if depth == 0 {
                    return Body::Ends(code.bytes().take(k).filter(|b| *b == b'\n').count() + 1);
                }
            }
            _ => {}
        }
    }
    if depth == 0 { Body::None } else { Body::Open }
}
