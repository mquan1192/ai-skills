//! The parts of `core.rs` that the Python tests only reached through commands: values, JSON layout, text files,
//! secret rules, patterns.

use crate::core::*;
use crate::testkit::{Temp, json, wf};
use qlib::pyjson::{Value, f64_value};

#[test]
fn patterns_compile() {
    use crate::{cards, gate, outscan, preload, release, scope, testcount, trash};
    let all = [
        statics,
        cards::statics,
        gate::statics,
        outscan::statics,
        preload::statics,
        release::statics,
        scope::statics,
        testcount::statics,
        trash::statics,
    ];
    for list in all {
        assert_eq!(qlib::re::force_all(&list()), Vec::<String>::new());
    }
    let (days, steps) = (crate::daily::statics(), crate::steplog::statics());
    assert_eq!(qlib::re::force_all(&[&days[..], &steps[..]].concat()), Vec::<String>::new());
    for (id, r) in SECRET_RULES {
        assert!(!r.get().unwrap().is_fancy(), "{id} is a linear pattern");
    }
}

#[test]
fn values() {
    let v =
        json(r#"{ "A": null, "b": true, "n": 3.0, "x": 2.5, "l": ["p", 1, null], "o": { "k": "v" }, "Schema": 3 }"#);
    let at = |n: &str| s(prop(Some(&v), n));
    assert_eq!((at("b"), at("n"), at("x"), at("l")), ("True".into(), "3".into(), "2.5".into(), "p 1 ".into()));
    assert_eq!(
        (at("o"), at("schema"), at("a"), at("no")),
        ("{'k': 'v'}".into(), "3".into(), String::new(), String::new())
    );
    assert!(has_prop(Some(&v), "a") && !has_prop(Some(&v), "no") && prop(Some(&v), "A").is_none());
    assert!(prop(Some(&Value::from("text")), "a").is_none() && prop(None, "a").is_none());
    assert_eq!(one_line("  a\r\n\tb   c \u{3000} d "), "a b c d");
    assert_eq!((short("0123456789abcdef"), short("abc")), ("0123456789ab", DASH));
    let word = |t: &str| first_word(t).map(|(a, b)| t[a..b].to_owned());
    assert_eq!(word("  FIX-VERIFIED at x"), Some("FIX-VERIFIED".into()));
    assert_eq!(
        (word("PASS"), word("NG_: x"), word("Pass"), word("PASS1"), word("ok")),
        (Some("PASS".into()), Some("NG_".into()), None, None, None)
    );
}

#[test]
fn json_layout() {
    let v = json(
        r#"{"card":"001","n":1,"f":2.0,"e":[],"h":[{"at":"x","note":"a\"b\\c\u0001\té","ok":true}],"d":{"a":{"b":null}},"z":{}}"#,
    );
    let want = "{\n  \"card\": \"001\",\n  \"n\": 1,\n  \"f\": 2,\n  \"e\": [],\n  \"h\": [\n    { \"at\": \"x\", \"note\": \
                \"a\\\"b\\\\c\\u0001\\t\u{e9}\", \"ok\": true }\n  ],\n  \"d\": {\n    \"a\": { \"b\": null }\n  },\n  \"z\": {}\n}";
    assert_eq!(to_json(&v), want);
    assert_eq!(json(&to_json(&v))["h"], v["h"]);
    assert_eq!(to_json(&f64_value(1e-7)), "1E-07");
    let sorted = plain(Some(&json(r#"{"b":1,"B":2,"a":{"d":1,"c":[{"z":1,"y":2}]}}"#)));
    assert_eq!(
        qlib::pyjson::dumps(&sorted, Default::default()),
        r#"{"a": {"c": [{"y": 2, "z": 1}], "d": 1}, "b": 1, "B": 2}"#
    );
}

#[test]
fn text_files() {
    assert_eq!(decode_text(b"\xef\xbb\xbfa\xffb"), "a\u{fffd}b");
    assert_eq!(decode_text(b"\xff\xfeA\x00\xe9\x00"), "A\u{e9}");
    assert_eq!(decode_text(b"\xfe\xff\x00A\x00"), "A\u{fffd}");
    let t = Temp::new("text");
    let f = t.0.join("a.md");
    write_text(&f, "one", true).unwrap();
    let e = write_text(&f, "two", true).unwrap_err().line();
    assert!(e.starts_with("ERROR: [") && e.contains("a.md"), "never overwrites: {e}");
    assert_eq!(read_text(&f).unwrap(), "one");
    write_text(&f, "two\r\n", false).unwrap();
    assert_eq!(read_bytes(&f).unwrap(), b"two\r\n", "no newline translation");
    assert_eq!(path_list_in(&t.0, false, "*").unwrap(), ["a.md"], "no temporary file is left");
    wf(&f, "no newline");
    add_line(&f, "x").unwrap();
    add_line(&f, "y").unwrap();
    add_line(&t.0.join("new.md"), "first").unwrap();
    assert_eq!(
        (read_text(&f).unwrap(), read_text(&t.0.join("new.md")).unwrap()),
        ("no newline\nx\ny\n".into(), "first\n".into())
    );
    let e = read_text(&t.0.join("none")).unwrap_err().line();
    assert!(
        e.starts_with(if cfg!(windows) {
            "ERROR: [WinError 2] "
        } else {
            "ERROR: [Errno 2] No such file or directory: '"
        }),
        "{e}"
    );
}

#[test]
fn times() {
    let t = parse_at("2026-11-09T14:50").unwrap();
    assert_eq!((now_text(&t), short_time(&t)), ("2026-11-09T14:50".into(), "09/11 14:50".into()));
    assert_eq!(seconds_between(&parse_at("2026-11-10T00:00:30").unwrap(), &t), 33030.0);
    for bad in ["2026-11-09", "2026-11-09 14:50", "2026-13-09T14:50", "2026-11-09T14:50:00Z", ""] {
        assert!(parse_at(bad).is_none(), "{bad}");
    }
}

/// (rule, text). Built at run time: no line of this file matches a rule.
fn samples() -> Vec<(&'static str, String)> {
    let key = ["pass", "word"].concat();
    vec![
        ("private-key", ["-----BEGIN RSA ", "PRIVATE KEY-----"].concat()),
        ("aws-key", ["AKIA", "ABCDEFGHIJKLMNOP"].concat()),
        ("anthropic-key", ["sk-", "ant-", &"a1".repeat(12)].concat()),
        ("api-key", ["sk-", &"a1".repeat(17)].concat()),
        ("github-token", ["ghp", "_", &"a1".repeat(16)].concat()),
        ("slack-token", ["xoxb", "-", &"a1".repeat(6)].concat()),
        ("google-key", ["AIza", &"a".repeat(35)].concat()),
        ("jwt", ["eyJ", &"a".repeat(12), ".eyJ", &"b".repeat(12), ".", &"c".repeat(12)].concat()),
        ("assignment", format!("{key} = \"{}\"", "x".repeat(8))),
        ("assignment-unquoted", format!("Server=a;{}={};", key.to_uppercase(), "x".repeat(8))),
        ("session-id", ["local", "_01234567-89ab-cdef-0123-456789abcdef"].concat()),
    ]
}

#[test]
fn secrets() {
    for (rule, text) in samples() {
        let hits = find_secrets_in_text(&format!("first\r\nsecond {text}\nthird"));
        assert_eq!(hits, [(2, rule)], "{rule}");
        let e = assert_clean_text(&["fine", &text]).unwrap_err().line();
        assert!(e.contains(&format!("(rule {rule})")) && !e.contains(&text), "the value is never printed: {e}");
    }
    // Japanese has no spaces, and a letter with a mark is a letter too: a key is found right after and before them
    for (rule, text) in samples() {
        for (before, after) in [("キーは", ""), ("キーは", "です"), ("mật khẩu là", "ạ"), ("é", "é")] {
            let glued = format!("{before}{text}{after}");
            let hits = find_secrets_in_text(&format!("first\n{glued}\nthird"));
            assert_eq!(hits, [(2, rule)], "{rule} between {before:?} and {after:?}");
            assert_eq!(find_secrets_in_text(&glued), [(1, rule)], "{rule} alone");
        }
    }
    // a name in Vietnamese or Japanese, and what those languages put between a name and its value
    let (word, value) = (["pass", "word"].concat(), ["Kho", "2024", "abc"].concat());
    for line in [
        format!("パスワードは{value}です"),
        format!("新しいパスワード：{value}。"),
        format!("パスワードは「{value}」です"),
        format!("{word}は{value}です"),
        format!("Mật khẩu: {value}"),
        format!("mật khẩu là {value} nhé"),
        format!("mat khau = {value}"),
        format!("**Mật khẩu**: `{value}`"),
    ] {
        assert_eq!(find_secrets_in_text(&format!("a\n{line}")), [(2, "assignment-named")], "{line}");
        let e = assert_clean_text(&[&line]).unwrap_err().line();
        assert!(!e.contains(&value), "the value is never printed: {e}");
    }
    for ok in [
        "パスワード: 8文字以上で入力してください",
        "パスワードは12-characters-minimumです",
        "パスワードはvalidate_input()で検査する",
        "Mật khẩu: tối thiểu 12 ký tự",
        "Mật khẩu: <placeholder1>",
        "Mật khẩu: ${DB_PASSWORD1}",
        "Mật khẩu: [MASKED-1a]",
        "mật khẩu là bắt buộc",
        "パスワードはdocs/auth/v2.mdを参照",
        "パスワードはhttps://a.example/v2を参照",
        "tokenは2024-12-22T10:00に失効する",
    ] {
        assert_eq!(find_secrets_in_text(ok), [], "{ok}");
    }
    // a longer name or number is still not a key
    for (rule, text) in samples().into_iter().filter(|(r, _)| !["private-key", "assignment-unquoted"].contains(r)) {
        assert!(!find_secrets_in_text(&format!("x{text}")).iter().any(|(_, r)| *r == rule), "{rule} inside a word");
    }
    let key = ["to", "ken"].concat();
    for ok in [
        "$env:NAME12345",
        "<placeholder>",
        "[MASKED-VALUE]",
        "(call_it_now)",
        "{braces_here}",
        "%PERCENT_HERE%",
        "@at_sign_here",
        "short",
        "a;bcdefghij",
    ] {
        assert_eq!(find_secrets_in_text(&format!("{key}: {ok}")), [], "{ok}");
    }
    assert_eq!(find_secrets_in_text(&format!("a\n{key}=abcdefgh1\n\n{key}: abcdefgh2")).len(), 2);
}
