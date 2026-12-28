//! Passwords, keys and tokens written in a page or a source file. New in 4.0, not in the Python engine.
//!
//! `verify` reports path and line, never the value. With `"skip_secrets": true` the values never reach the index: the
//! engine reads every source with the values replaced by `[MASKED]`, and a section that held one is not searchable.

use crate::rx;
use qlib::pyjson::Value;
use qlib::re::{StaticRe, flags::I};
use qlib::re_static;
use qlib::text::splitlines;

pub const MASK: &str = "[MASKED]";

// The marker alone on its line, also quoted or in a comment; prose that names it is no key.
re_static!(KEY_BEGIN, r"^\W*-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----\W*$");
re_static!(KEY_END, r"-----END [A-Z ]*PRIVATE KEY(?: BLOCK)?-----");
// A key written in one line, as in a JSON file.
re_static!(KEY_LINE, r"-----BEGIN [A-Z ]*PRIVATE KEY(?: BLOCK)?-----(?:\\[nr]|\s)*[A-Za-z0-9+/=]{20,}.*");
re_static!(
    TOKEN,
    // Words like "risk-", "task-" end in "sk-": the border before the prefix is needed.
    r"(?<![A-Za-z0-9_-])((?:AKIA|ASIA)[0-9A-Z]{16}(?![0-9A-Za-z])|gh[pousr]_[A-Za-z0-9]{20,}|github_pat_[A-Za-z0-9_]{20,}|glpat-[A-Za-z0-9_-]{16,}|npm_[A-Za-z0-9]{30,}|AIza[A-Za-z0-9_-]{30,}|xox[abeprs]-[A-Za-z0-9-]{10,}|[rs]k_(?:live|test)_[A-Za-z0-9]{16,}|sk-(?=[A-Za-z_-]*[0-9])[A-Za-z0-9_-]{20,}|SG\.[A-Za-z0-9_-]{16,}\.[A-Za-z0-9_-]{16,}|eyJ[A-Za-z0-9_-]{8,}\.eyJ[A-Za-z0-9_-]{8,}(?:\.[A-Za-z0-9_-]*)?|(?<=hooks\.slack\.com/services/)[A-Za-z0-9/]{20,})"
);
// Borders are ASCII lookarounds: `\b` sees none between "は" or "ã" and an ASCII letter.
// scheme://user:VALUE@host, `Authorization: Bearer VALUE`, `curl -u user:VALUE`.
re_static!(
    PLACED,
    r"[A-Za-z][A-Za-z0-9+.-]{1,20}://[^\s:/@]{0,80}:([^\s/@]{4,200})@|(?<![A-Za-z0-9_])(?:Bearer|Basic)\s+([A-Za-z0-9+/_.=-]{16,})|\s-u\s+[^\s:]{1,80}:(\S{6,})"
);
// The name of a secret, up to three words, and what stands between a name and its value.
re_static!(
    NAMED,
    r#"(?<![A-Za-z0-9])(?:(pass(?:word|wd|phrase)?|pwd|mật khẩu|mat khau|パスワード)|secret|(?:api|secret|access|private)[_-]?key|(?:client|app)[_-]?secret|(?:access|auth|refresh)?[_-]?token)(?:[_-][a-z]{1,12}){0,2}["'`*]*((?: [^\s:=：＝|"'`]{1,20}| \([^)\s]{1,20}\)){0,3})["'`*]*(?:\s*(?:[:=：＝]|\|)[\s*]*|は\s*|\s(?:is|là)\s+)(?=\S)"#,
    I
);
// Not a value: a placeholder, a variable, a path or a call, a rule ("12-characters-minimum"), a date.
re_static!(
    PLACEHOLDER,
    r"^(?:\[|<|\{|\$|%|\*|\(|x{3,}|\.{3}|your|example|changeme|placeholder|dummy|https?:|~?[/\\]|[a-z]:[/\\])|\(\)|^[a-z_][\w]*(?:\.[a-z_]\w*)+$|^\d{1,3}(?:-[a-z]+)+$|^\d{4}-\d\d-\d\d",
    I
);

// Not a value either: a column type with its length, digests and encodings alone or around a name, a function or field named
// after a secret with at most one number at its end, a reference inside a document. Closed lists of words, so that a
// password that only begins like one of them is still found.
re_static!(
    NAME_ONLY,
    r"^(?:n?(?:var)?char2?|(?:var)?binary|string|text|numeric|decimal|number)\(\d{1,5}\)?$|^(?:(?:hmac|pbkdf2|argon2(?:id|i|d)?|sha-?\d{1,3}|md5|bcrypt|scrypt|base64(?:url)?|hash(?:ed)?|encoded)(?:[-_]|$))+$|^(?:md5|sha\d{1,3}|(?:en|de)code_?base64)\([a-z_.]*\)?$|^(?:get|set|check|validate|verify|hash|encrypt|decrypt|encode|decode|generate|create|refresh|access|auth|session|client|x)[a-z_-]{0,12}(?:password|token|secret|key)[a-z_-]*?(?:[_-]?v?\d)?\(?$|^oauth2[a-z]*$|^#/[a-z/]+$",
    I
);

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 8] {
    [&KEY_BEGIN, &KEY_END, &KEY_LINE, &TOKEN, &PLACED, &NAMED, &PLACEHOLDER, &NAME_ONLY]
}

/// Raised when the rules change what they find: an index with masked values is then read again.
pub const RULES: &str = "3";
/// Shortest value after a name.
const SHORTEST: usize = 8;

/// The shape of a value and not of a word: ASCII, with a digit or a mark that prose does not put inside a word.
fn shaped(value: &str) -> bool {
    let odd = |c: char| c.is_ascii_digit() || "!@#$%^&*+=?~".contains(c);
    !value.chars().any(|c| !c.is_ascii() && c.is_alphabetic()) && value.trim_end_matches(['!', '?', '*']).contains(odd)
        && !rx::hit(&PLACEHOLDER, value)
        && !rx::hit(&NAME_ONLY, value)
}

/// Japanese letters, marks and full-width forms, which end a value written without a space: `Kho2024abcです`.
fn japanese(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{30ff}' | '\u{3400}'..='\u{9fff}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ffef}')
}

/// The value that begins at the start of `rest`, as a length in bytes: up to the closing quote, else to the next space or
/// Japanese character.
fn value_len(rest: &str) -> Option<usize> {
    const CUT: [char; 6] = [';', ',', '&', '|', '"', '\''];
    let end = rest.find(|c: char| c.is_whitespace() || japanese(c)).unwrap_or(rest.len());
    let word = rest.get(..end)?.trim_end_matches(['.', ',', ';', ')', '|', '`', '*', '"', '\'', '」', '”', '。', '、']);
    let head = word.split(CUT).next().unwrap_or(word);
    // `Password=abc;Server=db1` is judged by its first part; `P@ss,w0rd` is one value.
    let judged = if head.len() >= SHORTEST || word.contains('=') { head } else { word };
    (judged.len() >= SHORTEST && shaped(judged)).then_some(word.len())
}

/// Byte ranges of the values in one line.
fn values(line: &str) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut add = |from: usize, to: usize| {
        if from < to && !out.iter().any(|(a, b)| from < *b && *a < to) {
            out.push((from, to));
        }
    };
    for m in rx::all(&KEY_LINE, line).iter().chain(&rx::all(&TOKEN, line)) {
        add(m.start(), m.end());
    }
    for m in rx::all(&PLACED, line) {
        for (from, to) in (1..=3).filter_map(|g| m.group_span(g)) {
            if line.get(from..to).is_some_and(shaped) {
                add(from, to);
            }
        }
    }
    for m in rx::all(&NAMED, line) {
        let mut from = m.end();
        let mut rest = line.get(from..).unwrap_or("");
        let quote = rest.chars().next().filter(|c| "\"'`「“".contains(*c));
        if let Some(quote) = quote {
            from += quote.len_utf8();
            rest = line.get(from..).unwrap_or("");
            let close = match quote {
                '「' => '」',
                '“' => '”',
                other => other,
            };
            rest = rest.find(close).and_then(|i| rest.get(..i)).unwrap_or(rest);
        }
        // Quoted text with spaces is judged by its first word and masked whole.
        let Some(size) = value_len(rest) else { continue };
        let size = if quote.is_some() { rest.len() } else { size };
        let value = rest.get(..size).unwrap_or("");
        // A number alone is a password, but a token count or a limit after any other name or words in between.
        let password = m.group_span(1).is_some() && m.group_str(2).is_empty();
        if password || value.contains(|c: char| c.is_ascii_alphabetic()) {
            add(from, from + size);
        }
    }
    out.sort_unstable();
    out
}

/// The text with every value masked, and the 1-based lines that held one. The number of lines stays.
pub fn mask(text: &str) -> (String, Vec<usize>) {
    /// Longest private key block, in lines.
    const LONGEST: usize = 400;
    let all = splitlines(text, true);
    let (mut out, mut lines, mut until) = (String::with_capacity(text.len()), Vec::new(), 0);
    for (i, line) in all.iter().enumerate() {
        let body = line.trim_end_matches(['\r', '\n']);
        if i >= until && rx::hit(&KEY_BEGIN, body) {
            // A private key block: every line of it, up to its end; without an end, up to an empty line.
            let block = all.iter().skip(i).take(LONGEST);
            let size = block.clone().position(|l| rx::hit(&KEY_END, l)).map(|n| n + 1);
            until = i + size.or_else(|| block.clone().position(|l| l.trim().is_empty())).unwrap_or_else(|| block.count());
        }
        if i < until {
            if !body.trim().is_empty() {
                lines.push(i + 1);
                out.push_str(MASK);
            }
        } else {
            let found = values(body);
            let mut at = 0;
            for (from, to) in &found {
                out.push_str(body.get(at..*from).unwrap_or(""));
                out.push_str(MASK);
                at = *to;
            }
            out.push_str(body.get(at..).unwrap_or(""));
            if !found.is_empty() {
                lines.push(i + 1);
            }
        }
        out.push_str(line.get(body.len()..).unwrap_or(""));
    }
    (out, lines)
}

/// Every string of a JSON value masked in place; true when one changed.
pub fn mask_json(value: &mut Value) -> bool {
    match value {
        Value::String(text) => {
            let (masked, lines) = mask(text);
            if !lines.is_empty() {
                *text = masked;
            }
            !lines.is_empty()
        }
        Value::Array(items) => items.iter_mut().fold(false, |any, v| mask_json(v) | any),
        Value::Object(map) => map.values_mut().fold(false, |any, v| mask_json(v) | any),
        _ => false,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod tests {
    use super::mask;

    fn lines(text: &str) -> Vec<usize> {
        mask(text).1
    }

    #[test]
    fn values_are_found_and_masked() {
        // Made-up values, put together here so that no scanner takes them for real ones.
        let token = format!("{}{}", "ghp_", "a1B2".repeat(9));
        let (text, found) = mask(&format!("# Notes\r\ntoken {token} here\npassword: abc123xyz789\nend"));
        assert_eq!(text, "# Notes\r\ntoken [MASKED] here\npassword: [MASKED]\nend");
        assert_eq!(found, [2, 3]);
        for (prefix, tail) in [("github_pat_", "a1B2_"), ("xoxb-", "12ab-"), ("sk-", "a1B2-"), ("sk-proj-", "a1B2-"), ("glpat-", "a1B2-"), ("npm_", "a1B2c"),
            ("AIza", "a1B2c"), ("sk_live_", "a1B2c")] {
            assert_eq!(lines(&format!("{prefix}{}", tail.repeat(7))), [1], "{prefix}");
        }
        assert_eq!(lines(&format!("id {}{}", "AKIA", "A1B2C3D4E5F6G7H8")), [1]);
        for line in [
            "\"password\": \"s3cret-value\"", "| Password: S3cretValue |", "API_KEY=0123456789abcdef", "db_password = 'pa55w0rd!'",
            "Mật khẩu: Kho2024abc", "Mật khẩu mặc định: Kho@2024abc", "mat khau wifi: Kho2024abc", "password (default): Kho2024abc",
            "Password for staging: Kho2024abc", "| Password | Kho2024abc |", "パスワードは「Kho2024abc」です", "passphrase: Kho2024abc",
            "DB_PASSWORD_PROD=Kho2024abc", "secret_key_base: 0a1b2c3d4e5f",
            "curl -u admin:Kho2024abc https://a.example/x", "Authorization: Basic YWRtaW46S2hvMjAyNA==", "Password: 1234567890",
            "パスワード：Kho2024abc", "**password**: Kho2024abc", "access_token=abcdefghijklmn0p",
        ] {
            assert_eq!(lines(line), [1], "{line}");
            assert!(mask(line).0.contains("[MASKED]"), "{line}");
        }
    }

    #[test]
    fn a_private_key_block_is_masked_whole() {
        let text = format!("a\n{0}BEGIN RSA PRIVATE KEY{0}\nMIIB\nAbCd\n{0}END RSA PRIVATE KEY{0}\nb\n", "-----");
        assert_eq!(mask(&text), ("a\n[MASKED]\n[MASKED]\n[MASKED]\n[MASKED]\nb\n".to_owned(), vec![2, 3, 4, 5]));
        let open = format!("{0}BEGIN PRIVATE KEY{0}\nMIIB\n\nprose\n", "-----");
        assert_eq!(mask(&open).1, [1, 2]);
        assert_eq!(lines(&format!("{}learn-style-estimator-names", "sk-")), [0usize; 0]);
        assert_eq!(lines(&format!("Such a file begins with {0}BEGIN PRIVATE KEY{0} and\nmore prose", "-----")), [0usize; 0]);
        let headers = format!("{0}BEGIN PGP PRIVATE KEY BLOCK{0}\n\nlQOY\n{0}END PGP PRIVATE KEY BLOCK{0}\nb\n", "-----");
        assert_eq!(mask(&headers).1, [1, 3, 4]);
        let one = format!("\"key\": \"{0}BEGIN PRIVATE KEY{0}\\n{1}\\n{0}END PRIVATE KEY{0}\"", "-----", "MIIB".repeat(8));
        assert_eq!(mask(&one).0, "\"key\": \"[MASKED]");
    }

    #[test]
    fn a_password_in_an_address_is_masked() {
        let address = |word: &str| format!("postgres://admin:{word}{}db.example.com:5432/app", '@');
        assert_eq!(mask(&address("Kho2024abc")).0, address("[MASKED]"));
        assert_eq!(lines(&address("password")), [0usize; 0]);
    }

    #[test]
    fn a_value_is_masked_to_its_end() {
        for (line, masked) in [
            ("password: Abcdefgh1;TailSecret77", "password: [MASKED]"),
            ("token: \"quoted'Inner99secret\" # note", "token: \"[MASKED]\" # note"),
            ("password: P@ss,w0rd1234567 here", "password: [MASKED] here"),
            ("Password=Kho2024abc;Server=db1", "Password=[MASKED]"),
            ("password: Kho2024abc.", "password: [MASKED]."),
        ] {
            assert_eq!(mask(line).0, masked, "{line}");
        }
    }

    #[test]
    fn a_value_that_touches_japanese_or_vietnamese_text_is_found() {
        // `\b` sees no border between a letter of another script and an ASCII one.
        for (prefix, tail) in [("ghp_", "a1B2c"), ("github_pat_", "a1B2_"), ("sk-", "a1B2-"), ("AIza", "a1B2c"), ("xoxb-", "12ab-")] {
            let token = format!("{prefix}{}x", tail.repeat(7));
            for (before, after) in [("キーは", "です"), ("鍵", "。"), ("khoá", "ở đây"), ("mã", "")] {
                assert_eq!(mask(&format!("{before}{token}{after}")).0, format!("{before}[MASKED]{after}"), "{before}{prefix}");
            }
        }
        let key = format!("{}{}", "AKIA", "A1B2C3D4E5F6G7H8");
        assert_eq!(mask(&format!("鍵{key}です")).0, "鍵[MASKED]です");
        for (line, masked) in [
            ("ヘッダーBearer a1B2c3D4e5F6g7H8i9です", "ヘッダーBearer [MASKED]です"),
            ("mãBasic YWRtaW46S2hvMjAyNA==", "mãBasic [MASKED]"),
            ("本番のpassword: Kho2024abcです", "本番のpassword: [MASKED]です"),
            ("パスワードはKho2024abcです。", "パスワードは[MASKED]です。"),
            ("パスワード：Kho2024abc（本番）", "パスワード：[MASKED]（本番）"),
            ("password=Kho2024abc、user=admin", "password=[MASKED]、user=admin"),
        ] {
            assert_eq!(mask(line).0, masked, "{line}");
        }
    }

    #[test]
    fn a_value_that_only_begins_like_a_name_is_still_found() {
        // Put together at run time, like the values above.
        let tail = "Kho2024abc";
        for value in ["password2024", "Password123", "newPassword1", "varchar2024abc", "checkPassword2024", "accessToken20x"] {
            assert_eq!(lines(&format!("password: {value}")), [1], "{value}");
        }
        for (before, after) in [("sha256:", ""), ("sha256-", ""), ("md5(", ")"), ("encodeBase64(", ")"), ("", "(255)"), ("refresh_token_v2", ""), ("#/", "")] {
            assert_eq!(lines(&format!("password: {before}{tail}{after}")), [1], "{before}{after}");
        }
    }

    #[test]
    fn prose_and_placeholders_are_not_secrets() {
        for line in [
            "password: [MASKED]", "password: <your password>", "password: ${DB_PASSWORD}", "password: ********", "password = xxxxxxxx",
            "Password: required", "Password: minimum 12 characters", "token: see the vault", "password: your-password-here",
            "a risk-assessment-procedure-2024-document", "task-list-for-the-release-2024-12-22",
            "Password: must-contain-uppercase letters, digits", "パスワード: 8文字以上で入力してください", "Mật khẩu: tối-thiểu-12-ký-tự",
            "The token: authentication is described below", "password: bcrypt-hashed", "secret=REDACTED_VALUE", "pwd: ~/projects/kit1",
            "Mật khẩu: KhôngĐượcĐểTrống", "パスワードは12文字以上です", "パスワード：password-policyを参照", "ログイン Basic認証を使う", "| Password | required | 8-64 |", "password: 12-characters-minimum", "Token limit: 200000000",
            "token: Bearer-token-string", "Basic understanding is enough",
            "password is required for 2024", "token count is 1234567890",
            // A type, a digest, a function or field name: it says what the value is, it is not the value.
            "| password | varchar(255) | stored as a hash |", "| `password` | `NVARCHAR2(64)` | column |", "| api_key | varchar(64) |",
            "| secret | base64url | |", "| password | validatePassword2 | function name |", "password: validatePassword2()",
            "Mật khẩu: validatePassword2", "パスワード: checkPassword2", "token: accessToken2", "token: refresh_token_v2",
            "api_key: x-api-key-v2", "token: HMAC-SHA256", "password: sha256-hash", "password: PBKDF2-HMAC", "password: argon2id-hash",
            "password: md5(password)", "password: sha256(password)", "password = decodeBase64(raw)", "token: OAuth2TokenService",
            "token: #/components/schemas/Token",
            "password = os.environ.get", "token = settings.auth_token", "password: getpass()", "the password policy", "secret: https://a.example/x",
        ] {
            assert_eq!(lines(line), [0usize; 0], "{line}");
        }
    }
}
