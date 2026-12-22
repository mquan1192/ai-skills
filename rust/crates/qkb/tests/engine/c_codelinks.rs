//! `test_c_codelinks.py`.

use qkb::codelinks::{Aliases, CodeRef, alias_declarations, code_refs, expand_aliases, is_code_path, line_state};
use qkb::core::CODE_EXT;

fn spans(refs: &[CodeRef]) -> Vec<Option<(i64, i64)>> {
    refs.iter().map(|r| r.span).collect()
}

fn pairs(list: &[(&str, &str)]) -> Aliases {
    list.iter().map(|(a, t)| ((*a).to_owned(), (*t).to_owned())).collect()
}

/// `text` with every `/` as `\`.
fn back(text: &str) -> String {
    text.replace('/', "\\")
}

#[test]
fn suffixes_extend_core() {
    for ext in CODE_EXT.iter().chain(&[".hpp", ".hh", ".hxx", ".cc", ".cxx", ".inl", ".ui", ".qml"]) {
        assert!(is_code_path(&format!("dir/name{ext}")), "{ext}");
    }
}

#[test]
fn case_insensitive() {
    assert!(is_code_path("Dir/Main.CPP"));
    assert!(!is_code_path("notes.md"));
}

#[test]
fn plain_path() {
    assert_eq!(code_refs("see `dir/a.cpp` here"), [CodeRef { written: "dir/a.cpp".into(), span: None, column: 4 }]);
}

#[test]
fn single_line() {
    assert_eq!(code_refs("`a.h:7`")[0].span, Some((7, 7)));
}

#[test]
fn range_and_extra_spans() {
    let r = code_refs("x `a.cpp:10-12, 40-45` y");
    assert_eq!(spans(&r), [Some((10, 12)), Some((40, 45))]);
    assert!(r.iter().all(|x| x.column == 2 && x.written == "a.cpp"));
}

#[test]
fn reversed_span_skipped_others_kept() {
    assert_eq!(spans(&code_refs("`a.cpp:12-10, 20`")), [Some((20, 20))]);
}

#[test]
fn backslash_and_case() {
    let path = back("Dev/Stage.HPP");
    assert_eq!(code_refs(&format!("`{path}:3`"))[0].written, path);
}

#[test]
fn rejects() {
    for text in [
        "`a.md:3`",
        "`a b.cpp`",
        "`*.cpp`",
        "`a.cpp:x`",
        "`<a.cpp>`",
        "a.cpp:3",
        "`http://x/a.py`",
        "`a.cpp:3-`",
        "`{a}.cpp`",
    ] {
        assert_eq!(code_refs(text), [], "{text}");
    }
}

#[test]
fn several_backticks() {
    let r = code_refs("`a.py:1` and `b/c.ts:2-3`");
    assert_eq!(r.iter().map(|x| x.written.as_str()).collect::<Vec<_>>(), ["a.py", "b/c.ts"]);
    assert_eq!(r[1].column, 13);
}

#[test]
fn alias_forms() {
    let line = "`S/` = `src/stage/`; `w.cpp` → `threads/worker.cpp`, `M/` => `mod/`";
    let expected = pairs(&[("S/", "src/stage/"), ("w.cpp", "threads/worker.cpp"), ("M/", "mod/")]);
    assert_eq!(alias_declarations(line), expected);
}

#[test]
fn invalid_pairs() {
    for line in ["`S/` = `a.cpp`", "`a.cpp` = `b/`", "`x` = `y`", "`a.md` = `b.md`", "`a b/` = `c/`"] {
        assert_eq!(alias_declarations(line), [], "{line}");
    }
}

#[test]
fn backslash_normalised() {
    assert_eq!(alias_declarations(&back("`S/` = `src/stage/`")), pairs(&[("S/", "src/stage/")]));
}

#[test]
fn order_and_longest_prefix() {
    let files = pairs(&[("w.cpp", "threads/worker.cpp")]);
    let dirs = pairs(&[("S/", "src/"), ("S/sub/", "deep/")]);
    assert_eq!(expand_aliases("w.cpp", &files, &dirs), ["threads/worker.cpp", "w.cpp"]);
    assert_eq!(expand_aliases(&back("S/sub/a.cpp"), &files, &dirs), ["deep/a.cpp", "S/sub/a.cpp"]);
    assert_eq!(expand_aliases("other.cpp", &files, &dirs), ["other.cpp"]);
}

#[test]
fn no_duplicates() {
    assert_eq!(expand_aliases("a.cpp", &pairs(&[("a.cpp", "a.cpp")]), &Aliases::new()), ["a.cpp"]);
}

#[test]
fn empty_maps() {
    assert_eq!(expand_aliases("a.cpp", &Aliases::new(), &Aliases::new()), ["a.cpp"]);
}

#[test]
fn line_states() {
    assert_eq!(line_state(10, None, None), "NO_LINES");
    assert_eq!(line_state(10, Some(1), Some(10)), "OK");
    assert_eq!(line_state(10, Some(5), None), "OK");
    assert_eq!(line_state(10, Some(9), Some(11)), "LINE_OUT_OF_RANGE");
    assert_eq!(line_state(10, Some(0), Some(2)), "LINE_OUT_OF_RANGE");
    assert_eq!(line_state(0, Some(1), Some(1)), "LINE_OUT_OF_RANGE");
}
