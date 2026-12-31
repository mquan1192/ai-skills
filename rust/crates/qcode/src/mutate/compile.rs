//! Did a test run fail because the changed code does not compile? Such a run says nothing about the tests. The compilers
//! say it in their own words; where the output does not show it (a quiet command), the change counts as noticed.

use qlib::re::{StaticRe, flags};
use qlib::re_static;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

// a place with line and column: the messages of the test libraries have the line only
re_static!(PLACE, r"^(?:vet: )?\S[^\n]*?:\d+:\d+: (?:fatal )?error: ", flags::M);
re_static!(GO, r"\[(?:build|setup) failed\]|^# \S+.*\n(?:vet: )?\S+\.go:\d+:\d+: ", flags::M);
re_static!(RUST, r"^error: could not compile|^error\[E\d+\]", flags::M);
re_static!(JAVA, r"\.java:\d+: error: |COMPILATION ERROR", flags::M);
re_static!(KOTLIN, r"^e: ", flags::M);
re_static!(CSHARP, r"\berror CS\d+");
re_static!(MSVC, r"\(\d+(?:,\d+)?\): (?:fatal )?error C\d+");
re_static!(PHP, r"\bParse error: |ParseError: |PHP Fatal error: +Cannot ");
// `file` must be the changed one: `eval` and `ast.parse` in the code under test say the same about `<string>`
re_static!(
    PYTHON,
    r"^(?:E? +)File \x22(?P<file>[^\x22\n]*)\x22, line \d+\n(?:.*\n){0,4}?(?:E? *)(?:SyntaxError|IndentationError|TabError): ",
    flags::M
);
re_static!(
    SCRIPT,
    r"^(?:# )?\s*(?P<file>\S*[\\/].*):\d+\n(?:.*\n){0,6}?(?:# )?SyntaxError(?!: (?:Invalid regular expression|.*JSON))|SyntaxError: (?P<file2>\S*[\\/][^\n:]*): ",
    flags::M
);
re_static!(BUNDLER, r"SyntaxError \[ERR_INVALID_TYPESCRIPT|Transform failed with|\[?PARSE_ERROR\b|Parse failure: |\berror TS\d+");
// a line of a stack: `at parse (/x/price.js:3:4)`
re_static!(FRAME, r"^\W*at .*?(?P<file>[^\s(]+):\d+:\d+\)?\s*$", flags::M);

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![&PLACE, &GO, &RUST, &JAVA, &KOTLIN, &CSHARP, &MSVC, &PHP, &PYTHON, &SCRIPT, &BUNDLER, &FRAME]
}

/// The start and the end of a log; the message of a compiler stands in one of them.
pub fn ends(log: &Path) -> std::io::Result<String> {
    const PART: u64 = 256 * 1024;
    let mut file = std::fs::File::open(log)?;
    let size = file.metadata()?.len();
    let mut body = Vec::new();
    file.by_ref().take(PART).read_to_end(&mut body)?;
    if size > PART {
        body.push(b'\n');
        file.seek(SeekFrom::Start(PART.max(size.saturating_sub(PART))))?;
        file.take(PART).read_to_end(&mut body)?;
    }
    Ok(plain(&String::from_utf8_lossy(&body)))
}

/// Without the colours that some tools write also into a file.
fn plain(s: &str) -> String {
    let mut parts = s.split("\x1b[");
    let mut out = parts.next().unwrap_or("").to_owned();
    for p in parts {
        out.push_str(p.trim_start_matches(|c: char| c.is_ascii_digit() || c == ';').get(1..).unwrap_or(""));
    }
    out.replace('\r', "")
}

/// Does the output of a failed run show that this file, which was changed, did not compile?
pub fn failed(lang: &str, rel: &str, log: &Path) -> bool {
    ends(log).is_ok_and(|text| says(lang, rel, &text))
}

/// Does the pattern fit with the changed file as its `file`?
fn names(re: &'static StaticRe, rel: &str, text: &str) -> bool {
    let base = rel.rsplit('/').next().unwrap_or(rel);
    let same = |f: &str| f.rsplit(['/', '\\']).next() == Some(base);
    re.get().is_some_and(|r| r.find_iter(text).iter().any(|m| ["file", "file2"].iter().any(|g| m.name(g).is_some_and(same))))
}

fn says(lang: &str, rel: &str, text: &str) -> bool {
    let list: &[&'static StaticRe] = match lang {
        "python" => return names(&PYTHON, rel, text),
        // a file that stands in the stack has run: it threw the error itself
        "javascript" | "typescript" if names(&SCRIPT, rel, text) && !names(&FRAME, rel, text) => return true,
        "javascript" | "typescript" => &[&BUNDLER],
        "go" => &[&GO],
        "rust" => &[&RUST],
        "java" => &[&JAVA],
        "kotlin" => &[&KOTLIN],
        "csharp" => &[&CSHARP],
        "php" => &[&PHP],
        "cpp" => &[&PLACE, &MSVC],
        _ => &[&PLACE],
    };
    list.iter().filter_map(|re| re.get()).any(|re| re.is_match(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_compiler_is_told_from_a_test() {
        for (lang, text, yes) in [
            (
                "python",
                "E     File \"/x/price.py\", line 1\nE       <<< (((\nE       ^\nE   SyntaxError: invalid syntax\n",
                true,
            ),
            ("python", "  File \"/x/price.py\", line 3\n    a = = 1\nIndentationError: unexpected indent\n", true),
            (
                "python",
                "  File \"/x/t.py\", line 3, in test\n    eval('1 +')\n  File \"<string>\", line 1, in f\nSyntaxError: x\n",
                false,
            ),
            ("python", "E   AssertionError: 'SyntaxError: x'\n", false),
            ("python", "  File \"/x/price.py\", line 3, in f\n    eval(a)\n  File \"<string>\", line 1\n    ++\nSyntaxError: x\n", false),
            ("python", "  File \"/x/data.py\", line 1\n    ++\nSyntaxError: x\n", false),
            ("javascript", "/x/price.js:3\n  throw new SyntaxError(a)\n  ^\n\nSyntaxError: too deep\n    at parse (/x/price.js:3:4)\n    at a (/x/t.js:1:1)\n", false),
            ("go", "--- FAIL: TestA (0.00s)\nprice.go:3:80: line too long\nFAIL\n", false),
            ("go", "# m\nvet: ./price.go:3:4: undefined: a\n", true),
            ("javascript", "/x/price.js:3\n  .on('a')\n  ^\n\nSyntaxError: Unexpected token '.'\n", true),
            (
                "javascript",
                "TAP version 13\n# file:///x/price.mjs:1\n# <<<\n# ^^\n# SyntaxError: Unexpected token '<<'\n",
                true,
            ),
            ("javascript", "SyntaxError: /x/price.js: Unexpected token (3:4)\n", true),
            (
                "javascript",
                "SyntaxError: Unexpected token 'a', \"abc\" is not valid JSON\n    at parse (/x/price.js:3:4)\n",
                false,
            ),
            (
                "javascript",
                "/x/price.js:3\n  new RegExp(a)\n  ^\n\nSyntaxError: Invalid regular expression: /[/\n",
                false,
            ),
            ("typescript", "src/price.ts(3,4): error TS2365: Operator '-'\n", true),
            ("typescript", "Error: Transform failed with 1 error:\n", true),
            ("go", "# m\n./price.go:3:4: invalid operation\nFAIL\tm [build failed]\n", true),
            ("go", "--- FAIL: TestA (0.00s)\n    price_test.go:12: got 3\nFAIL\n", false),
            ("rust", "\x1b[1m\x1b[31merror[E0369]\x1b[0m: cannot subtract\n", true),
            ("rust", "thread 'a' panicked at src/lib.rs:3:4:\nerror: test failed, to rerun pass `--lib`\n", false),
            ("java", "Price.java:3: error: incompatible types\n", true),
            ("java", "PriceTest.java:3: expected 3\n", false),
            ("kotlin", "e: file:///x/Price.kt:3:4 Unresolved reference\n", true),
            ("csharp", "Price.cs(3,4): error CS0019: Operator\r\n", true),
            ("cpp", "/x/price.cpp:3:4: error: expected ';'\n", true),
            ("cpp", "price.cpp(3): error C2143: syntax error\n", true),
            ("cpp", "price_test.cpp:12: Failure\nprice.cpp:3:4: runtime error: signed integer overflow\n", false),
            ("swift", "/x/Price.swift:3:4: error: cannot find 'a'\n", true),
            ("swift", "/x/PriceTests.swift:12: error: -[T test] : XCTAssertEqual failed\n", false),
            ("zig", "price.zig:3:4: error: expected expression\n", true),
            ("php", "PHP Parse error:  syntax error, unexpected token\n", true),
            ("php", "Failed asserting that 3 matches expected 4.\n", false),
        ] {
            let rel = match lang {
                "python" => "src/price.py",
                _ if text.contains(".mjs") => "price.mjs",
                "javascript" => "price.js",
                _ => "price.ts",
            };
            assert_eq!(says(lang, rel, &plain(text)), yes, "{lang}: {text}");
        }
    }

    #[test]
    fn a_long_log_is_read_at_both_ends() {
        let lab = crate::testing::Lab::new(&[]);
        let log = lab.path().join("log");
        let much = "ok\n".repeat(200_000);
        for body in [format!("{much}error[E0369]: x\n"), format!("error[E0369]: x\n{much}")] {
            std::fs::write(&log, body).unwrap();
            assert!(failed("rust", "a.rs", &log));
        }
        std::fs::write(&log, much).unwrap();
        assert!(!failed("rust", "a.rs", &log) && !failed("rust", "a.rs", lab.path()));
    }
}
