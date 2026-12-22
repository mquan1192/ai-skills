//! Port of plugins/q-kb/engine/scripts/retrieval.py @32236892fcb5 (RS-09).
//!
//! Query analysis, glossary bridge, trigram candidates and rank fusion. Everything is deterministic and local: no model, no
//! network. What steers the analysis (stop words, glossary files and their column names) comes from the configuration; no
//! project name or path is built in.

use crate::core::{Res, Row, Store, TEXT_FORMAT, decode, fold, json_text, on, owned, query, s, safe_path, strs, texts};
use crate::rx::{self, is_word, push_new};
use crate::vntext;
use qlib::num::round_int;
use qlib::pyjson::{self, Opts, Value};
use qlib::re::StaticRe;
use qlib::text::{casefold, combining, len, lstrip, nfd, slice, splitlines, strip};
use qlib::{obj, re_static};
use rusqlite::{params, params_from_iter};
use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

const RRF_K: usize = 60;
/// Score added per whole query phrase found in a section.
const PHRASE_BONUS: f64 = 15.0;
const LIMIT: i64 = 400;
const COMMON_GLOSSARY: &str = include_str!("data/glossary-common.md");

re_static!(pub CJK, "[぀-ヿ㐀-鿿豈-﫿ｦ-ﾟ]");
re_static!(CELL_SPLIT, r"\s+/\s+|／|\s+—\s+|\s+-\s+|;|；|、");
re_static!(MARKUP, r"\*\*|`|\*");
re_static!(IN_BRACKETS, r"[(（]([^()（）]*)[)）]");
re_static!(SPACES, r"\s+");
re_static!(RULER_LINE, r"^\s*\|?\s*:?-{2,}");
// T-2: the cell is stripped.
re_static!(RULER_CELL, r"^:?-{2,}:?$");
re_static!(TERM, r"[\w./-]+");
re_static!(WORD, r"\w+");
re_static!(DIGITS, r"\d+");
// T-2: a query term holds no line end.
re_static!(FILE_TAIL, r"\.\w+$");

/// The static patterns of this module (R-3).
pub fn statics() -> [&'static StaticRe; 18] {
    [&JA_RUN, &JA_ASKING, &JA_WORD, &JA_KANJI4, &JA_FOUR, &JA_PART, &JA_EMPTY, &CJK, &CELL_SPLIT, &MARKUP, &IN_BRACKETS, &SPACES, &RULER_LINE, &RULER_CELL, &TERM, &WORD, &DIGITS, &FILE_TAIL]
}

fn digits(text: &str) -> bool {
    rx::full(&DIGITS, text).is_some()
}

// ---------------------------------------------------------------- glossary bridge

/// One written form of a term.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Variant {
    pub language: String,
    /// Case-folded, accents kept, one tone-mark position: "bán" and "bản" stay different, "hoà" and "hòa" are equal.
    pub light: String,
    pub folded: String,
}

/// One entry per glossary row: its variants in every language.
pub type Entries = Vec<Vec<Variant>>;

/// Main language of the KB content: vi / en / ja / mixed (default).
fn kb_content(store: &Store) -> &str {
    store.cfg.get("languages").and_then(|l| l.get("kb_content")).and_then(Value::as_str).unwrap_or("mixed")
}

/// True when Latin letters of the text carry accents (the writer typed Vietnamese with accents).
fn has_marks(text: &str) -> bool {
    let latin: String = text.chars().filter(|c| !rx::hit(&CJK, c.encode_utf8(&mut [0; 4]))).collect();
    casefold(text).contains('đ') || nfd(&latin).chars().any(|c| combining(c) != 0)
}

/// Term variants of one table cell: markup removed, parenthesised parts taken apart, then alternatives split.
fn cell_variants(cell: &str) -> Vec<String> {
    let cell = rx::cut(&MARKUP, "", cell);
    let cell = strip(&cell);
    let mut out = Vec::new();
    if matches!(cell, "" | "—" | "-" | "–") {
        return out;
    }
    let outer = rx::cut(&IN_BRACKETS, " ", cell);
    let mut pieces = rx::split(&CELL_SPLIT, &outer);
    for m in rx::all(&IN_BRACKETS, cell) {
        pieces.extend(rx::split(&CELL_SPLIT, m.group_str(1)));
    }
    for piece in pieces {
        let piece = rx::cut(&SPACES, " ", piece);
        let piece = piece.trim_matches([' ', '=', '.', ',', ':', ';', '"', '\'']);
        if !piece.is_empty() {
            push_new(&mut out, piece.to_owned());
        }
    }
    out
}

/// Markdown tables whose header names at least two language columns.
pub fn parse_glossary(text: &str, columns: &Value) -> Entries {
    let mut names: HashMap<String, &str> = HashMap::new();
    for (language, values) in columns.as_object().into_iter().flatten() {
        names.extend(texts(values).into_iter().map(|n| (strip(&fold(n)).to_owned(), language.as_str())));
    }
    let mut entries = Entries::new();
    let mut header: Option<Vec<(usize, &str)>> = None;
    let lines = splitlines(text, false);
    for (i, line) in lines.iter().enumerate() {
        if !lstrip(line).starts_with('|') {
            header = None;
            continue;
        }
        let cells: Vec<&str> = strip(line).trim_matches('|').split('|').map(strip).collect();
        let Some(columns) = &header else {
            let ruled = lines.get(i + 1).is_some_and(|next| rx::hit(&RULER_LINE, next));
            let named = |(j, c): (usize, &&str)| Some((j, *names.get(strip(&fold(c)))?));
            let found: Vec<(usize, &str)> = cells.iter().enumerate().filter_map(named).collect();
            let languages: HashSet<&str> = found.iter().map(|c| c.1).collect();
            header = Some(if ruled && languages.len() >= 2 { found } else { Vec::new() });
            continue;
        };
        if columns.is_empty() || cells.first().is_some_and(|c| rx::hit(&RULER_CELL, c)) {
            continue;
        }
        let mut entry: Vec<Variant> = Vec::new();
        for (j, language) in columns {
            for v in cells.get(*j).map_or_else(Vec::new, |c| cell_variants(c)) {
                let v = Variant { language: (*language).to_owned(), light: vntext::light(&v), folded: fold(&v) };
                if !entry.contains(&v) {
                    entry.push(v);
                }
            }
        }
        if entry.iter().map(|v| &v.folded).collect::<HashSet<_>>().len() >= 2 {
            entries.push(entry);
        }
    }
    entries
}

/// The glossary files that exist: `glossary_paths` of `.qkb/config.json`, then `glossary_files` of `kb.config.json`, the
/// setting of the KB skills (KB-05). The second file belongs to other commands: what is wrong there is passed over here.
fn glossary_files(store: &Store) -> Res<Vec<PathBuf>> {
    let mut out: Vec<PathBuf> = Vec::new();
    for rel in strs(&store.cfg, "glossary_paths") {
        out.push(safe_path(&store.root, rel)?);
    }
    let shared = safe_path(&store.root, "kb.config.json").ok().and_then(|p| qlib::config::read_json(&p).0).unwrap_or_default();
    for path in strs(&shared, "glossary_files").into_iter().filter_map(|rel| safe_path(&store.root, rel).ok()) {
        if !out.contains(&path) {
            out.push(path);
        }
    }
    out.retain(|p| p.is_file());
    Ok(out)
}

/// The rows of one glossary file; none when its text or its columns are not understood (`verify` reports that).
fn glossary_file(path: &Path, columns: &Value) -> Entries {
    let text = std::fs::read(path).ok().and_then(|raw| decode(&raw));
    text.map_or_else(Entries::new, |t| parse_glossary(&t, columns))
}

/// Names people give a language column, folded; read only when `glossary_columns` lists them.
const LANGUAGE_NAMES: [&str; 16] = ["jp", "jpn", "nhat", "tieng nhat", "日本", "和文", "日文", "eng", "anh", "tieng anh", "英語", "英文",
    "vn", "viet", "vie", "ベトナム語"];

/// What `verify` says about the glossary files: those that give no term, and `(file, line, name)` of a column that names a
/// language in a way that is not configured.
pub struct GlossaryGaps {
    pub empty: Vec<PathBuf>,
    pub columns: Vec<(PathBuf, usize, String)>,
}

pub fn glossary_gaps(store: &Store) -> Res<GlossaryGaps> {
    let columns = store.cfg.get("glossary_columns").cloned().unwrap_or_default();
    let known: HashSet<String> =
        columns.as_object().into_iter().flatten().flat_map(|(_, v)| texts(v)).map(|n| strip(&fold(n)).to_owned()).collect();
    let mut gaps = GlossaryGaps { empty: Vec::new(), columns: Vec::new() };
    for path in glossary_files(store)? {
        if glossary_file(&path, &columns).is_empty() {
            gaps.empty.push(path);
            continue;
        }
        let text = std::fs::read(&path).ok().and_then(|raw| decode(&raw)).unwrap_or_default();
        let lines = splitlines(&text, false);
        for (i, pair) in lines.windows(2).enumerate() {
            let [header, ruler] = pair else { continue };
            if !lstrip(header).starts_with('|') || !rx::hit(&RULER_LINE, ruler) {
                continue;
            }
            for name in strip(header).trim_matches('|').split('|').map(strip) {
                let folded = fold(name);
                if !known.contains(strip(&folded)) && LANGUAGE_NAMES.contains(&strip(&folded)) {
                    gaps.columns.push((path.clone(), i + 1, name.to_owned()));
                }
            }
        }
    }
    Ok(gaps)
}

/// Modification time in nanoseconds since 1970, `st_mtime_ns`.
pub fn mtime_ns(meta: &std::fs::Metadata) -> i64 {
    let Ok(at) = meta.modified() else { return 0 };
    let ns = |d: std::time::Duration| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX);
    at.duration_since(std::time::UNIX_EPOCH).map_or_else(|e| -ns(e.duration()), ns)
}

/// Text format, column names and file states (path, size, time): the parsed glossary is valid while this is unchanged. It
/// is compared at every search, so a glossary edited later is used at once and never makes an index stale.
fn glossary_key(store: &Store) -> Res<Value> {
    let columns = store.cfg.get("glossary_columns").map_or_else(String::new, json_text);
    let mut key = vec![Value::from(format!("text {TEXT_FORMAT}")), Value::from(columns)];
    if on(&store.cfg, "common_glossary") {
        let hash = qlib::hash::sha256_hex(COMMON_GLOSSARY.as_bytes());
        key.push(Value::from(vec![Value::from("built-in"), Value::from(hash)]));
    }
    for path in glossary_files(store)? {
        let meta = std::fs::metadata(&path)?;
        let state = vec![Value::from(path.to_string_lossy()), Value::from(meta.len()), Value::from(mtime_ns(&meta))];
        key.push(Value::from(state));
    }
    Ok(Value::from(key))
}

fn parse_all(store: &Store) -> Res<Entries> {
    let columns = store.cfg.get("glossary_columns").cloned().unwrap_or_default();
    let mut out = if on(&store.cfg, "common_glossary") { parse_glossary(COMMON_GLOSSARY, &columns) } else { Vec::new() };
    for path in glossary_files(store)? {
        out.extend(glossary_file(&path, &columns));
    }
    Ok(out)
}

/// The entries kept in the index, when they belong to this key.
fn stored(store: &Store, key: &Value) -> Res<Option<Value>> {
    let cached = store.getmeta("qkb_glossary")?.and_then(|t| pyjson::loads(&t).ok());
    Ok(cached.filter(|c| c.get("key") == Some(key)).and_then(|mut c| c.get_mut("entries").map(Value::take)))
}

/// Called by update: keep the parsed glossary in the index, so that a search does not parse the files again.
pub fn refresh_glossary(store: &Store) -> Res<()> {
    let key = glossary_key(store)?;
    if stored(store, &key)?.is_some() {
        return Ok(());
    }
    let row = |v: &Variant| Value::from(vec![v.language.as_str(), v.light.as_str(), v.folded.as_str()]);
    let entries: Vec<Value> = parse_all(store)?.iter().map(|e| Value::from(e.iter().map(row).collect::<Vec<_>>())).collect();
    store.setmeta("qkb_glossary", &pyjson::dumps(&obj! {"key" => key, "entries" => entries}, Opts::utf8()))
}

/// Entries of every configured glossary file: from the index when its stored file states still match, else parsed now.
pub fn glossary(store: &Store) -> Res<Rc<Entries>> {
    if let Some(g) = store.glossary.get() {
        return Ok(Rc::clone(g));
    }
    let entries = match stored(store, &glossary_key(store)?)? {
        None => parse_all(store)?,
        Some(kept) => {
            let variant = |v: &Value| match texts(v).as_slice() {
                [language, light, folded] => {
                    Some(Variant { language: (*language).into(), light: (*light).into(), folded: (*folded).into() })
                }
                _ => None,
            };
            let rows = kept.as_array().into_iter().flatten();
            rows.map(|e| e.as_array().into_iter().flatten().filter_map(variant).collect()).collect()
        }
    };
    Ok(Rc::clone(store.glossary.get_or_init(|| Rc::new(entries))))
}

fn matchable(variant: &str, stop: &HashSet<String>) -> bool {
    let n = len(variant);
    if rx::hit(&CJK, variant) { n >= 2 } else { n >= 3 && !stop.contains(variant) && !digits(variant) }
}

/// Offsets of a variant in the text; Latin variants on word borders, CJK as substring. A term inside a joined token
/// ("user" in "req-user-01", "stock" in "stock.cpp") is not a match.
fn find(variant: &str, text: &str) -> Vec<usize> {
    let joiner = |c: Option<char>| c.is_some_and(|c| "./_-".contains(c));
    let word = |c: Option<char>| c.is_some_and(is_word);
    let cjk = rx::hit(&CJK, variant);
    let mut end = 0;
    let free = |at: &usize| {
        let mut before = text.get(..*at).unwrap_or("").chars().rev();
        let mut after = text.get(at + variant.len()..).unwrap_or("").chars();
        let (b1, b2, a1, a2) = (before.next(), before.next(), after.next(), after.next());
        !word(b1) && !(joiner(b1) && word(b2)) && !word(a1) && !(joiner(a1) && word(a2))
    };
    let mut out = Vec::new();
    for at in rx::places(variant, text) {
        if at >= end && (cjk || free(&at)) {
            out.push(at);
            end = at + variant.len();
        }
    }
    out
}

// ---------------------------------------------------------------- Japanese questions

re_static!(JA_RUN, r"[ぁ-ヺー一-鿿々〆ヶ]+");
re_static!(
    JA_ASKING,
    r"(?:を|って|は)?(?:教えて|おしえて|知りたい|ください|下さい|くださいませ|ですか|ますか|でしょうか|ましょうか|とは|について|に関して|どうなり|どうすれば|どうやって|どのように|どんな|いつ|どこ|なぜ|だれ|どれ|どう)"
);
// 1 = katakana; 2 = kanji, with one hiragana letter between two of them (締め日) when it is no particle and no verb ending;
// 3 = the hiragana after it up to a particle; 4 = hiragana at the start of a part, up to a particle and another word.
re_static!(
    JA_WORD,
    r"([ァ-ヺ][ァ-ヺー]*)|([一-鿿々〆ヶ]+(?:[ぁ-ん](?<![のはがをにでともやへうくぐすつぬふぶむるただな])[一-鿿々〆ヶ]+)*)((?:[ぁ-ん](?<![のはがをにでともやへ]))*)|(?:^|(?<= ))([ぁ-ん]{2,6}?)(?=[のはがを](?:[ァ-ヺ一-鿿 ]|$))"
);
re_static!(JA_KANJI4, r"^[一-鿿]{4}$");
re_static!(JA_FOUR, r"^[一-鿿][ぁ-ん]{2}[一-鿿]$");
re_static!(JA_PART, r"[^ ]+");
// Hiragana that says nothing by itself, between two words or at the end.
re_static!(JA_EMPTY, r"^(?:し|した|したい|したの|して|している|する|するの|されて|なに|なん|なの|だけ|から|まで|より|など|こと|もの|とき|ため|これ|それ|あれ|ここ|そこ|よう|ある|あり|いる|いい|よい|ない)?$");
const PARTICLES: [char; 11] = ['の', 'は', 'が', 'を', 'に', 'で', 'と', 'も', 'や', 'へ', 'か'];

/// The words of a question whose Japanese parts have no spaces (KB-10).
struct JaWords {
    /// The question with spaces in place of question endings and particles; the number of bytes stays.
    text: String,
    /// Other forms of the word at a place: 外 for 外す, 知らせ for お知らせ.
    forms: HashMap<usize, Vec<String>>,
    /// Ends of words with a verb ending: the next word may follow without a space (出す|曜日).
    ends: HashSet<usize>,
}

/// Every Japanese run cut into its nouns; a run of one word is kept whole. `question` = the text before the known terms
/// were taken out of it: what is left right behind one of them ("の", "はどこで") is no word.
fn japanese_words(question: &str, text: &str) -> JaWords {
    let (mut out, mut forms, mut ends) = (text.to_owned(), HashMap::new(), HashSet::new());
    for run in rx::all(&JA_RUN, text) {
        let mut plain = run.as_str().to_owned();
        for m in rx::all(&JA_ASKING, run.as_str()) {
            plain = blank(&plain, m.start(), m.end());
        }
        let glued = question.get(..run.start()).and_then(|t| t.chars().next_back()).is_some_and(is_word);
        let mut words = " ".repeat(plain.len());
        let mut parts: Vec<(usize, usize)> = Vec::new();
        for part in rx::all(&JA_PART, &plain) {
            let found = part_words(part.as_str(), glued && part.start() == 0);
            for (from, to, other) in found {
                let (from, to) = (part.start() + from, part.start() + to);
                words.replace_range(from..to, plain.get(from..to).unwrap_or(""));
                parts.push((from, to));
                if !other.is_empty() {
                    forms.insert(run.start() + from, other);
                    ends.insert(run.start() + to);
                }
            }
        }
        if parts.is_empty() && !glued {
            continue; // only a question ending: better than nothing
        }
        out.replace_range(run.start()..run.end(), &words);
    }
    JaWords { text: out, forms, ends }
}

/// `(from, to, other forms)` of the words of one part, which has no question ending in it.
fn part_words(part: &str, glued: bool) -> Vec<(usize, usize, Vec<String>)> {
    let kana = |t: &str| t.chars().all(|c| ('ぁ'..='ん').contains(&c));
    if kana(part) {
        let word = part.trim_end_matches(PARTICLES);
        let word = if word.chars().count() < 2 { part } else { word };
        let empty = glued || rx::hit(&JA_EMPTY, word) || word.chars().count() < 2;
        return if empty { Vec::new() } else { vec![(0, word.len(), Vec::new())] };
    }
    if !glued && rx::hit(&JA_FOUR, part) {
        return vec![(0, part.len(), Vec::new())]; // 落とし物: the と is no particle
    }
    let mut out = Vec::new();
    for m in rx::all(&JA_WORD, part) {
        if let Some((from, to)) = m.group_span(1) {
            out.push((from, to, Vec::new()));
        } else if let (Some((from, to)), Some((_, end))) = (m.group_span(2), m.group_span(3)) {
            let stem = part.get(from..to).unwrap_or("");
            if len(stem) > 1 || end == to {
                out.push((from, to, Vec::new()));
                continue;
            }
            // 外す, 忘れた: found as written first, else by the kanji; お知らせ without its お.
            let polite = part.get(..from).filter(|t| t.ends_with(['お', 'ご'])).map(|_| from - 'お'.len_utf8());
            let other = polite.map_or_else(|| stem.to_owned(), |_| part.get(from..end).unwrap_or("").to_owned());
            out.push((polite.unwrap_or(from), end, vec![other]));
        } else if let Some((from, to)) = m.group_span(4) {
            let word = part.get(from..to).unwrap_or("");
            if !(glued && from == 0) && !rx::hit(&JA_EMPTY, word) {
                out.push((from, to, Vec::new()));
            }
        }
    }
    out
}

// ---------------------------------------------------------------- query analysis

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Glossary,
    Number,
    Word,
}

/// One concept of the question; a section satisfies it when any alternative occurs in it (alternatives are accent-folded
/// like the indexed text).
#[derive(Debug, Clone)]
pub struct Group {
    pub text: String,
    pub alternatives: Vec<String>,
    pub source: Source,
    /// The word with its accents, when the question was typed with accents.
    pub written: Option<String>,
    at: usize,
    end: usize,
}

/// Adjacent query words that occur as one phrase in the index.
pub struct Phrase {
    pub folded: String,
    pub written: Option<String>,
}

pub struct Analysis {
    pub groups: Vec<Group>,
    /// `{"term", "alternatives"}` per glossary term found.
    pub expanded: Vec<Value>,
    pub phrases: Vec<Phrase>,
}

/// `text` with the bytes `from..to` replaced by as many spaces, so that offsets stay.
fn blank(text: &str, from: usize, to: usize) -> String {
    let (head, tail) = (text.get(..from).unwrap_or(""), text.get(to..).unwrap_or(""));
    format!("{head}{}{tail}", " ".repeat(to - from))
}

/// Glossary phrases become one group with the variants of the other languages; other words are single groups; stop words
/// (per language, configured) are dropped unless nothing else is left. A question typed with Vietnamese accents is matched
/// with accents, so folding cannot join different words.
pub fn analyse(store: &Store, question: &str) -> Res<Analysis> {
    let accented = has_marks(question);
    let form = |t: &str| if accented { vntext::light(t) } else { fold(t) };
    let mut q = form(question);
    let words = store.cfg.get("stopwords").and_then(Value::as_object).into_iter().flatten().flat_map(|(_, v)| texts(v));
    let stop: HashSet<String> = words.map(|w| strip(&form(w)).to_owned()).collect();
    // 1. Question phrases of several words ("bao nhiêu", "how does") are removed first.
    let mut phrases: Vec<&String> = stop.iter().filter(|w| w.contains(' ')).collect();
    phrases.sort_by_key(|w| (Reverse(len(w)), *w));
    for phrase in phrases {
        let mut from = 0;
        while let Some(at) = q.get(from..).and_then(|t| t.find(phrase.as_str())).map(|i| from + i) {
            let end = at + phrase.len();
            let before = q.get(..at).and_then(|t| t.chars().next_back());
            let after = q.get(end..).and_then(|t| t.chars().next());
            if before.is_some_and(is_word) || after.is_some_and(is_word) {
                from = at + phrase.chars().next().map_or(1, char::len_utf8);
            } else {
                q = blank(&q, at, end);
                from = end;
            }
        }
    }
    // 2. Glossary phrases, longest first, never overlapping.
    let entries = glossary(store)?;
    let mut found: Vec<(usize, usize, &str, &str, &Vec<Variant>)> = Vec::new();
    for entry in entries.iter() {
        for v in entry {
            let variant = if accented { &v.light } else { &v.folded };
            if q.contains(variant.as_str()) && matchable(variant, &stop) {
                found.extend(find(variant, &q).into_iter().map(|at| (at, at + variant.len(), variant.as_str(), v.folded.as_str(), entry)));
            }
        }
    }
    found.sort_by_key(|m| (Reverse(len(m.2)), m.0, m.2));
    let (mut taken, mut groups, mut expanded): (Vec<(usize, usize)>, Vec<Group>, Vec<Value>) = Default::default();
    let mut rest = q.clone();
    for (start, end, variant, folded, entry) in found {
        if taken.iter().any(|(s, e)| start < *e && *s < end) {
            continue;
        }
        taken.push((start, end));
        let mut alternatives = vec![folded.to_owned()];
        for v in entry.iter().filter(|v| len(&v.folded) >= 2) {
            push_new(&mut alternatives, v.folded.clone());
        }
        alternatives.truncate(8);
        expanded.push(obj! {"term" => variant, "alternatives" => alternatives.iter().skip(1).cloned().collect::<Vec<_>>()});
        groups.push(Group { text: variant.to_owned(), alternatives, source: Source::Glossary, written: None, at: start, end });
        rest = blank(&rest, start, end);
    }
    // 3. Numbers, dates, versions, amounts with units: one group with the canonical readings.
    for (start, end, tokens) in vntext::number_spans(&rest) {
        let text = strip(rest.get(start..end).unwrap_or("")).to_owned();
        let bare = tokens.iter().filter_map(|t| t.strip_prefix('v')).filter(|t| digits(slice(t, 0, Some(1))));
        let mut alternatives: Vec<String> = tokens.iter().cloned().collect();
        push_new(&mut alternatives, fold(&text));
        for t in bare {
            push_new(&mut alternatives, t.to_owned());
        }
        groups.push(Group { text, alternatives, source: Source::Number, written: None, at: start, end });
        rest = blank(&rest, start, end);
    }
    // 4. The remaining words. A Japanese sentence has no spaces: it is cut into its words first.
    let JaWords { text: rest, mut forms, ends } = japanese_words(&q, &rest);
    let mut words = Vec::new();
    for m in rx::all(&TERM, &rest) {
        for (at, word) in pieces(m.as_str(), m.start(), &ends) {
            if word.is_empty() || stop.contains(word) {
                continue;
            }
            let mut alternatives = vec![fold(word)];
            for other in forms.remove(&at).unwrap_or_default() {
                push_new(&mut alternatives, fold(&other));
            }
            let written = accented.then(|| vntext::light(word));
            words.push(Group { text: word.to_owned(), alternatives, source: Source::Word, written, at, end: at + word.len() });
        }
    }
    let phrases = find_phrases(store, &words, &rest)?;
    groups.extend(words);
    if groups.is_empty() {
        let folded = fold(question);
        let single = |m: qlib::re::Match<'_>| Group {
            text: m.as_str().to_owned(),
            alternatives: vec![m.as_str().to_owned()],
            source: Source::Word,
            written: None,
            at: m.start(),
            end: m.end(),
        };
        groups = rx::all(&TERM, &folded).into_iter().map(single).collect();
    }
    groups.sort_by_key(|g| g.at);
    let mut seen: HashSet<Vec<String>> = HashSet::new();
    groups.retain(|g| seen.insert(g.alternatives.clone()));
    Ok(Analysis { groups, expanded, phrases })
}

/// The words inside one run of word characters, with their places: cut between Latin letters and Japanese (`vpn接続`) and at `ends`;
/// four kanji are two words of two (実施時期).
fn pieces<'a>(run: &'a str, start: usize, ends: &HashSet<usize>) -> Vec<(usize, &'a str)> {
    let japanese = |c: char| matches!(c, 'ぁ'..='ヺ' | 'ー' | '々' | '〆' | '一'..='鿿');
    let mut cuts = vec![0];
    for ((_, a), (at, b)) in run.char_indices().zip(run.char_indices().skip(1)) {
        if ends.contains(&(start + at)) || a.is_ascii_alphabetic() && japanese(b) || japanese(a) && b.is_ascii_alphabetic() {
            cuts.push(at);
        }
    }
    cuts.push(run.len());
    let mut out = Vec::new();
    for (from, to) in cuts.iter().zip(cuts.iter().skip(1)) {
        let part = run.get(*from..*to).unwrap_or("");
        let word = part.trim_matches(['.', '/', '-']);
        let at = start + from + (part.len() - part.trim_start_matches(['.', '/', '-']).len());
        let half = if rx::hit(&JA_KANJI4, word) { word.len() / 2 } else { word.len() };
        out.push((at, word.get(..half).unwrap_or("")));
        out.push((at + half, word.get(half..).unwrap_or("")));
    }
    out
}

/// IDs of a full-text query; a query that the tokenizer refuses finds nothing.
fn match_ids(store: &Store, sql: &str, expression: &str, limit: Option<i64>) -> Res<Option<Vec<String>>> {
    let rows = match limit {
        Some(n) => query(&store.db, sql, params![expression, n]),
        None => query(&store.db, sql, params![expression]),
    };
    match rows {
        Ok(rows) => Ok(Some(rows.iter().map(|r| owned(r, "id")).collect())),
        Err(e) if e.operational() => Ok(None),
        Err(e) => Err(e),
    }
}

/// Adjacent query words (only spaces between them) that occur as a phrase of 2 or 3 words in the index ("di chuyển",
/// "access token"); longest first, left to right, not overlapping. A phrase does not replace its words; sections that hold
/// the whole phrase rank first inside their tier. Off for Japanese KBs and without the trigram table.
fn find_phrases(store: &Store, words: &[Group], text: &str) -> Res<Vec<Phrase>> {
    let mut out = Vec::new();
    if !store.trigram.get() || kb_content(store) == "ja" {
        return Ok(out);
    }
    let mut i = 0;
    while i < words.len() {
        let mut used = 1;
        for size in [3, 2] {
            let Some(run) = words.get(i..i + size) else { continue };
            let plain = run.iter().all(|w| !rx::hit(&CJK, &w.text) && !digits(&w.text));
            let gap = |(a, b): (&Group, &Group)| strip(text.get(a.end..b.at).unwrap_or("")).is_empty();
            if !plain || !run.iter().zip(run.iter().skip(1)).all(gap) {
                continue;
            }
            let folded = run.iter().filter_map(|w| w.alternatives.first().map(String::as_str)).collect::<Vec<_>>().join(" ");
            let sql = "SELECT id FROM search_tri WHERE search_tri MATCH ? LIMIT ?";
            if len(&folded) >= 5 && match_ids(store, sql, &fts_phrase(&folded), Some(1))?.is_some_and(|r| !r.is_empty()) {
                let written: Option<Vec<&str>> = run.iter().map(|w| w.written.as_deref()).collect();
                out.push(Phrase { folded, written: written.map(|w| w.join(" ")) });
                used = size;
                break;
            }
        }
        i += used;
    }
    Ok(out)
}

// ---------------------------------------------------------------- candidates

pub fn fts_phrase(text: &str) -> String {
    format!("\"{}\"", text.replace('"', "\"\""))
}

fn any_of(terms: Vec<String>) -> String {
    rx::unique(terms).join(" OR ")
}

/// Ranked IDs from the word table (Latin words; CJK cannot be segmented there).
fn word_fts(store: &Store, groups: &[Group]) -> Res<Vec<String>> {
    let mut terms = Vec::new();
    // The accented form as written too: the tokenizer folds most accents but not "đ".
    for alt in groups.iter().flat_map(|g| g.alternatives.iter().chain(&g.written)) {
        let words: Vec<&str> = rx::all(&WORD, alt).iter().map(|m| m.as_str()).collect();
        if !words.is_empty() && !rx::hit(&CJK, alt) {
            terms.push(fts_phrase(&words.join(" ")));
        }
    }
    if !store.fts || terms.is_empty() {
        return Ok(Vec::new());
    }
    let sql = "SELECT id FROM search_fts WHERE search_fts MATCH ? ORDER BY bm25(search_fts,0,4,1) LIMIT ?";
    Ok(match_ids(store, sql, &any_of(terms), Some(LIMIT))?.unwrap_or_default())
}

/// Ranked IDs from the trigram table (folded text: Vietnamese without accents, Japanese, identifiers).
fn trigram_fts(store: &Store, groups: &[Group]) -> Res<Vec<String>> {
    let alternatives = groups.iter().flat_map(|g| &g.alternatives);
    let terms: Vec<String> = alternatives.filter(|a| len(a) >= 3).map(|a| fts_phrase(a)).collect();
    if !store.trigram.get() || terms.is_empty() {
        return Ok(Vec::new());
    }
    let sql = "SELECT id FROM search_tri WHERE search_tri MATCH ? ORDER BY bm25(search_tri,0,4,1) LIMIT ?";
    Ok(match_ids(store, sql, &any_of(terms), Some(LIMIT))?.unwrap_or_default())
}

/// A LIKE pattern for a literal text, `\` escapes.
pub fn like_pattern(text: &str) -> String {
    format!("%{}%", text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

/// Substring fallback: every term when the trigram table is off, else only what trigrams cannot match (CJK terms shorter
/// than 3 characters, and literal paths).
fn like_candidates(store: &Store, groups: &[Group]) -> Res<Vec<String>> {
    let trigram = store.trigram.get();
    let mut ids = Vec::new();
    for alt in groups.iter().take(16).flat_map(|g| &g.alternatives) {
        let pathlike = alt.contains('/') || rx::hit(&FILE_TAIL, alt);
        if trigram && !pathlike && !(len(alt) < 3 && rx::hit(&CJK, alt)) {
            continue;
        }
        let pattern = like_pattern(alt);
        let rows = if pathlike && trigram {
            store.rows("SELECT id FROM sections WHERE lower(path) LIKE ? ESCAPE '\\' LIMIT ?", params![pattern, LIMIT])?
        } else {
            let sql = "SELECT id FROM sections WHERE normalized LIKE ? ESCAPE '\\' OR lower(path) LIKE ? ESCAPE '\\' \
                       OR lower(heading) LIKE ? ESCAPE '\\' LIMIT ?";
            store.rows(sql, params![pattern, pattern, pattern, LIMIT])?
        };
        ids.extend(rows.iter().map(|r| owned(r, "id")));
    }
    Ok(rx::unique(ids))
}

// ---------------------------------------------------------------- ranking

/// Short Latin terms (up to 3 characters) must be whole words; longer ones may be a word prefix ("image" finds "images",
/// an underscore before the term is a joiner); CJK and paths match as substrings.
fn occurs(alt: &str, text: &str) -> bool {
    if !text.contains(alt) {
        return false;
    }
    if alt.contains('/') || rx::hit(&CJK, alt) {
        return true;
    }
    let short = len(alt) <= 3;
    rx::places(alt, text).any(|at| {
        let before = text.get(..at).and_then(|t| t.chars().next_back());
        let after = text.get(at + alt.len()..).and_then(|t| t.chars().next());
        !before.is_some_and(|c| is_word(c) && (short || c != '_')) && !(short && after.is_some_and(is_word))
    })
}

/// Per number group, the sections whose trigram row holds one of its canonical tokens (the row carries the normalised
/// numbers of the section). No entry for a group whose tokens are too short for trigrams.
fn number_hits(store: &Store, groups: &[Group]) -> Res<HashMap<usize, HashSet<String>>> {
    let mut out = HashMap::new();
    for (i, g) in groups.iter().enumerate().filter(|(_, g)| g.source == Source::Number) {
        if !store.trigram.get() || g.alternatives.iter().any(|a| len(a) < 3) {
            continue;
        }
        let terms: Vec<String> = g.alternatives.iter().map(|a| fts_phrase(a)).collect();
        let sql = "SELECT id FROM search_tri WHERE search_tri MATCH ?";
        if let Some(ids) = match_ids(store, sql, &terms.join(" OR "), None)? {
            out.insert(i, ids.into_iter().collect());
        }
    }
    Ok(out)
}

/// Exact evidence of one section.
#[derive(Debug, Clone, Copy, Default)]
struct Evidence {
    /// Groups satisfied.
    matched: usize,
    /// ... by the words as written.
    written: usize,
    /// ... in the heading or path.
    in_heading: usize,
    /// Score of the whole question as heading or path.
    whole: i64,
    /// Number groups satisfied.
    numbers: usize,
}

fn coverage(sec: &Row, groups: &[Group], q: &str, known: &HashMap<usize, HashSet<String>>) -> Evidence {
    let (heading, path, content) = (fold(s(sec, "heading")), fold(s(sec, "path")), s(sec, "normalized"));
    let hierarchy = pyjson::loads(s(sec, "hierarchy")).unwrap_or_default();
    let context = fold(&texts(&hierarchy).join(" "));
    let mut out = Evidence::default();
    let mut own: Option<BTreeSet<String>> = None;
    for (gi, g) in groups.iter().enumerate() {
        let mut in_text = |alt: &str| -> bool {
            if path.contains(alt) || occurs(alt, content) || occurs(alt, &context) {
                return true;
            }
            if g.source != Source::Number {
                return false;
            }
            if let Some(ids) = known.get(&gi) {
                return ids.contains(s(sec, "id"));
            }
            // Short tokens: a cheap check, then the canonical numbers of the section.
            let text = s(sec, "content");
            if rx::search(&DIGITS, &g.text).is_some_and(|d| !text.contains(d.as_str())) {
                return false;
            }
            let own = own.get_or_insert_with(|| &vntext::numbers(text) | &vntext::numbers(s(sec, "heading")));
            own.contains(alt)
        };
        let Some((n, alt)) = g.alternatives.iter().enumerate().find(|(_, alt)| in_text(alt)) else { continue };
        out.matched += 1;
        out.written += usize::from(n == 0);
        out.numbers += usize::from(g.source == Source::Number);
        out.in_heading += usize::from(path.contains(alt.as_str()) || occurs(alt, &heading));
    }
    let part = |text: &str, equal: i64, within: i64| if q == text { equal } else if text.contains(q) { within } else { 0 };
    out.whole = part(&path, 100, 50) + part(&heading, 80, 30);
    out
}

/// One section with its score.
pub struct Ranked {
    pub score: f64,
    pub sec: Row,
    /// Concepts it covers.
    pub matched: usize,
    evidence: Evidence,
    history: bool,
}

/// Ranked sections, number of candidates, match mode.
pub struct Ranking {
    pub ranked: Vec<Ranked>,
    pub candidates: usize,
    pub mode: &'static str,
}

/// Reciprocal rank fusion over three ranked lists (word table, trigram table, exact evidence); sections that satisfy more
/// concepts always come first.
pub fn rank(store: &Store, question: &str, a: &Analysis, project: Option<&str>, history: &HashSet<String>) -> Res<Ranking> {
    let (q, groups) = (fold(question), a.groups.as_slice());
    // Words as written rank first; glossary translations form separate, half-weight lists, so that a term that exists in
    // the documents as written is not pushed down by its translations.
    let part = |skip: usize, take: usize| -> Vec<Group> {
        let cut = |g: &Group| Group { alternatives: g.alternatives.iter().skip(skip).take(take).cloned().collect(), ..g.clone() };
        groups.iter().filter(|g| g.alternatives.len() > skip).map(cut).collect()
    };
    let (written, bridged) = (part(0, 1), part(1, usize::MAX));
    let (word, tri) = (word_fts(store, &written)?, trigram_fts(store, &written)?);
    let (bridge_word, bridge_tri) = (word_fts(store, &bridged)?, trigram_fts(store, &bridged)?);
    let like = like_candidates(store, groups)?;
    let ids = rx::unique([&word, &tri, &bridge_word, &bridge_tri, &like].into_iter().flatten().cloned().collect());
    let mut sections: Vec<Row> = Vec::new();
    for part in ids.chunks(500) {
        let sql = format!("SELECT * FROM sections WHERE id IN ({})", vec!["?"; part.len()].join(","));
        sections.extend(query(&store.db, &sql, params_from_iter(part))?);
    }
    sections.retain(|sec| store.scope.in_project(s(sec, "path"), project));
    let candidates = sections.len();
    let known = number_hits(store, groups)?;
    let total = groups.len();
    let mut ranked: Vec<Ranked> = Vec::new();
    for sec in sections {
        let evidence = coverage(&sec, groups, &q, &known);
        if evidence.matched > 0 {
            let history = history.contains(s(&sec, "path"));
            ranked.push(Ranked { score: 0.0, matched: evidence.matched, sec, evidence, history });
        }
    }
    let place = |r: &Ranked| (owned(&r.sec, "path"), crate::core::int(&r.sec, "start"));
    // Third list = exact evidence only (whole question or a concept in the heading / path); no ordering by name.
    let mut exact: Vec<&Ranked> = ranked.iter().filter(|r| r.evidence.in_heading > 0 || r.evidence.whole > 0).collect();
    exact.sort_by_cached_key(|r| (Reverse((r.evidence.whole, r.evidence.in_heading, r.matched)), place(r)));
    let exact: Vec<String> = exact.into_iter().map(|r| owned(&r.sec, "id")).collect();
    let mut fused: HashMap<&str, f64> = HashMap::new();
    let with_evidence: HashSet<String> = ranked.iter().map(|r| owned(&r.sec, "id")).collect();
    for (weight, list) in [(1.0, &word), (1.0, &tri), (1.0, &exact), (0.5, &bridge_word), (0.5, &bridge_tri)] {
        for (position, id) in list.iter().filter(|id| with_evidence.contains(*id)).enumerate() {
            *fused.entry(id).or_insert(0.0) += weight / (RRF_K + position + 1) as f64;
        }
    }
    for r in &mut ranked {
        let e = r.evidence;
        let complete = if e.matched == total { 12.0 } else { 0.0 };
        let fused = fused.get(s(&r.sec, "id")).copied().unwrap_or(0.0);
        r.score = fused * 1000.0 + e.whole as f64 + (e.matched * 4) as f64 + (e.in_heading * 6) as f64 + complete;
    }
    let complete = ranked.iter().any(|r| r.matched == total);
    let mode = if ranked.iter().any(|r| r.evidence.whole >= 30) {
        "exact_heading_or_path"
    } else if complete {
        "all_terms"
    } else {
        "partial_terms"
    };
    // An exact heading / path hit wins alone; partial matches are only a fallback. Questions of 4 or more concepts (natural
    // sentences) keep sections that miss one concept.
    let is_exact = |r: &Ranked| q == fold(s(&r.sec, "path")) || q == fold(s(&r.sec, "heading"));
    if ranked.iter().any(is_exact) {
        ranked.retain(is_exact);
    } else if complete {
        ranked.retain(|r| r.matched == total || (total >= 4 && r.matched + 1 >= total));
    }
    // A whole phrase of the question found in the section adds to its score (a bonus inside the tier, not a tier).
    for r in &mut ranked {
        let text = format!("{} \n {}", s(&r.sec, "normalized"), fold(s(&r.sec, "heading")));
        r.score += PHRASE_BONUS * a.phrases.iter().filter(|p| occurs(&p.folded, &text)).count() as f64;
    }
    // History last; more number groups; more concepts; more concepts by the words as written; score.
    let tier = |r: &Ranked| (r.history, Reverse((r.evidence.numbers, r.matched, r.evidence.written)));
    ranked.sort_by(|x, y| tier(x).cmp(&tier(y)).then(y.score.total_cmp(&x.score)).then_with(|| place(x).cmp(&place(y))));
    // For a question typed with accents (Vietnamese / mixed KB), sections that hold the accented words as written move up
    // inside their tier (only the first 60 are checked again, on tone-normalised text with accents).
    let accented: Vec<&String> =
        groups.iter().filter_map(|g| g.written.as_ref()).chain(a.phrases.iter().filter_map(|p| p.written.as_ref())).collect();
    if !accented.is_empty() && matches!(kb_content(store), "vi" | "mixed") {
        let tail = ranked.split_off(ranked.len().min(60));
        let hits = |r: &Ranked| {
            let text = format!("{} \n {}", vntext::light(s(&r.sec, "heading")), vntext::light(s(&r.sec, "content")));
            accented.iter().filter(|w| text.contains(w.as_str())).count()
        };
        let mut head: Vec<(usize, Ranked)> = ranked.into_iter().map(|r| (hits(&r), r)).collect();
        head.sort_by(|(m, x), (n, y)| {
            let order = tier(x).cmp(&tier(y)).then(n.cmp(m)).then(y.score.total_cmp(&x.score));
            order.then_with(|| place(x).cmp(&place(y)))
        });
        ranked = head.into_iter().map(|h| h.1).chain(tail).collect();
    }
    Ok(Ranking { ranked, candidates, mode })
}

/// A whole number score as Python prints it: an int when it was one.
pub fn whole_or_float(score: f64, float: bool) -> Value {
    let whole = if float { None } else { round_int(score) };
    whole.map_or_else(|| pyjson::f64_value(qlib::num::round_n(score, 3)), Value::from)
}
