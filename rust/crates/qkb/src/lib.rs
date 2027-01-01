//! q-kb engine and tools. Every `pub mod` line and the dispatch table are here; parts
//! add module files and never edit this file.
#![forbid(unsafe_code)]

pub mod benchmark;
pub mod brief;
pub mod chunking;
pub mod cli;
pub mod code;
pub mod codelinks;
pub mod codemap;
pub mod context;
pub mod core;
pub mod engine;
pub mod exports;
pub mod gist;
pub mod idlinks;
pub mod ingest;
pub mod kbchecks;
pub mod migrate;
pub mod notes;
pub mod ops;
pub mod overview;
pub mod packs;
pub mod parser_cpp;
pub mod parser_python;
pub mod parsers;
pub mod pending;
pub mod reports;
pub mod retrieval;
pub mod router;
pub mod rx;
pub mod scaffold;
pub mod scope;
pub mod secrets;
pub mod semantic;
pub mod sources;
pub mod textformats;
pub mod usage;
pub mod vectors;
pub mod vntext;

use qlib::err::finish;

/// Command words (group word included) -> entry. Longest match wins.
type Entry = fn(&[String]) -> Result<i32, qlib::err::QErr>;
pub const TABLE: &[(&str, Entry)] = &[
    ("kb", cli::main),
    ("kb codemap", codemap::main),
    ("kb scaffold", scaffold::main),
    ("kb scope", scope::main),
];

/// `(words, description)` for `q help`.
pub const COMMANDS: &[(&str, &str)] = &[
    ("kb", "cli"),
    ("kb codemap", "codemap"),
    ("kb scaffold", "scaffold"),
    ("kb scope", "scope"),
];

/// argv = the words after `q`, group word included. Never exits, never panics.
pub fn dispatch(argv: &[String]) -> i32 {
    match qlib::args::route(TABLE, argv) {
        Some((entry, rest)) => finish(entry(rest)),
        None => finish(Err(qlib::err::QErr::usage(format!("unknown command: q {}", argv.join(" "))))),
    }
}

#[cfg(test)]
mod tests {
    use crate::*;

    #[test]
    fn statics_compile() {
        let lists: Vec<Vec<&'static qlib::re::StaticRe>> = vec![
            brief::pages::statics().to_vec(),
            chunking::statics().to_vec(),
            codelinks::statics().to_vec(),
            codemap::calls::statics().to_vec(),
            core::statics().to_vec(),
            engine::statics().to_vec(),
            gist::statics().to_vec(),
            idlinks::statics().to_vec(),
            kbchecks::statics().to_vec(),
            notes::statics().to_vec(),
            packs::statics().to_vec(),
            parser_cpp::statics().to_vec(),
            retrieval::statics().to_vec(),
            router::statics().to_vec(),
            secrets::statics().to_vec(),
            sources::statics().to_vec(),
            textformats::statics().to_vec(),
            vectors::statics().to_vec(),
            vntext::statics().to_vec(),
        ];
        let bad = qlib::re::force_all(&lists.concat());
        assert!(bad.is_empty(), "{bad:?}");
    }
}
