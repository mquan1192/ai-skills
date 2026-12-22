//! Port of plugins/q-kb/engine/scripts/parser_python.py @6eed7dbc983e (RS-09).
//!
//! Python parser, coverage FULL for definitions and imports; calls are not extracted. `ast` is replaced by the scanner
//! of `qlib::pyscan` (beta): a file that only the full grammar refuses is read here instead of being marked BROKEN.

use crate::parsers::{Options, Parsed, Reference, Symbol};
use crate::rx;
use qlib::pyjson::{Map, Value};
use qlib::{pyscan, text};

/// `[base.with_suffix(".py"), base / "__init__.py"]`; nothing for the root folder itself, which has no name (Python
/// raised `ValueError` there and the whole update failed).
fn candidates(base: &str, module: &str) -> Vec<String> {
    let path = rx::join(base, &module.replace('.', "/"));
    if path == "." {
        return Vec::new();
    }
    let plain = path.strip_suffix(rx::suffix(&path)).unwrap_or(&path);
    vec![format!("{plain}.py"), format!("{path}/__init__.py")]
}

pub fn parse(path: &str, source: &str, options: Options<'_>) -> Parsed {
    let mut meta = Map::new();
    let mut out = Parsed {
        language: "python",
        coverage: "FULL",
        parser: "python-ast",
        symbols: Vec::new(),
        references: Vec::new(),
        meta: Map::new(),
    };
    let Ok(tokens) = pyscan::tokens(source) else {
        meta.insert("parse_status".into(), Value::from("BROKEN"));
        return Parsed { coverage: "FILE_ONLY", meta, ..out };
    };
    meta.insert("parse_status".into(), Value::from("CURRENT"));
    meta.insert("calls".into(), Value::from("not extracted"));
    out.meta = meta;
    for d in pyscan::defs(&tokens) {
        let prefix = d.parents.join(".");
        out.symbols.push(Symbol {
            name: if prefix.is_empty() { d.name.clone() } else { format!("{prefix}.{}", d.name) },
            kind: if d.class { "ClassDef" } else if d.is_async { "AsyncFunctionDef" } else { "FunctionDef" }.to_owned(),
            start: d.line,
            end: d.end_line,
            parent: (!prefix.is_empty()).then_some(prefix),
        });
    }
    let lines = text::splitlines(source, false);
    for i in pyscan::imports(&tokens) {
        let bases: Vec<String> = if i.level > 0 {
            vec![(0..i.level).fold(path.to_owned(), |p, _| rx::parent(&p))]
        } else {
            options.source_paths.iter().map(|b| rx::slashes(b)).collect()
        };
        out.references.push(Reference {
            include: false,
            candidates: bases.iter().flat_map(|b| candidates(b, &i.module)).collect(),
            start: i.line,
            end: i.end_line,
            evidence: lines.get(i.line.saturating_sub(1)..i.end_line.min(lines.len())).unwrap_or_default().join("\n"),
            written: i.module,
        });
    }
    out
}
