//! Where a name stands as a word in the files of today: types in signatures, constants, handlers in a table, templates. The
//! index follows calls, so without this look nobody could say that a name is not used.

use crate::code;
use crate::codemap::Lang;
use crate::core::{Res, Store, decode};
use crate::rx::{self, is_word};
use qlib::obj;
use qlib::pyjson::Value;
use rusqlite::params;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Names that are looked for one by one; more of them are found by reading every word.
const FEW: usize = 3;

/// A file that has the word: its first line with it, and how many times.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mention {
    pub path: String,
    pub line: usize,
    pub places: usize,
}

/// Lines that do not count, by path: those of the symbol itself.
pub type Own<'a> = &'a [(&'a str, i64, i64)];

fn whole(line: &str, at: usize, len: usize) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !is_word(c));
    edge(line.get(..at).and_then(|t| t.chars().next_back())) && edge(line.get(at + len..).and_then(|t| t.chars().next()))
}

/// Does this line hold the name as a whole word?
pub fn holds(line: &str, name: &str) -> bool {
    rx::places(name, line).any(|at| whole(line, at, name.len()))
}

/// `(name, byte)` of every whole word that is one of the names.
fn hits(text: &str, names: &HashMap<&str, usize>) -> Vec<(usize, usize)> {
    if names.len() <= FEW {
        let mut out: Vec<(usize, usize)> = names.iter().flat_map(|(n, i)| rx::places(n, text).filter(|at| whole(text, *at, n.len())).map(|at| (*i, at)).collect::<Vec<_>>()).collect();
        out.sort_by_key(|x| x.1);
        return out;
    }
    let (mut out, mut start) = (Vec::new(), None);
    for (at, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if is_word(c) {
            start.get_or_insert(at);
        } else if let Some(from) = start.take()
            && let Some(i) = text.get(from..at).and_then(|w| names.get(w))
        {
            out.push((*i, from));
        }
    }
    out
}

/// Files that use the code of a language and are not read as code: their endings.
pub fn templates(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Js => &[".vue", ".svelte", ".astro", ".html", ".htm", ".mdx"],
        Lang::Java | Lang::Kt => &[".jsp", ".xml"],
        Lang::Php => &[".twig", ".phtml"],
        Lang::Cs => &[".cshtml", ".razor", ".xaml"],
        Lang::Py => &[".html", ".jinja", ".j2"],
        _ => &[],
    }
}

/// For each name the files of a language, and its templates, that hold it. `more`: files that are not in the index yet.
pub fn find(store: &Store, lang: Lang, names: &[&str], own: Own<'_>, more: &[&str]) -> Res<Vec<Vec<Mention>>> {
    let sql = "SELECT path FROM code_files WHERE lang=?1 OR lang=?2 AND ?1='java' OR lang='java' AND ?1=?2 ORDER BY path";
    let mut stmt = store.db.prepare_cached(sql)?;
    let mut paths = stmt.query_map(params![lang.key(), Lang::Kt.key()], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>()?;
    paths.extend(store.scope.others(templates(lang))?);
    paths.extend(more.iter().filter(|p| code::lang_of(p).is_some_and(|l| l.family() == lang.family())).map(|p| (*p).to_owned()));
    paths.sort();
    paths.dedup();
    let index: HashMap<&str, usize> = names.iter().enumerate().filter(|n| !n.1.is_empty()).map(|(i, n)| (*n, i)).collect();
    let found: Mutex<Vec<(usize, Mention)>> = Mutex::new(Vec::new());
    let next = AtomicUsize::new(0);
    let root = &store.root;
    let look = || {
        while let Some(path) = paths.get(next.fetch_add(1, Ordering::Relaxed)) {
            let Ok(raw) = std::fs::read(root.join(path)) else { continue };
            let Some(text) = decode(&raw) else { continue };
            let mut here: HashMap<usize, Mention> = HashMap::new();
            let (mut line, mut at) = (1, 0);
            for (name, byte) in hits(&text, &index) {
                line += text.get(at..byte).unwrap_or("").matches('\n').count();
                at = byte;
                if own.iter().any(|(p, a, b)| p == path && (*a..=*b).contains(&crate::core::line_no(line))) {
                    continue;
                }
                here.entry(name).or_insert_with(|| Mention { path: path.clone(), line, places: 0 }).places += 1;
            }
            if let (false, Ok(mut list)) = (here.is_empty(), found.lock()) {
                list.extend(here);
            }
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, usize::from).min(8);
    std::thread::scope(|scope| {
        for _ in 1..threads {
            scope.spawn(look);
        }
        look();
    });
    let mut out: Vec<Vec<Mention>> = names.iter().map(|_| Vec::new()).collect();
    for (name, m) in found.into_inner().unwrap_or_else(std::sync::PoisonError::into_inner) {
        if let Some(list) = out.get_mut(name) {
            list.push(m);
        }
    }
    for list in &mut out {
        // code before its tests, then the most places
        list.sort_by_key(|m| (code::is_test_path(&m.path), std::cmp::Reverse(m.places), m.path.clone()));
    }
    Ok(out)
}

/// `{files, places, list}` for the answer.
pub fn present(list: &[Mention], top: usize) -> Value {
    let one = |m: &Mention| obj! {"path" => m.path.as_str(), "line" => m.line, "places" => m.places};
    obj! {"files" => list.len(), "places" => list.iter().map(|m| m.places).sum::<usize>(), "list" => list.iter().take(top).map(one).collect::<Vec<_>>()}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_whole_words_count_with_few_names_and_with_many() {
        let text = "Order OrderLine(order)\n x.Order, reOrder";
        let one: HashMap<&str, usize> = [("Order", 0)].into();
        let many: HashMap<&str, usize> = [("Order", 0), ("a", 1), ("b", 2), ("c", 3)].into();
        assert_eq!(hits(text, &one), [(0, 0), (0, 26)]);
        assert_eq!(hits(text, &many), hits(text, &one));
        assert!(holds("x.Order,", "Order") && !holds("OrderLine", "Order"));
    }
}
