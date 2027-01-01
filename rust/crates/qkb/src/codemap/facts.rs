//! Imports and routes of a source file, for the worksheet only. Static candidates, like the symbols.

use super::{Facts, Lang, golang, objects, python, rustlang};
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
// `.route("/x", get(…))` of axum, `#[get("/x")]` of actix-web and Rocket
re_static!(pub RS_ROUTE, r#"\.route\(\s*"([^"\n]+)"\s*,\s*(?:\w+::)*(get|post|put|delete|patch|any)\("#);
re_static!(pub RS_ROUTE_ATTRIBUTE, r#"#\[\s*(?:\w+::)*(get|post|put|delete|patch)\(\s*"([^"\n]+)""#);
// `r.Get("/x", …)`, `r.GET("/x", …)`, and `mux.HandleFunc("GET /x", …)`
re_static!(pub GO_ROUTE, r#"\.(Get|Post|Put|Delete|Patch|GET|POST|PUT|DELETE|PATCH|Any)\(\s*"(/[^"\n]*)""#);
re_static!(pub GO_HANDLE, r#"\.Handle(?:Func)?\(\s*"(?:([A-Z]+) )?([^"\n ]+)""#);
// Spring's `@GetMapping("/x")`, Laravel's `Route::get('/x', …)`
re_static!(pub JVM_ROUTE, r#"@(Get|Post|Put|Delete|Patch|Request)Mapping\(\s*(?:(?:value|path)\s*=\s*)?[{\[]?\s*"([^"\n]*)""#);
re_static!(pub PHP_ROUTE, r#"\bRoute::(get|post|put|delete|patch|any)\(\s*['"]([^'"\n]+)['"]"#);
re_static!(pub PS_IMPORT, r#"^[ \t]*(?:Import-Module|using[ \t]+module)[ \t]+['"]?([\w.\\/:-]+)"#, I | M);

/// The first group that took part, of every match.
fn names(re: &'static StaticRe, text: &str, out: &mut BTreeSet<String>) {
    let Some(r) = re.get() else { return };
    out.extend(r.find_iter(text).iter().filter_map(|m| m.group(1).or_else(|| m.group(2))).map(str::to_owned));
}

/// `GET /path` of every match; `(method, path)` = the numbers of the groups. No method: any.
fn routes(re: &'static StaticRe, (method, path): (usize, usize), text: &str, out: &mut BTreeSet<String>) {
    let Some(r) = re.get() else { return };
    let verb = |m: &Match<'_>| m.group(method).map_or_else(|| "ANY".to_owned(), str::to_uppercase);
    out.extend(r.find_iter(text).iter().map(|m| format!("{} {}", verb(m), m.group_str(path))));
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
            routes(&JS_ROUTE, (1, 2), text, &mut f.routes);
        }
        Lang::Rust => {
            f.imports = rustlang::imports(text);
            routes(&RS_ROUTE, (2, 1), text, &mut f.routes);
            routes(&RS_ROUTE_ATTRIBUTE, (1, 2), text, &mut f.routes);
        }
        Lang::Go => {
            f.imports = golang::imports(text);
            routes(&GO_ROUTE, (1, 2), text, &mut f.routes);
            routes(&GO_HANDLE, (1, 2), text, &mut f.routes);
        }
        Lang::Cs => names(&CS_USING, text, &mut f.imports),
        Lang::Java | Lang::Kt | Lang::Php => {
            let whole = |i: &super::calls::Import| if i.module.is_empty() { i.name.clone() } else { format!("{}.{}", i.module, i.name) };
            f.imports = objects::scan(text, lang).imports.iter().filter(|i| !i.name.is_empty()).map(whole).collect();
            routes(if lang == Lang::Php { &PHP_ROUTE } else { &JVM_ROUTE }, (1, 2), text, &mut f.routes);
        }
        Lang::Ps1 => names(&PS_IMPORT, text, &mut f.imports),
    }
    f
}
