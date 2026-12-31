//! The spots of a file that `q code mutate` changes, and what stands there instead. It works on tokens, not on a syntax
//! tree, so some changes do not compile; the ones that are known never to compile are not offered.

use crate::{mask, mask_lang, pack};
use qlib::re::{Match, StaticRe, flags};
use qlib::re_static;
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// Languages whose code reads like `a < b`, `true`, `f(x)`.
const LANGS: [&str; 12] =
    ["python", "typescript", "javascript", "csharp", "java", "kotlin", "swift", "php", "zig", "rust", "go", "cpp"];

// the spots; `at` = what is replaced. The text has comments and strings blanked.
re_static!(ORDER, r"(?<=\s)(?P<at><=|>=|<|>)(?=\s)");
re_static!(EQUAL, r"(?P<at>===|!==|(?<![=!<>])==(?!=)|(?<![=!<>])!=(?!=))");
re_static!(LOGIC, r"(?<=\s)(?P<at>&&|\|\|)(?=\s)");
re_static!(LOGIC_PY, r"(?<=\s)(?P<at>and|or)(?=\s)");
re_static!(NOT, r"(?<=[\s(&|])(?P<at>!)(?!(?:is|in)\b)(?=[\w(])");
re_static!(NOT_PY, r"\b(?P<at>is not|is|not in|not)(?=[\s(])");
re_static!(BOOL, r"\b(?P<at>true|false|True|False)\b");
re_static!(SUM, r"(?<=[\w)\]] )(?P<at>\+|-|\*|//|/|%)(?= )|(?<=\s)(?P<at2>\+=|-=)(?=\s)");
re_static!(NUMBER, r"(?<![\w.$])(?P<at>\d{1,9})(?![\w.])");
re_static!(NEXT, r"(?<=\s)(?P<at>continue)\b(?=\s*;?\s*$)", flags::M);
re_static!(LIMIT, r"\b(?P<at>min|max)(?=\()");
// a statement of its own on one line: a call, or a field that gets a value.
re_static!(
    CALL,
    r"^(?P<at>(?:(?:await|try[?!]?) )*[A-Za-z_$][\w$]*(?:(?:\?->|->|\?\.|!?\.|::)[\w$]+|\[[^\[\]]*\])*(?:::<[^()]*>)?\(.*\)(?:\?|!|\.await)*;?)$"
);
re_static!(FIELD, r"^(?P<at>(?:self|\$?this)(?:(?:\.|->)[\w$]+|\[[^\[\]]*\])+ [-+]?= .*[\w)\]}\x22'];?)$");
re_static!(RETURN, r"^return (?P<at>[^;]*[^;\s]);?$");
re_static!(LOOP, r"^for\b");
re_static!(
    OTHER_LINE,
    r"^(?:import|from|using|package|namespace|use|pub use|mod|pub mod|assert|debug_assert|static_assert|@|#|\[)(?![\w(])|^(?:assert|static_assert)\b|^if (?:TYPE_CHECKING|__name__)\b|^export \*|^(?:export )?(?:declare )?type \w+(?:<.*>)? ="
);
// a `#` of another language starts a private field or a comment
re_static!(HEADER, r"^(?:#\s*\w|template\s*<)");
re_static!(
    WORDS,
    r"^(?:(?:await|try[?!]?) )*(?:(?:if|for|foreach|while|switch|match|catch|return|super|parent|function|fn|func|def|class|new|throw|raise|print|println|console|log|logger|logging|slog|self\.log\w*|self\._log\w*|\$?this(?:\.|->)_?log\w*|_log\w*|LOG\w*)\b|this\()"
);
// parts of a type: what looks like an operator there is none
re_static!(GENERIC, r"(?<=[\w>] )< [\w:.,?*\[\] ]+ >(?=[\s(>,;]|$)");
re_static!(
    POINTER,
    r"\b(?:int|char|void|float|double|long|short|bool|auto|unsigned|signed|\w+_t) \*|^\s*(?:const |static |extern |volatile )*[\w:]+(?:<[^;=]*>)? \* ?(?:const )?\w+ ?(?:=[^=]|;|,|\)|$)"
);
re_static!(BOUND, r"\+ (?:['?]|(?:\w+::)*[A-Z][A-Z0-9]*[a-z]\w*(?![\w:(.]))|\b(?:where|impl|dyn)\b.*");
re_static!(ZIG_FN, r"^.*\bfn\b.*$");
re_static!(LITERAL, r"\bLiteral\[[^\]]*\]");
re_static!(TEXT_SUM, r"(?:[\x22`]\)*|\.to_(?:string|owned)\(\))\s*\+|\+=?\s*&?[\x22`]");
// this line goes on with the statement before it
re_static!(GOES_ON, r"^(?:\?\.|\.|->|::|&&|\|\||[-+*/%=<>?:,(\[`{]|(?:instanceof|as|in|is|and|or)\b)");
// the first statement of a block comes after one of these; any other open end carries the statement on.
re_static!(BLOCK, r"\{$");
re_static!(
    BLOCK_PY,
    r"^\s*(?:async )?(?:if|elif|else|for|while|try|except|finally|with|def|class|match|case)\b.*:$|^\s*\).*:$"
);
re_static!(OPEN_END, r"[,(\[{=+\-*/|&\\:?.]$");

/// Every pattern of this module, for the `force_all` test (R-3).
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &ORDER,
        &EQUAL,
        &LOGIC,
        &LOGIC_PY,
        &NOT,
        &NOT_PY,
        &BOOL,
        &SUM,
        &NUMBER,
        &NEXT,
        &LIMIT,
        &CALL,
        &FIELD,
        &RETURN,
        &LOOP,
        &OTHER_LINE,
        &HEADER,
        &WORDS,
        &GENERIC,
        &POINTER,
        &BOUND,
        &ZIG_FN,
        &LITERAL,
        &TEXT_SUM,
        &GOES_ON,
        &BLOCK,
        &BLOCK_PY,
        &OPEN_END,
    ]
}

/// One change to try.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spot {
    /// Index into the list of files.
    pub file: usize,
    pub line: usize,
    /// In characters, from 1.
    pub column: usize,
    pub from: usize,
    pub to: usize,
    pub old: String,
    pub new: String,
}

pub struct Source {
    pub rel: String,
    pub lang: &'static str,
    pub body: String,
    /// Added lines of the patch; `None` = the whole file.
    pub lines: Option<BTreeSet<usize>>,
}

/// The language of a file by its name.
pub fn language(name: &str) -> Option<&'static str> {
    let ends = |e: &str| name.strip_suffix(e).is_some_and(|r| r.ends_with('.'));
    LANGS.into_iter().find(|l| pack::lang(l).is_some_and(|p| p.extensions.iter().any(|e| ends(e))))
}

/// What stands in place of an operator or a word.
fn other(old: &str) -> Option<String> {
    let new = match old {
        "<" => "<=",
        "<=" => "<",
        ">" => ">=",
        ">=" => ">",
        "===" => "!==",
        "!==" => "===",
        "==" => "!=",
        "!=" => "==",
        "&&" => "||",
        "||" => "&&",
        "and" => "or",
        "or" => "and",
        "!" | "not" => "",
        "is" => "is not",
        "is not" => "is",
        "not in" => "in",
        "true" => "false",
        "false" => "true",
        "True" => "False",
        "False" => "True",
        "+" => "-",
        "-" => "+",
        "*" => "/",
        "/" | "//" | "%" => "*",
        "+=" => "-=",
        "-=" => "+=",
        "continue" => "break",
        "min" => "max",
        "max" => "min",
        n => return n.parse::<u64>().ok().map(|n| (n + 1).to_string()),
    };
    Some(new.to_owned())
}

/// Brackets of a line that all close again.
fn balanced(line: &str) -> bool {
    let mut open = Vec::new();
    for c in line.chars() {
        match c {
            '(' | '[' | '{' => open.push(c),
            ')' | ']' | '}' => {
                let want = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                if open.pop() != Some(want) {
                    return false;
                }
            }
            _ => {}
        }
    }
    open.is_empty()
}

/// What a statement becomes when it is left out.
fn nothing(lang: &str) -> &'static str {
    match lang {
        "python" => "pass",
        "kotlin" => "Unit",
        "swift" => "_ = 0",
        // no empty statement in this language
        "zig" => "{}",
        _ => ";",
    }
}

/// The value that a `return` gives instead; `None` = the language would not compile it.
fn no_value(lang: &str) -> Option<&'static str> {
    match lang {
        "python" => Some("None"),
        "javascript" | "typescript" => Some("undefined"),
        _ => None,
    }
}

/// The parts of a line that name a type.
fn type_parts(lang: &str, line: &str) -> Vec<(usize, usize)> {
    let list: &[&'static StaticRe] = match lang {
        "cpp" => &[&GENERIC, &POINTER],
        "rust" => &[&GENERIC, &BOUND],
        "java" | "csharp" | "kotlin" | "swift" | "typescript" => &[&GENERIC],
        "python" => &[&LITERAL],
        "zig" => &[&ZIG_FN],
        _ => &[],
    };
    list.iter().filter_map(|re| re.get()).flat_map(|r| r.find_iter(line)).map(|m| m.span()).collect()
}

/// The changes that one file offers, line by line.
pub fn spots(file: usize, s: &Source) -> Vec<Spot> {
    let lang = s.lang;
    let mut code = mask::code_only(lang, &s.body);
    if lang == "rust" {
        code = mask::without_tests(&code);
    } else {
        code = mask_lang::without_tests(lang, &code);
    }
    let python = lang == "python";
    let tokens: Vec<&StaticRe> = if python {
        vec![&ORDER, &EQUAL, &LOGIC_PY, &NOT_PY, &BOOL, &SUM, &NUMBER, &NEXT, &LIMIT]
    } else {
        vec![&ORDER, &EQUAL, &LOGIC, &NOT, &BOOL, &SUM, &NUMBER, &NEXT, &LIMIT]
    };
    let first = if python { &BLOCK_PY } else { &BLOCK };
    let hit = |re: &'static StaticRe, t: &str| re.get().is_some_and(|r| r.is_match(t));
    let mut found = Vec::new();
    let (mut at, mut before) = (0, "");
    let whole_lines: Vec<&str> = code.split_inclusive('\n').collect();
    // a string next to `+`: without one that is an error of the compiler, not of the tests
    let typed = !matches!(lang, "python" | "javascript" | "typescript" | "php");
    for (n, whole) in whole_lines.iter().enumerate() {
        let (start, line) = (at, whole.trim_end());
        at += whole.len();
        let plain = line.trim_start();
        let indent = line.len() - plain.len();
        let previous = before;
        if !plain.is_empty() {
            before = line;
        }
        let wanted = s.lines.as_ref().is_none_or(|l| l.contains(&(n + 1)));
        if plain.is_empty()
            || !wanted
            || hit(&OTHER_LINE, plain)
            || matches!(lang, "cpp" | "csharp") && hit(&HEADER, plain)
        {
            continue;
        }
        let mut add = |from: usize, to: usize, new: String| {
            let old = s.body.get(start + from..start + to).unwrap_or("").to_owned();
            // the blanked text and the source differ in strings only: an operator is the same in both
            if !old.is_empty() && old != new {
                found.push(Spot { file, line: n + 1, column: 0, from: start + from, to: start + to, old, new });
            }
        };
        let place = |m: &Match<'_>| {
            m.name("at").or_else(|| m.name("at2")).map(|w| w.as_ptr() as usize - line.as_ptr() as usize)
        };
        let types = type_parts(lang, line);
        let text_sum = typed && s.body.get(start..start + line.len()).is_some_and(|l| hit(&TEXT_SUM, l));
        let in_loop = !python && hit(&LOOP, plain);
        for re in &tokens {
            for m in re.get().map(|r| r.find_iter(line)).unwrap_or_default() {
                let word = m.name("at").or_else(|| m.name("at2")).unwrap_or("");
                // the end of a counting loop: the change is an error of its own or makes no difference
                if in_loop && matches!(word, "<" | ">" | "<=" | ">=") {
                    continue;
                }
                if text_sum && matches!(word, "+" | "+=") {
                    continue;
                }
                if let (Some(from), Some(new)) = (place(&m), other(word)) {
                    if types.iter().any(|(a, b)| (*a..*b).contains(&from)) {
                        continue;
                    }
                    // `not x` and `!x` go with the blank behind them
                    let gap = usize::from(word == "not" && line.get(from + 3..).is_some_and(|r| r.starts_with(' ')));
                    add(from, from + word.len() + gap, new);
                }
            }
        }
        let alone = indent > 0 && balanced(plain) && (hit(first, previous) || !hit(&OPEN_END, previous));
        if !alone {
            continue;
        }
        let needs_end = matches!(lang, "java" | "csharp" | "php" | "cpp" | "rust" | "zig");
        // `api.get(id)` with `.then(…)` on the next line is half a statement
        let next = whole_lines.iter().skip(n + 1).map(|l| l.trim()).find(|l| !l.is_empty()).unwrap_or("");
        let ends = plain.ends_with(';') || !needs_end && (python || !hit(&GOES_ON, next));
        if ends && (hit(&CALL, plain) || hit(&FIELD, plain)) && !hit(&WORDS, plain) {
            add(indent, line.len(), nothing(lang).to_owned());
        }
        if let (true, Some(none), Some(m)) = (ends, no_value(lang), RETURN.get().and_then(|r| r.search(plain))) {
            let value = m.name("at").unwrap_or("");
            // a missing value that becomes another one says little
            let empty = ["None", "False", "null", "undefined", "false"].contains(&value) || value.starts_with("not ");
            if !empty {
                let from = indent + "return ".len();
                add(from, from + value.len(), none.to_owned());
            }
        }
    }
    found.sort_by_key(|x| (x.from, x.to));
    found.dedup();
    // counted on from the spot before: a minified file has one line of some megabytes
    let (mut line, mut at, mut column) = (0, 0, 1);
    for x in &mut found {
        if x.line != line {
            (line, column) = (x.line, 1);
            at = s.body.get(..x.from).and_then(|b| b.rfind('\n')).map_or(0, |i| i + 1);
        }
        column += s.body.get(at..x.from).map_or(0, |t| t.chars().count());
        (at, x.column) = (x.from, column);
    }
    found
}

/// `max` of the changes: first one per line, then a second one, …; the round that does not fit is thinned out evenly.
pub fn choose(all: Vec<Spot>, max: usize) -> Vec<Spot> {
    if max == 0 || all.len() <= max {
        return all;
    }
    let mut seen: HashMap<(usize, usize), usize> = HashMap::new();
    let mut rounds: BTreeMap<usize, Vec<Spot>> = BTreeMap::new();
    for s in all {
        let n = seen.entry((s.file, s.line)).or_default();
        rounds.entry(*n).or_default().push(s);
        *n += 1;
    }
    let mut out: Vec<Spot> = Vec::new();
    for list in rounds.into_values() {
        let (room, len) = (max - out.len(), list.len());
        out.extend(
            list.into_iter()
                .enumerate()
                .filter(|(i, _)| len <= room || i * room / len != (i + 1) * room / len)
                .map(|(_, s)| s),
        );
        if out.len() >= max {
            break;
        }
    }
    out.sort_by_key(|s| (s.file, s.from, s.to));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source(rel: &str, body: &str) -> Source {
        Source { rel: rel.to_owned(), lang: language(rel).unwrap(), body: body.to_owned(), lines: None }
    }

    /// `line: old -> new` of every change.
    fn list(rel: &str, body: &str) -> Vec<String> {
        spots(0, &source(rel, body)).iter().map(|x| format!("{}: {} -> {}", x.line, x.old, x.new)).collect()
    }

    #[test]
    fn python_line_by_line() {
        let body = "import os\nLIMIT = 10\n\n\ndef price(a, vip):\n    # a < 5 is not code\n    if a < LIMIT and not vip:\n        log('x < 1')\n        self.n += 1\n        notify(a)\n        return a * 2\n    return None\n";
        assert_eq!(
            list("shop/price.py", body),
            [
                "2: 10 -> 11",
                "7: < -> <=",
                "7: and -> or",
                "7: not  -> ",
                "9: self.n += 1 -> pass",
                "9: += -> -=",
                "9: 1 -> 2",
                "10: notify(a) -> pass",
                "11: a * 2 -> None",
                "11: * -> /",
                "11: 2 -> 3",
            ]
        );
    }

    #[test]
    fn braces_line_by_line() {
        let body = "export function f(a, b) {\n  for (let i = 0; i < a; i++) {\n    if (!b || a === 3) continue;\n    b.push(i);\n  }\n  return Math.max(a, b.length);\n}\n";
        assert_eq!(
            list("src/f.js", body),
            [
                "2: 0 -> 1",
                "3: ! -> ",
                "3: || -> &&",
                "3: === -> !==",
                "3: 3 -> 4",
                "3: continue -> break",
                "4: b.push(i); -> ;",
                "6: Math.max(a, b.length) -> undefined",
                "6: max -> min",
            ]
        );
        // Rust: generics are no comparison, a missing value would not compile, the test module does not count
        let body = "fn f(v: Vec<u8>) -> usize {\n    let n = v.len();\n    store(n);\n    if n >= 4 { 1 } else { n }\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn t() { assert!(super::f(vec![]) < 9); }\n}\n";
        assert_eq!(list("src/lib.rs", body), ["3: store(n); -> ;", "4: >= -> >", "4: 4 -> 5", "4: 1 -> 2"]);
    }

    #[test]
    fn a_statement_over_several_lines_stays_whole() {
        let body = "def f(a):\n    call(\n        g(a),\n        b,\n    )\n    x = [\n        h(a)\n    ]\n";
        assert_eq!(list("a.py", body), Vec::<String>::new());
        assert!(balanced("f(a[1], {b})") && !balanced("f(a") && !balanced("f(a])"));
    }

    #[test]
    fn the_first_statement_of_a_block_counts() {
        let body = "def f(\n    a,\n):\n    save(a)\n    with lock:\n        send(a)\n    x = {\n        'k':\n        g(a)\n    }\n";
        assert_eq!(list("a.py", body), ["4: save(a) -> pass", "6: send(a) -> pass"]);
        assert_eq!(list("a.js", "if (a) {\n  send(a)\n}\ncall(\n  g(a)\n)\n"), ["2: send(a) -> ;"]);
    }

    #[test]
    fn a_limit_spreads_over_the_lines() {
        let body: String = (0..10).map(|i| format!("a{i} = b < 1 and c > 2\n")).collect();
        let all = spots(0, &source("a.py", &body));
        assert_eq!(all.len(), 50);
        let lines = |max| choose(all.clone(), max).iter().map(|s| s.line).collect::<Vec<_>>();
        assert_eq!(lines(10), (1..=10).collect::<Vec<_>>());
        assert_eq!((lines(4).len(), lines(13).len(), lines(0).len(), lines(99).len()), (4, 13, 50, 50));
        assert_eq!(lines(13).iter().collect::<BTreeSet<_>>().len(), 10);
        assert!(lines(4).windows(2).all(|w| w[1] - w[0] >= 2), "{:?}", lines(4));
    }

    #[test]
    fn a_call_in_the_words_of_each_language() {
        for (rel, line) in [
            ("a.php", "$this->save($x);"),
            ("a.php", "$x->items[0]->save();"),
            ("a.php", "Log::write($x);"),
            ("a.cpp", "p->save(x);"),
            ("a.cpp", "std::sort(a.begin(), a.end());"),
            ("a.rs", "self.audit(u)?;"),
            ("a.rs", "Self::notify(u);"),
            ("a.rs", "x.commit().await?;"),
            ("a.rs", "store::<u8>(u);"),
            ("a.swift", "try save(x)"),
            ("a.swift", "try? store!.save(x)"),
            ("a.kt", "store?.save(x)"),
            ("a.ts", "await store.save(x)"),
            ("a.py", "await self.items[k].save(x)"),
        ] {
            let body = format!("f() {{\n    {line}\n}}\n");
            let body = if rel.ends_with("py") { format!("def f():\n    {line}\n") } else { body };
            let none = nothing(language(rel).unwrap());
            assert!(
                list(rel, &body).contains(&format!("2: {line} -> {none}")),
                "{rel}: {line}: {:?}",
                list(rel, &body)
            );
        }
        assert!(list("a.zig", "fn f() void {\n    try save(x);\n}\n").contains(&"2: try save(x); -> {}".to_owned()));
        for (rel, line) in [
            ("a.cpp", "this->n = x;"),
            ("a.php", "$this->n = $x;"),
            ("a.ts", "this.a.n = x"),
            ("a.py", "self.n[k] = x"),
        ] {
            assert_eq!(
                list(rel, &format!("{{\n    {line}\n")).len(),
                usize::from(!rel.ends_with("py")),
                "{rel}: {line}"
            );
        }
        // the parent class, the own constructor and the log are left alone
        for (rel, line) in [
            ("a.php", "parent::__construct($x);"),
            ("a.java", "this(x);"),
            ("a.php", "$this->logger($x);"),
            ("a.kt", "super.save(x)"),
        ] {
            assert_eq!(list(rel, &format!("{{\n    {line}\n}}\n")), Vec::<String>::new(), "{rel}: {line}");
        }
    }

    /// What cannot compile says nothing about the tests.
    #[test]
    fn no_changes_that_never_compile() {
        for (rel, line) in [
            ("a.js", "    api.get(id)\n      .on('a')"),
            ("a.kt", "    api.get(id)\n        ?.close()"),
            ("a.js", "export * from './b'"),
            ("a.go", "    full := \"user: \" + name"),
            ("a.rs", "    let s = String::from(\"a \") + name;"),
            ("a.java", "    String s = name + \"x\" + other;"),
            ("a.cpp", "    int * p;"),
            ("a.cpp", "    Item * p = q;"),
            ("a.cpp", "template < typename T >"),
            ("a.cpp", "#include < string >"),
            ("a.cpp", "#define N 3"),
            ("a.java", "    List < String > all;"),
            ("a.rs", "    T: Ord + Send + 'a,"),
            ("a.rs", "fn f(x: impl Ord + std::fmt::Debug) {"),
            ("a.kt", "    a (x !is Foo)"),
            ("a.kt", "    a (x !in all)"),
            ("a.zig", "fn f() !void {"),
            ("a.ts", "type T = 3 | 5"),
            ("a.py", "x: Literal[3, 5]"),
        ] {
            let found = list(rel, &format!("{{\n{line}\n}}\n"));
            assert_eq!(found, Vec::<String>::new(), "{rel}: {line}");
        }
        // and what looks nearly the same is offered
        for (rel, line, want) in [
            ("a.js", "    s = 'a' + b + c", "2: + -> -"),
            ("a.go", "    n := a + b", "2: + -> -"),
            ("a.rs", "    n = a + MAX_SIZE;", "2: + -> -"),
            ("a.cpp", "    n = a * b;", "2: * -> /"),
            ("a.kt", "    a (!inside)", "2: ! -> "),
            ("a.java", "    if (a < b && c > d) {", "2: < -> <="),
            ("a.py", "    if a < b and c > d:", "2: < -> <="),
            ("a.js", "    api.get(id)\n    other()", "2: api.get(id) -> ;"),
        ] {
            let found = list(rel, &format!("{{\n{line}\n}}\n"));
            assert!(found.contains(&want.to_owned()), "{rel}: {line}: {found:?}");
        }
    }

    #[test]
    fn columns_count_characters() {
        let body = "a = 1\n\u{1ec7}\u{1ec7} = a / 2 / 3\n";
        let found: Vec<_> = spots(0, &source("a.py", body)).iter().map(|x| (x.line, x.column, x.old.clone())).collect();
        let want = [(1, 5, "1"), (2, 8, "/"), (2, 10, "2"), (2, 12, "/"), (2, 14, "3")];
        assert_eq!(found, want.map(|(l, c, o)| (l, c, o.to_owned())));
    }
}
