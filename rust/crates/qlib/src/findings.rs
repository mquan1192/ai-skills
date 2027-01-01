//! The open items and findings of a review report, for the report checkers of q-review and the review ticket of q-flow.
//!
//! Structure comes first: the status column of a table, the words right after an item ID or a separator, the severity
//! cell or label, the heading above. A word somewhere in a sentence decides nothing. What the text does not settle is a
//! doubt: the caller names the line and leaves it to a person.

use crate::err::QErr;
use crate::re::{Match, Re, StaticRe, flags};
use crate::{re_static, text, verdict};

/// A line of the report with its number; the first one is 1.
pub type Line<'a> = (usize, &'a str);

// `src/a.rs:3`, `src/a.rs(3)`, `src/a.rs (dòng 2)`, `src/a.rs line 2`, `src/a.rs の 2 行目`, `line 2 of src/a.rs`, `| src/a.rs | L2-L5 |`
re_static!(PLACE, r"(?:[^\s:：|`]*[./\\][^\s:：|`]*|\w*file)`?[:：]\d+|(?:[/\\][\w\-]+\.[A-Za-z]\w*|\w\.(?:rs|py|js|ts|tsx|jsx|cs|go|java|kt|c|h|cc|cpp|md|txt|sql|html|css|json|ya?ml|toml|sh|ps1|rb|php|swift|vue|xml))`?\s?[(（]\s*L?\d+(?:\s*[-–,]\s*L?\d+)*\s*[)）]|(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z]|\w*file\b)[^|\n]{0,20}?(?:\bL\d+|\b(?:lines?|dòng)\s*\d+|\d+\s*行)|(?:\blines?|\bdòng)\s*\d+[^|\n]{0,20}?(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z]|\w*file\b)|(?:\w\.[A-Za-z]\w+|[/\\][\w\-]+\.[A-Za-z])`?\s*\|\s*`?L?\d+(?:\s*[-–]\s*L?\d+)?`?\s*\||\w\.\w+[^|\n]*?\bL\d+", flags::I);
re_static!(RULE_ROW, r"^[\s|:\-]*-{3,}[\s|:\-]*$", 0);
re_static!(HEAD, r"^\s*#{1,6}\s+(.+)$", 0);

// ---- the state of an item ----

// Columns of a table: the state now, the state before, one of several rounds, the item itself.
re_static!(NOW_HEAD, r"^\W*(?:(?:final\s+|current\s+|new\s+)?(?:verdict|status|result|state|outcome|assessment)|now|current|after|met|pass(?:ed)?|done|ok|kết\s+(?:luận|quả)|trạng\s+thái|tình\s+trạng|đánh\s+giá|mức\s+đạt|đạt|(?:lần|vòng)\s+này|hiện\s+(?:tại|nay)|nay|sau(?:\s+khi\s+sửa)?|判定|結果|状態|状況|対応状況|評価|今回|現在|修正後|合否|充足)\W*$", flags::I);
re_static!(ROUND_HEAD, r"^\W*(?:round|vòng|lần)\s*\d+\W*$|^\W*第?\d+\s*(?:回目?|次)\W*$", flags::I);
re_static!(ITEM_HEAD, r"requirement|acceptance|criteri|\bitem|yêu\s+cầu|tiêu\s+chí|\bmục\b|điều\s+kiện|要件|要求|条件|基準|項目|^\W*(?:ac|req|finding|earlier\s+finding)\W*$", flags::I);
re_static!(ITEM_CELL, r"^\W*(?:AC|REQ|FR|NFR|US|UC|BR|CR|DR|TC|R|F)[-_ ]?\d+(?:[.\-]\d+)*(?!\w)", 0);
// An item named in a line: at its start, or after the end of the part before.
re_static!(ITEM_AT, r"(?:^|[;；。、,，.]\s*)[\W_]*((?:AC|REQ|FR|NFR|US|UC|BR|CR|DR|TC|R|F)[-_ ]?\d+(?:[.\-]\d+)*)(?!\w)", 0);
re_static!(BULLET, r"^\s*(?:[-*+・•●◦]\s|・|\d+[.)、]\s)\s*(?:\[([ xX])\]\s*)?", 0);
// What stands between the name of an item and its state.
re_static!(SEP, r"\s*(?:[:：](?!:)|→|⇒|->|=>|\s[–—-](?=\s)|[–—]|[,;，、；](?=\s?))\s*", 0);
re_static!(LINK, r"^\s*(?:(?:is|are|remains?|still|now|vẫn|còn|đang|nay|hiện)\s+)*(?:は|が)?\s*", flags::I);
re_static!(OPEN, r"^\W*(?:(?:still\s+|yet\s+)?not\s+(?:yet\s+)?(?:met|fixed|satisfied|fulfilled|done|implemented|resolved|closed)|(?:partly|partially)(?:\s+(?:met|done|fixed|satisfied|implemented|fulfilled))?|partial|(?:met|done|fixed)\s+(?:partly|partially|in\s+part|only\s+in\s+part)|unmet|unfixed|unresolved|still\s+open|(?:không|chưa)\s+(?:được\s+)?(?:đạt|sửa|xử\s+lý|xong|làm|đáp\s+ứng|đóng)|(?:mới\s+)?(?:đạt|sửa|đáp\s+ứng|xử\s+lý|làm)\s+(?:được\s+)?một\s+phần|未達成?|未(?:修正|対応|解決|実装|充足)|一部(?:未達成?|達成|対応|修正|のみ)|部分的?(?:に)?(?:達成|対応|修正)?|不適合|不合格)", flags::I);
re_static!(WEAK, r"^\W*(?:fail(?:ed|s)?|ng|not\s+ok|incomplete|needs?\s+(?:a\s+)?(?:fix|work|changes?)|to\s+be\s+fixed|(?:cần|phải)\s+sửa|要(?:修正|対応)|否)", flags::I);
// Only in the column of the state.
re_static!(WEAK_WIDE, r"^\W*(?:open|missing|absent|no|còn\s+(?:mở|lỗi)|thiếu|lỗi|to[\s-]?do\b|later\b|pending\b|chưa\W*$|👎|保留|未着手)", flags::I);
re_static!(GOOD, r"^\W*(?:met|pass(?:ed)?|ok|yes|done|fixed|closed|resolved|satisfied|fulfilled|withdrawn|dropped|đạt|đã\s+(?:đạt|sửa|xong|xử\s+lý|đóng)|qua|達成|適合|合格|充足|修正済み?|対応済み?|解決済み?|解消(?:済み?)?|完了|問題なし)", flags::I);
// What may follow such a word where a sentence may stand: the end, a mark, a place, a reason.
re_static!(FOLLOW, r"^(?:\W*$|\s*(?:[:：](?!:)|[,，、。;；(（)）\[\]–—→|]|\.(?!\w)|<br)|\s+-|\s+[`'\x22(\[]?\S*\w[./\\#]\w|\s+(?:because|since|as|yet|in|at|for|when|with|without|vì|do|ở|tại|với)\b)", flags::I);
re_static!(NUMBER, r"^\s*[:：=]?\s*(?:\d|none\b|không\s*(?:$|[,.;])|なし)", flags::I);
re_static!(BEFORE_NOW, r"(?:→|⇒|->|=>|\bnow\b|\bnay\b|今回|現在|その後)\W*(?:is\s+|は\s*|đã\s+)?(?:met|pass(?:ed)?|ok|fixed|done|đạt|sửa|達成|修正済|合格|解消|✅)", flags::I);
re_static!(EXCEPT, r"\b(?:but|except|apart\s+from|nhưng|ngoại\s+trừ|trừ|tuy\s+nhiên)\b|ただし|但し|を除く|以外", flags::I);
re_static!(EARLIER, r"\b(?:before|previous(?:ly)?|earlier|former(?:ly)?|old|expected|was|round\s*\d+|(?:lần|vòng)\s+(?:trước|\d+)|trước(?:\s+đây)?|ban\s+đầu)\b|前回|以前|修正前|当初|期待|第?\d+\s*(?:回目|次)", flags::I);
re_static!(TAIL, r"\s(not\s+met|unmet|partly|partially\s+met|not\s+fixed|không\s+đạt|chưa\s+đạt|chưa\s+sửa|未達成?|未修正)\W*$", flags::I);
re_static!(NO, r"\b(?:no|nothing|none|never|không|chưa)\b", flags::I);
re_static!(CASE, r"\b(?:if|when(?:ever)?|says?|claims?|nếu|khi|cho\s+rằng)\b|場合|とき", flags::I);
// `AC-2 is not met` inside a sentence.
re_static!(IN_TEXT, r"(?:AC|REQ|FR|NFR|US|UC|BR|CR|DR)[-_ ]?\d+(?:[.\-]\d+)*\s+(?i:(?:is|are|remains?|still|vẫn|còn)\s+)?(?i:not\s+(?:yet\s+)?(?:met|fixed)|unmet|không\s+đạt|chưa\s+đạt|chưa\s+sửa)|(?:AC|REQ|CR)[-_ ]?\d+\s*[はが]\s*未(?:達|修正|対応)", 0);

// ---- the severity of a finding ----

// The first two are levels by themselves; the third ones are such only with a place in the files next to them.
re_static!(LEVEL_CELL, r"^\W*(?:(critical|blockers?|blocking|nghiêm\s+trọng|重大|致命的?)|(major)|(high(?:est)?|p0|sev-?[01]|severe|fatal|must[\s\-]+fix|cao|phải\s+sửa|高|要修正|必須))(?:\W*$|\s*[(（/])", flags::I);
re_static!(LOW_CELL, r"^\W*(?:(medium|moderate|important|trung\s+bình|中)|(minor|low|info|trivial|nit|nhẹ|thấp|軽微|低))(?:\W*$|\s*[(（/])", flags::I);
re_static!(MINOR_WORD, r"\b(?:minor|nit|nhẹ)\b|軽微", flags::I);
re_static!(SEVERITY_HEAD, r"severity|\blevel\b|mức|重大度|重要度|深刻度|レベル", flags::I);
re_static!(MEANING_HEAD, r"meaning|definition|description\s+of|explanation|example|when\s+to|ý\s+nghĩa|định\s+nghĩa|giải\s+thích|ví\s+dụ|意味|定義|説明|例", flags::I);
// A finding in a line: `- Critical: src/a.rs:3 …`, `**Major** src/a.rs:3`, `1. [CRITICAL] …`, `CR-01 (Major): …`, `・重大：…`.
// 1 = a level by itself, 2 = one that needs a place, 3 = what the line says.
re_static!(GRAVE_LINE, r"^\W*(?:\d+\W+)?(?:[A-Z]{1,3}-?\d+\W*)?(?:(?:severity|level|lỗi|mức(?:\s+độ)?|重大度|重要度)\s*[:：]?\W*)?(?:((?:critical|major|blockers?|blocking|nghiêm\s+trọng)\b|(?:重大|致命的)(?:な)?(?:指摘|不具合|問題|欠陥)?)|((?:high|p0|sev-?[01]|severe|fatal|must[\s\-]+(?:be\s+)?fix(?:ed)?|phải\s+sửa|bắt\s+buộc\s+sửa|cao)\b|要修正|必須|高))(?:\s+(?:findings?|issues?|faults?|problems?|errors?|bugs?))?(?:\s*[(（]\s*\d+\s*件?\s*[)）])?(?:[\])）*_`]*\s*[:：|]|[\])）*_`]+|\s+[–—-])[\])）*_`]*\s*(.*)$", flags::I);
// `- src/a.rs:3 wrong sign (Critical)`; and a level in capitals somewhere in a sentence.
re_static!(GRAVE_TAG, r"[(（\[]\s*(?:critical|major|blocker|nghiêm\s+trọng|重大)\s*[)）\]]", flags::I);
re_static!(GRAVE_WORD, r"\b(?:Critical|CRITICAL|Major|MAJOR|Blocker|BLOCKER)\b(?!\s+(?:paths?|versions?|changes?|releases?)\b)|\b[Nn]ghiêm trọng\b|重大な(?:指摘|不具合|問題|欠陥)", 0);
// `- Severity: Critical` with the place on another line. 1 = what follows on this one.
re_static!(GRAVE_LABEL, r"^\W*(?:severity|level|mức(?:\s+độ)?|重大度|重要度|深刻度)\W*[:：]\W*(?:critical|major|blocker|nghiêm\s+trọng|重大|致命的)\W*(?:$|[,;、]\s*(.*)$)", flags::I);
// `Critical: none. Major: src/a.rs:3 …`: each level of the line. 1 = a level that stops a PASS.
re_static!(LEVEL, r"(?<!\w)(?:(critical|major|blockers?|nghiêm\s+trọng|重大)|important|minor|high|medium|low|trung\s+bình|nhẹ|軽微|中|低)(?!\w)[*_`]*\s*[:：]", flags::I);
// `Findings: 0 Critical, 1 Major`, `Critical 1, Major 0`; and the count in it that is not 0.
re_static!(COUNTS, r"^\W*(?:(?:open\s+)?(?:findings?|counts?|summary|total|phát\s+hiện|lỗi|tổng|指摘|件数)\b[^|]*?[:：]\s*)?(?:\d+\s+(?:critical|major|blockers?|(?:lỗi\s+)?nghiêm\s+trọng)\b|(?:(?:critical|major|blockers?|nghiêm\s+trọng)\b|重大)\s*[:：=]?\s*\d+(?![\w.:]\d)(?![A-Za-z_]))", flags::I);
re_static!(COUNT, r"\b[1-9]\d*\s+(?:critical|major|blockers?|(?:lỗi\s+)?nghiêm\s+trọng)\b|(?:\b(?:critical|major|blockers?|nghiêm\s+trọng)\b|重大)\s*[:：=]?\s*[1-9]\d*(?![\w.:]\d)(?![A-Za-z_])", flags::I);
// A heading that opens the findings of one severity: `### Critical`, `Must fix:`, `## 重大な指摘`.
re_static!(GRAVE_HEAD, r"^\W*(?:\d+(?:\.\d+)*\W*)?(?:(?:các\s+)?lỗi\s+|open\s+)?(?:(?:critical|major|high|blockers?|blocking|must[\s\-]+(?:be\s+)?fix(?:ed)?|nghiêm\s+trọng|(?:phải|cần|bắt\s+buộc)\s+sửa(?:\s+trước\s+khi\s+(?:merge|release))?)(?:\s+(?:(?:and|or|và|と|/|&)\s+)?(?:critical|major|high|severity|blockers?|findings?|issues?|faults?|problems?|errors?|bugs?|before\s+(?:merge|release)))*|(?:重大|致命的)(?:な)?(?:指摘|不具合|問題|欠陥)?(?:事項)?|要修正|必須修正)(?:\s*[(（]\s*\d+\s*件?\s*[)）])?\W*$", flags::I);
// Sections that do not count for the verdict (report-format.md of q-review:code), and lists of what was taken back.
re_static!(APART, r"pre-?existing|dropped|refuted|withdrawn|false\s+(?:alarms?|positives?)|suggestions?|optional|out\s+of\s+scope|legend|definitions?|severity\s+(?:levels?|scale)|^\W*(?:already\s+)?(?:fixed|resolved|closed)\b|có\s+(?:từ\s+)?(?:trước|sẵn)|đã\s+(?:loại|sửa|bác)|gợi\s+ý|ngoài\s+phạm\s+vi|既存|除外|提案|取り下げ|却下|修正済|解決済|対象外", flags::I);
re_static!(LEGEND_HEAD, r"severity|levels?\b|legend|scale|mức|thang|chú\s+giải|重大度|重要度|定義|凡例", flags::I);
re_static!(NOTHING, r"^\W*(?:$|0\b(?!\s+of\b)|0\s*[件個つ]|zero\b|none\b(?!\s+of\b)|nothing\b|nil\b|n/a\b|no\W*$|no\s+(?:\w+\s+)?(?:findings?|issues?|faults?|problems?|criticals?|majors?|blockers?|errors?(?=\W*$|\s*[,.;(]|\s+(?:found|left|seen|were|was)\b))\b|(?:không|chưa)(?:\s+(?:có|còn|thấy|phát\s+hiện|tìm\s+thấy|ghi\s+nhận))*(?:\W*$|\s*[,.;(（])|(?:không|chưa)\s+(?:(?:có|còn|thấy|phát\s+hiện|tìm\s+thấy|ghi\s+nhận)\s+)*(?:lỗi|phát\s+hiện|vấn\s+đề|mục|gì|điểm)\b|(?:特に)?(?:なし|無し)|無\W*$|ゼロ|(?:特に|該当)(?:なし|無し|ありません|ない)|見(?:つかりません|当たりません|つからな)|ありません)", flags::I);
// `(fixed)`, `: Fixed at src/a.rs:3`, `→ đã sửa`, `で修正済み`; "must be fixed" is open.
re_static!(CLOSED, r"(?:^|[(（\[:：→>;,|–—]|[.。]\s|\s-)\W*(?:\d+\s+)?(?:(?:already|all|now|is|was|nay|hiện)\s+)*(?:(?:fixed|closed|resolved|withdrawn|dropped|refuted|not\s+an?\s+(?:fault|bug|issue|problem|error)|false\s+(?:alarm|positive)|pre-?existing|out\s+of\s+scope|đã\s+(?:sửa|đóng|xử\s+lý|bác|loại)|không\s+phải\s+lỗi|có\s+từ\s+trước)\b|取り下げ|誤検知|誤検出|既存)(?!\s*(?:only|partly|in\s+part|một\s+phần))|(?<!未)(?:修正|対応|解決|解消)済", flags::I);
re_static!(STILL_OPEN, r"\b(?:not|partly|isn't)\s+(?:yet\s+)?(?:fixed|closed|resolved)\b|\bstill\s+open\b|chưa\s+(?:sửa|đóng|xử\s+lý)|未(?:修正|対応|解決)", flags::I);

/// Separators of a line that are looked at: a report line has a few, a hostile one thousands.
const MARKS: usize = 50;

/// Static patterns of this module, for the `force_all` test.
pub fn statics() -> Vec<&'static StaticRe> {
    vec![
        &PLACE, &RULE_ROW, &HEAD, &NOW_HEAD, &ROUND_HEAD, &ITEM_HEAD, &ITEM_CELL, &ITEM_AT, &BULLET, &SEP, &LINK, &OPEN, &WEAK, &WEAK_WIDE, &GOOD, &FOLLOW,
        &NUMBER, &BEFORE_NOW, &EXCEPT, &EARLIER, &TAIL, &NO, &CASE, &IN_TEXT, &LEVEL_CELL, &LOW_CELL, &MINOR_WORD, &SEVERITY_HEAD, &MEANING_HEAD, &GRAVE_LINE, &GRAVE_TAG, &GRAVE_WORD,
        &GRAVE_LABEL, &LEVEL, &COUNTS, &COUNT, &GRAVE_HEAD, &APART, &LEGEND_HEAD, &NOTHING, &CLOSED, &STILL_OPEN,
    ]
}

fn re(pattern: &'static StaticRe) -> Result<&'static Re, QErr> {
    pattern.try_get().map_err(Clone::clone)
}

/// Does the text name a place in a file?
pub fn has_place(s: &str) -> Result<bool, QErr> {
    Ok(re(&PLACE)?.is_match(s))
}

/// A line that says something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    pub line: usize,
    pub text: String,
    /// A row of a table.
    pub row: bool,
}

impl Hit {
    /// `line 3: 'the first words'`, for a message.
    pub fn shown(&self) -> String {
        format!("line {}: '{}'", self.line, shown(&self.text))
    }
}

/// The first words of a line, for a message.
pub fn shown(line: &str) -> String {
    let line = text::split_ws(line).join(" ");
    let cut = text::slice(&line, 0, Some(80));
    if cut.len() < line.len() { format!("{cut}...") } else { line }
}

/// What a report still holds open.
#[derive(Debug, Default)]
pub struct Open {
    /// Requirements, acceptance items and earlier findings that are not done.
    pub unmet: Vec<Hit>,
    /// Critical and Major findings (and what other words name as such) that nobody closed.
    pub graves: Vec<Hit>,
    /// Lines that may be one of the two.
    pub doubts: Vec<Hit>,
    /// A row `| Verdict | … |`: the text of its second cell.
    pub verdicts: Vec<Hit>,
}

/// What a cell, or the words after the name of an item, say about its state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Say {
    Good,
    /// Good, but with an exception.
    But,
    /// `FAIL`, `NG`, a cross: a state only when the thing beside it is an item.
    Weak,
    Open,
}

/// `state` = the text is the cell of a state column: the word alone decides, whatever follows it.
fn say(s: &str, state: bool) -> Result<Option<Say>, QErr> {
    let follow = re(&FOLLOW)?;
    let fits = |m: &Match<'_>| {
        let rest = s.get(m.end()..).unwrap_or_default();
        let ascii = m.as_str().ends_with(|c: char| !('\u{3000}'..='\u{9fff}').contains(&c));
        if state { !(ascii && rest.starts_with(|c: char| c.is_alphanumeric() || c == '_')) } else { follow.is_match(rest) }
    };
    let hit = |p: &'static StaticRe| -> Result<bool, QErr> { Ok(re(p)?.match_start(s).is_some_and(|m| fits(&m))) };
    if let Some(m) = re(&OPEN)?.match_start(s).filter(fits) {
        let rest = s.get(m.end()..).unwrap_or_default();
        if re(&NUMBER)?.is_match(rest) {
            return Ok(None);
        }
        return Ok(Some(if re(&BEFORE_NOW)?.is_match(rest) { Say::Good } else { Say::Open }));
    }
    if hit(&GOOD)? {
        return Ok(Some(if re(&EXCEPT)?.is_match(s) { Say::But } else { Say::Good }));
    }
    if hit(&WEAK)? || state && hit(&WEAK_WIDE)? {
        let turned = re(&BEFORE_NOW)?.is_match(s);
        return Ok(Some(if turned { Say::Good } else { Say::Weak }));
    }
    let bare = s.trim_matches(|c: char| c.is_whitespace() || "*_`~\u{fe0f}".contains(c));
    let mut chars = bare.chars();
    let first = chars.next().unwrap_or(' ');
    // a mark of its own, or with a remark behind it
    let alone = chars.next().is_none_or(|c| state && !c.is_alphanumeric());
    Ok(match first {
        '❌' | '✗' | '✘' | '✖' | '✕' | '×' if alone => Some(Say::Weak),
        '✅' | '✔' | '✓' | '☑' | '○' | '◯' | '〇' | '⭕' | '◎' if alone => Some(Say::Good),
        _ => None,
    })
}

/// The cells of a row. `\|` is a pipe inside a cell.
fn cells(line: &str) -> Vec<&str> {
    let row = text::strip(line);
    let row = row.strip_prefix('|').unwrap_or(row);
    let row = if row.ends_with("\\|") { row } else { row.strip_suffix('|').unwrap_or(row) };
    let (mut from, mut out) = (0, Vec::new());
    for (at, _) in row.match_indices('|') {
        if !row.get(..at).is_some_and(|s| s.ends_with('\\')) {
            out.push(text::strip(row.get(from..at).unwrap_or_default()));
            from = at + 1;
        }
    }
    out.push(text::strip(row.get(from..).unwrap_or_default()));
    out
}

/// The columns that give the state now. Of several rounds only the last one does.
fn state_columns(head: &[&str]) -> Result<Vec<usize>, QErr> {
    let (now, round) = (re(&NOW_HEAD)?, re(&ROUND_HEAD)?);
    let mut found: Vec<usize> = head.iter().enumerate().skip(1).filter(|(_, c)| now.is_match(c)).map(|(i, _)| i).collect();
    if found.is_empty() {
        found.extend(head.iter().rposition(|c| round.is_match(c)));
    }
    Ok(found)
}

/// Is the item of this row not done? `But` = look at it.
fn row_state(row: &[&str], head: Option<&[&str]>) -> Result<Say, QErr> {
    for c in row {
        if re(&LOW_CELL)?.is_match(c) {
            return Ok(Say::Good);
        }
    }
    let id = re(&ITEM_CELL)?;
    let named = row.iter().take(2).any(|c| id.is_match(c));
    let item_head = re(&ITEM_HEAD)?;
    let weak = |known: bool| if known { Say::Open } else { Say::But };
    if let Some(head) = head {
        let known = named || head.iter().any(|c| item_head.is_match(c));
        let mut all = Vec::new();
        for cell in state_columns(head)?.into_iter().filter_map(|at| row.get(at)) {
            // `FAIL C07: ...` is output unless an item stands beside it
            all.extend(say(cell, true)?.filter(|s| known || *s != Say::Weak || matches!(say(cell, false), Ok(Some(_)))));
        }
        if let Some(worst) = [Say::Open, Say::Weak, Say::But, Say::Good].into_iter().find(|s| all.contains(s)) {
            return Ok(if worst == Say::Weak { weak(known) } else { worst });
        }
    }
    let earlier = re(&EARLIER)?;
    let mut good = false;
    for (i, cell) in row.iter().enumerate().skip(1) {
        if head.and_then(|h| h.get(i)).is_some_and(|h| earlier.is_match(h)) {
            continue;
        }
        match say(cell, false)? {
            Some(Say::Open) => return Ok(if good { Say::But } else { Say::Open }),
            Some(Say::Weak) if named && !good => return Ok(Say::Open),
            Some(Say::But) => return Ok(Say::But),
            Some(Say::Good) => good = true,
            _ => {}
        }
    }
    Ok(Say::Good)
}

/// What a line outside a table says about the item it names; `None` = it names none, or no state.
fn line_state(line: &str) -> Result<Option<Say>, QErr> {
    if line.trim_end().ends_with(['?', '？']) || re(&MINOR_WORD)?.is_match(line) {
        return Ok(None);
    }
    let bullet = re(&BULLET)?.match_start(line);
    let unticked = bullet.as_ref().is_some_and(|m| m.group(1) == Some(" "));
    let body = line.get(bullet.as_ref().map_or(0, Match::end)..).unwrap_or_default().replace("**", "").replace('`', "");
    let sep = re(&SEP)?;
    let link = re(&LINK)?;
    let ids: Vec<(usize, usize)> = re(&ITEM_AT)?.find_iter(&body).iter().filter_map(|m| m.group_span(1)).collect();
    let (earlier, no, tail) = (re(&EARLIER)?, re(&NO)?, re(&TAIL)?);
    let named = ids.first().is_some_and(|(at, _)| !body.get(..*at).unwrap_or_default().contains(char::is_alphanumeric));
    if !named {
        // `- rounding: Not met (src/a.rs:3)`: only a word that cannot be anything else
        for m in sep.find_iter(&body).iter().take(MARKS).filter(|m| !m.as_str().contains([',', ';', '，', '、', '；'])) {
            let label = body.get(..m.start()).unwrap_or_default();
            if earlier.is_match(label) {
                return Ok(None);
            }
            match say(body.get(m.end()..).unwrap_or_default(), false)? {
                Some(Say::Open) => return Ok(Some(if bullet.is_some() { Say::Open } else { Say::But })),
                Some(Say::Good | Say::But) => return Ok(None),
                _ => {}
            }
        }
        // `… is fine. AC-1 Met, AC-2 Partly (src/a.rs:3)`
        for (at, end) in &ids {
            let rest = body.get(*end..).unwrap_or_default();
            let rest = rest.get(link.match_start(rest).map_or(0, |m| m.end())..).unwrap_or_default();
            let before = body.get(..*at).unwrap_or_default();
            if say(rest, false)? == Some(Say::Open) {
                return Ok(Some(if earlier.is_match(before) || re(&CASE)?.is_match(before) { Say::But } else { Say::Open }));
            }
        }
        let doubt = re(&IN_TEXT)?.search(&body).is_some_and(|m| !earlier.is_match(body.get(..m.start()).unwrap_or_default()));
        return Ok(doubt.then_some(Say::But));
    }
    let crossed = body.trim_start().starts_with(['❌', '✗', '✘', '✖', '✕', '×']);
    let mut worst = None;
    for (i, (_, end)) in ids.iter().enumerate() {
        let to = ids.get(i + 1).map_or(body.len(), |(next, _)| *next);
        let part = body.get(*end..to).unwrap_or_default();
        // the words right after the name, then those after each separator; the first state counts
        let starts = std::iter::once((0, true)).chain(sep.find_iter(part).iter().take(MARKS).map(|m| (m.end(), !m.as_str().contains([',', ';', '，', '、', '；']))).collect::<Vec<_>>());
        let mut found = None;
        for (at, strong) in starts {
            let rest = part.get(at..).unwrap_or_default();
            let rest = rest.get(link.match_start(rest).map_or(0, |m| m.end())..).unwrap_or_default();
            let said = say(rest, false)?.filter(|s| strong || *s != Say::Weak);
            if said.is_some() {
                found = said;
                break;
            }
        }
        if found.is_none() && let Some(m) = tail.search(part) {
            let before = part.get(..m.start()).unwrap_or_default();
            found = (!earlier.is_match(before) && !no.is_match(before)).then_some(Say::Open);
        }
        let said = match found {
            None if crossed => Some(Say::Open),
            Some(Say::Good) if crossed => Some(Say::But),
            None if unticked => Some(Say::But),
            Some(Say::Weak) => Some(Say::Open),
            other => other,
        };
        if said == Some(Say::Open) {
            return Ok(said);
        }
        worst = if said == Some(Say::But) { said } else { worst.or(said) };
    }
    Ok(worst)
}

/// Neither "none" nor a finding that the report calls closed.
fn is_open(said: &str) -> Result<bool, QErr> {
    let closed = re(&CLOSED)?.is_match(said) && !re(&STILL_OPEN)?.is_match(said);
    Ok(!re(&NOTHING)?.is_match(said) && !closed)
}

/// Does the line name an open finding of level Critical or Major? `None` = it names no level.
fn grave_line(line: &str) -> Result<Option<bool>, QErr> {
    if re(&COUNTS)?.is_match(line) && re(&COUNT)?.is_match(line) {
        return Ok(Some(is_open(line)?));
    }
    let Some(m) = re(&GRAVE_LINE)?.search(line) else { return Ok(None) };
    if m.group(1).is_none() {
        return Ok(Some(has_place(m.group_str(3))? && is_open(m.group_str(3))?));
    }
    let parts: Vec<_> = re(&LEVEL)?.find_iter(line).into_iter().collect();
    for (i, part) in parts.iter().enumerate().filter(|(_, p)| p.group(1).is_some()) {
        let end = parts.get(i + 1).map_or(line.len(), Match::start);
        if is_open(line.get(part.end()..end).unwrap_or_default())? {
            return Ok(Some(true));
        }
    }
    Ok(Some(parts.is_empty() && is_open(m.group_str(3))?))
}

/// 0 = Critical or a word like it, 1 = Major, 2 = one that needs a place beside it.
fn level(cell: &str) -> Result<Option<usize>, QErr> {
    Ok(re(&LEVEL_CELL)?.match_start(cell).and_then(|m| (1..=3).find(|g| m.group(*g).is_some())).map(|g| g - 1))
}

/// Is the row a finding of level Critical or Major that is open? The level stands in the column of the severity, or in one
/// of the first three cells.
fn grave_row(row: &[&str], head: Option<&[&str]>) -> Result<Say, QErr> {
    let mut levels = Vec::new();
    for (i, cell) in row.iter().enumerate() {
        levels.extend(level(cell)?.map(|l| (i, l)));
    }
    let severity = re(&SEVERITY_HEAD)?;
    let column = head.and_then(|h| h.iter().position(|c| severity.is_match(c)));
    // two levels in one row: the head of a table of counts
    let &[(at, rank)] = levels.as_slice() else { return Ok(Say::Good) };
    let meaning = re(&MEANING_HEAD)?;
    if column != Some(at) && at > 2 || head.is_some_and(|h| h.iter().enumerate().any(|(i, c)| i > at && meaning.is_match(c))) {
        return Ok(Say::Good);
    }
    let states = head.map(state_columns).transpose()?.unwrap_or_default();
    let (mut said, mut closed, mut place) = (false, false, false);
    for (i, cell) in row.iter().enumerate().filter(|(i, _)| *i != at) {
        // before the level, without a head that names it: a number, an ID, a place
        said |= (i > at || column == Some(at) && i > 0) && !re(&NOTHING)?.is_match(cell);
        place |= has_place(cell)?;
        closed |= re(&CLOSED)?.is_match(cell) && !re(&STILL_OPEN)?.is_match(cell);
        closed |= (states.contains(&i) || cell.chars().count() < 12) && say(cell, true)? == Some(Say::Good);
    }
    Ok(if (said && rank < 2 || place) && !closed { Say::Open } else { Say::Good })
}

/// The levels that a line or a row without a place explains: 0 = high, 1 = middle, 2 = low.
fn explained(line: &str) -> Result<Option<usize>, QErr> {
    if has_place(line)? {
        return Ok(None);
    }
    let body = line.get(re(&BULLET)?.match_start(line).map_or(0, |m| m.end())..).unwrap_or_default();
    let first = if body.trim_start().starts_with('|') { cells(body).first().copied().unwrap_or_default().to_owned() } else {
        let Some((label, rest)) = body.split_once([':', '：', '=', '–', '—']) else { return Ok(None) };
        if re(&NOTHING)?.is_match(rest) || rest.trim_start().starts_with(|c: char| c.is_ascii_digit()) {
            return Ok(None);
        }
        label.to_owned()
    };
    if let Some(l) = level(&first)? {
        return Ok(Some(l.min(1)));
    }
    Ok(re(&LOW_CELL)?.match_start(&first).map(|m| if m.group(1).is_some() { 1 } else { 2 }))
}

/// Lines of a legend: three or more that follow each other, name a high, a middle and a low level, and no place.
fn legend(lines: &[Line<'_>]) -> Result<Vec<usize>, QErr> {
    let (mut found, mut run) = (Vec::new(), Vec::new());
    let mut close = |run: &mut Vec<(usize, usize)>| {
        if [0, 1, 2].iter().all(|l| run.iter().any(|(_, x)| x == l)) {
            found.extend(run.iter().map(|(n, _)| *n));
        }
        run.clear();
    };
    for (n, line) in lines.iter().filter(|(_, l)| !text::strip(l).is_empty()) {
        match explained(line)? {
            Some(l) => run.push((*n, l)),
            None => close(&mut run),
        }
    }
    close(&mut run);
    Ok(found)
}

/// The text of a heading, and whether it is a real one (`#`): a line of bold text and a short line that ends in a colon
/// also open a part.
fn heading(line: &str) -> Result<Option<(&str, bool)>, QErr> {
    if let Some(m) = re(&HEAD)?.search(line) {
        return Ok(m.group(1).map(|h| (h, true)));
    }
    let l = text::strip(line);
    let bold = l.starts_with("**") && l.trim_end_matches([':', '：']).ends_with("**") && l.matches("**").count() == 2;
    let opens = l.ends_with([':', '：']) && text::len(l) <= 60 && !l.starts_with(['|', '>']) && re(&BULLET)?.match_start(line).is_none();
    Ok((bold || opens).then_some((l, false)))
}

/// Read the lines that the reviewer wrote (`verdict::own`), blank ones included.
pub fn read(lines: &[Line<'_>]) -> Result<Open, QErr> {
    let mut res = Open::default();
    let rule = |l: &str| l.contains('|') && RULE_ROW.get().is_some_and(|r| r.is_match(l));
    let legend = legend(lines)?;
    let mut head: Option<Vec<&str>> = None;
    let mut loose = false; // a table without the outer pipes
    // in a section that does not count (of a heading, of a line that opens a part); under a heading of one severity
    let (mut apart, mut part, mut under, mut scale) = (false, false, None, false);
    for (i, &(n, line)) in lines.iter().enumerate() {
        if text::strip(line).is_empty() {
            (head, loose) = (None, false);
            continue;
        }
        let hit = |row| Hit { line: n, text: line.to_owned(), row };
        let rule_next = lines.get(i + 1).is_some_and(|(_, l)| rule(l));
        loose = !text::lstrip(line).starts_with('|') && line.contains('|') && (loose || rule_next);
        if loose || text::lstrip(line).starts_with('|') {
            if rule(line) {
                continue;
            }
            let row = cells(line);
            if rule_next {
                head = Some(row.clone());
                if row.len() > 2 {
                    continue;
                }
            }
            if let &[label, value, ..] = row.as_slice()
                && verdict::lines(&format!("{}: {value}", verdict::bare(label))).iter().any(|s| verdict::fails(&s.text))
            {
                res.verdicts.push(Hit { text: value.to_owned(), ..hit(true) });
                continue;
            }
            let state = row_state(&row, head.as_deref())?;
            let grave = if apart || part || legend.contains(&n) { Say::Good } else { grave_row(&row, head.as_deref())? };
            let placed = |c: &&str| PLACE.get().is_some_and(|r| r.is_match(c));
            let counted = |(i, c): (usize, &&str)| {
                let sev = head.as_ref().and_then(|h| h.get(i)).is_some_and(|h| matches!(level(h), Ok(Some(0 | 1))));
                i > 0 && sev && c.parse::<u32>().is_ok_and(|n| n > 0)
            };
            if state == Say::Open {
                res.unmet.push(hit(true));
            } else if grave == Say::Open || under.is_some() && !apart && !part && row.iter().any(placed) && is_open(line)? {
                res.graves.push(hit(true));
            } else if state == Say::But || !apart && !part && row.iter().enumerate().any(counted) {
                res.doubts.push(hit(true));
            }
            continue;
        }
        // `**Critical** (1)`, `**Minor**: ...`
        if line.trim_start().starts_with("**") {
            under = re(&GRAVE_HEAD)?.is_match(line).then_some(false);
        }
        if let Some((said, real)) = heading(line)? {
            let grave = re(&GRAVE_HEAD)?.is_match(said);
            // a line that opens a part inside a section does not close the section
            if real {
                (apart, part) = (re(&APART)?.is_match(said), false);
            } else {
                part = !grave && re(&APART)?.is_match(said);
            }
            if real || under == Some(false) || grave {
                under = grave.then_some(real);
            }
            if real || !part {
                scale = re(&LEGEND_HEAD)?.is_match(said);
            }
            if grave || real {
                continue;
            }
        }
        // a line that is the verdict ends the findings
        if !verdict::lines(line).is_empty() || verdict::passes(line) && verdict::bare(line).split(' ').count() < 4 {
            under = None;
            continue;
        }
        let state = line_state(line)?;
        if state == Some(Say::Open) {
            if apart || part { &mut res.doubts } else { &mut res.unmet }.push(hit(false));
            continue;
        }
        if apart || part {
            continue;
        }
        if legend.contains(&n) {
            // under its own heading a legend is clear; elsewhere it may be findings without a place
            let high = matches!(explained(line)?, Some(0 | 1));
            res.doubts.extend((!scale && high).then(|| hit(false)));
            continue;
        }
        // a level that stands behind the finding; an item that is met may have one as its priority
        let named = |p: &'static StaticRe| -> Result<bool, QErr> {
            let words = line.split('`').step_by(2).collect::<Vec<_>>().join(" ");
            Ok(state != Some(Say::Good) && re(p)?.is_match(&words) && has_place(line)? && !re(&NO)?.is_match(line) && is_open(line)?)
        };
        let open = if let Some(m) = re(&GRAVE_LABEL)?.match_start(line) {
            // the rest of the finding stands on the lines around it
            let more = lines.iter().skip(i + 1).take(12).take_while(|(_, l)| !text::strip(l).is_empty() && !matches!(heading(l), Ok(Some(_))));
            let mut closed = !m.group_str(1).is_empty() && !is_open(m.group_str(1))?;
            for (_, l) in more {
                closed |= re(&CLOSED)?.is_match(l) && !re(&STILL_OPEN)?.is_match(l);
            }
            !closed
        } else if let Some(open) = grave_line(line)? {
            open && state != Some(Say::Good)
        } else {
            let item = text::strip(line).trim_start_matches(|c: char| c.is_ascii_digit() || "-*+.)・• ".contains(c));
            under.is_some() && (item.len() < text::strip(line).len() || has_place(line)?) && is_open(item)? || named(&GRAVE_TAG)?
        };
        if open {
            res.graves.push(hit(false));
        } else if state == Some(Say::But) || grave_line(line)?.is_none() && named(&GRAVE_WORD)? {
            res.doubts.push(hit(false));
        }
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_compile() {
        assert_eq!(crate::re::force_all(&statics()), Vec::<String>::new());
    }
}
