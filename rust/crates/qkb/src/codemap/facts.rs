//! Imports and routes of a source file, for the worksheet only. Static candidates, like the symbols.

use super::{Facts, Lang, python};
use qlib::re::flags::{I, M, S};
use qlib::re::{Match, StaticRe};
use qlib::re_static;
use std::collections::BTreeSet;

re_static!(pub COMMENT, r"/\*.*?\*/", S);
re_static!(pub INC_CPP, r#"^[ \t]*#[ \t]*(?:include|import)[ \t]*[<"]([^>"\n]+)[>"]"#, M);
re_static!(
    pub JS_IMPORT,
    r#"^\s*(?:import|export)\b[^'";]*?\bfrom\s*['"]([^'"\n]+)['"]|^\s*import\s*['"]([^'"\n]+)['"]"#,
    M
);
re_static!(pub JS_REQUIRE, r#"\brequire\(\s*['"]([^'"\n]+)['"]\s*\)"#);
re_static!(
    pub JS_ROUTE,
    r#"\b(?:app|router|server|api|routes?)\.(get|post|put|delete|patch|all)\(\s*['"`]([^'"`\n]+)['"`]"#
);
re_static!(
    pub CS_USING,
    r"^[ \t]*(?:global[ \t]+)?using[ \t]+(?:static[ \t]+)?(?:\w+[ \t]*=[ \t]*)?([\w.]+)[ \t]*;",
    M
);
re_static!(pub PS_IMPORT, r#"^[ \t]*(?:Import-Module|using[ \t]+module)[ \t]+['"]?([\w.\\/:-]+)"#, I | M);

/// The first group that took part, of every match.
fn names(re: &'static StaticRe, text: &str, out: &mut BTreeSet<String>) {
    let Some(r) = re.get() else { return };
    out.extend(r.find_iter(text).iter().filter_map(|m| m.group(1).or_else(|| m.group(2))).map(str::to_owned));
}

pub fn extract(text: &str, lang: Lang) -> Facts {
    let mut f = Facts::default();
    match lang {
        Lang::Py => return python::facts(text),
        Lang::Cpp => {
            let lines = |m: &Match<'_>| m.as_str().chars().filter(|c| *c == '\n').collect();
            if let Some(r) = COMMENT.get() {
                names(&INC_CPP, &r.sub_fn(text, 0, lines), &mut f.imports);
            }
        }
        Lang::Js => {
            names(&JS_IMPORT, text, &mut f.imports);
            names(&JS_REQUIRE, text, &mut f.imports);
            if let Some(r) = JS_ROUTE.get() {
                let route = |m: &Match<'_>| format!("{} {}", m.group_str(1).to_uppercase(), m.group_str(2));
                f.routes.extend(r.find_iter(text).iter().map(route));
            }
        }
        Lang::Cs => names(&CS_USING, text, &mut f.imports),
        Lang::Ps1 => names(&PS_IMPORT, text, &mut f.imports),
    }
    f
}
