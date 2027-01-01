//! Port of plugins/q-kb/engine/scripts/context.py @03cb08d0de10.
//!
//! Merge the chunks of one section in a result list; expand one hit to its neighbours.

use crate::core::{Res, Row, Store, int, object, s, val};
use crate::{engine, notes};
use qlib::obj;
use qlib::pyjson::{Map, Value};
use rusqlite::params;
use std::collections::HashMap;

/// Merge the results of one file section (several chunks of a heading). The first, best-ranked entry keeps its place and
/// score; its line span grows over the merged chunks; `merged` counts them. Entries without `section_id` pass unchanged.
pub fn compact(results: Vec<Row>) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let mut index: HashMap<(String, String), usize> = HashMap::new();
    for item in results {
        let section = s(&item, "section_id");
        let key = (s(&item, "path").to_owned(), section.to_owned());
        if !section.is_empty()
            && let Some(kept) = index.get(&key).and_then(|i| out.get_mut(*i))
        {
            let merged = int(kept, "merged").unwrap_or(1) + 1;
            kept.insert("merged".into(), Value::from(merged));
            if let (Some(a), Some(b), Some(c), Some(d)) =
                (int(kept, "start"), int(&item, "start"), int(kept, "end"), int(&item, "end"))
            {
                kept.insert("start".into(), Value::from(a.min(b)));
                kept.insert("end".into(), Value::from(c.max(d)));
            }
            continue;
        }
        if !section.is_empty() {
            index.insert(key, out.len());
        }
        out.push(item);
    }
    out
}

/// The chunks of a chunk ID or section ID plus up to `around` neighbouring chunks before and after in the same file, by
/// line. Content only for CURRENT sources, as in `read`.
pub fn expand(store: &Store, id: &str, around: usize) -> Res<Value> {
    let rows = store.rows("SELECT * FROM sections WHERE id=? OR section_id=? ORDER BY start", params![id, id])?;
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Err(engine::not_found(store, id, "Unknown section or chunk ID; search first")?);
    };
    let path = s(first, "path");
    let ordered = store.rows("SELECT * FROM sections WHERE path=? ORDER BY start, ordering", params![path])?;
    let place = |row: &Row| ordered.iter().position(|r| s(r, "id") == s(row, "id")).unwrap_or(0);
    let (from, to) = (place(first).saturating_sub(around), place(last) + around + 1);
    let mut chunks = Vec::new();
    for sec in ordered.get(from..to.min(ordered.len())).unwrap_or_default() {
        let result = engine::section_result(store, sec, Value::from(0), false)?;
        let keys = ["id", "section_id", "path", "heading", "start", "end", "hash", "source_status"];
        let mut chunk: Map<String, Value> = keys.iter().map(|k| ((*k).to_owned(), val(&result, k))).collect();
        let current = s(&result, "source_status") == "CURRENT";
        chunk.insert("content".into(), if current { Value::from(&*notes::visible(s(sec, "content"))) } else { Value::Null });
        chunk.insert("requested".into(), Value::from(rows.iter().any(|r| s(r, "id") == s(sec, "id"))));
        chunks.push(chunk);
    }
    let note = "Neighbouring chunks of the same file; content omitted when the source changed (re-run update)";
    Ok(obj! {"id" => id, "path" => path, "around" => around, "chunks" => chunks, "note" => note})
}

/// `json.loads(row["metadata"])`.
pub fn metadata(row: &Row) -> Map<String, Value> {
    object(s(row, "metadata"))
}
