//! Port of plugins/q-kb/engine/scripts/benchmark.py @56b59d590f95.
//!
//! Measurements of the search on labeled questions. No model judges, and no claim about the accuracy of answers.

use crate::cli;
use crate::core::{KErr, Res, Row, Store, fold, int, owned, read_text, s, safe_path, size};
use crate::engine::{self, Search};
use crate::rx::slashes;
use qlib::pyjson::{self, Opts, Value};
use qlib::text::{casefold, len, py_float, split_ws};
use qlib::{fs, num, obj};
use std::collections::{BTreeMap, HashSet};
use std::time::Instant;

/// Nearest-rank percentile (`q` in 0..100) of a nonempty list; stable for small samples.
pub fn percentile(values: &[f64], q: usize) -> f64 {
    let mut ordered = values.to_vec();
    ordered.sort_by(f64::total_cmp);
    let rank = (ordered.len() * q).div_ceil(100).clamp(1, ordered.len().max(1));
    ordered.get(rank - 1).copied().unwrap_or(0.0)
}

/// `statistics.mean`: the exact mean, rounded once.
fn mean(values: &[f64]) -> f64 {
    let (mut sum, mut rest) = (0.0f64, 0.0f64);
    for v in values {
        let next = sum + v;
        let part = next - sum;
        rest += (sum - (next - part)) + (v - part);
        sum = next;
    }
    let n = values.len().max(1) as f64;
    let first = sum / n;
    first + ((-first).mul_add(n, sum) + rest) / n
}

/// `statistics.mean` of integers: an int when it is whole.
fn mean_int(values: &[usize]) -> Value {
    let (sum, n) = (values.iter().sum::<usize>(), values.len().max(1));
    if sum.is_multiple_of(n) { Value::from(sum / n) } else { pyjson::f64_value(sum as f64 / n as f64) }
}

/// A list of shares in which an empty hit list counted as the integer 0.
#[derive(Default)]
struct Shares {
    values: Vec<f64>,
    float: bool,
}

impl Shares {
    fn push(&mut self, part: usize, of: usize) -> Value {
        self.float |= of > 0;
        self.values.push(if of > 0 { part as f64 / of as f64 } else { 0.0 });
        if of > 0 { pyjson::f64_value(part as f64 / of as f64) } else { Value::from(0) }
    }

    fn mean(&self) -> Value {
        if self.values.is_empty() {
            return Value::Null;
        }
        if self.float { pyjson::f64_value(mean(&self.values)) } else { Value::from(0) }
    }
}

type Label = (String, String);

/// `[{path, heading}]` of one question, all of them in the index. An empty list = the KB has no answer to the question.
fn labels(question: &Value, known: &HashSet<Label>) -> Res<HashSet<Label>> {
    let relevant = question.get("relevant").and_then(Value::as_array);
    let (Some(relevant), Some(_)) = (relevant, question.get("query").and_then(Value::as_str)) else {
        return Err(KErr::q("Each question needs query and relevant [{path,heading}] labels ([] = no answer in the KB)"));
    };
    let mut out = HashSet::new();
    for expected in relevant {
        let text = |key: &str| expected.get(key).and_then(Value::as_str).map(str::to_owned);
        let label = text("path").zip(text("heading"));
        let label = label.ok_or_else(|| KErr::q("Each relevance label requires path and heading strings"))?;
        if !known.contains(&label) {
            return Err(KErr::q("A golden relevance label does not exist in the current index"));
        }
        out.insert(label);
    }
    Ok(out)
}

fn label_of(hit: &Row) -> Label {
    (owned(hit, "path"), owned(hit, "heading"))
}

/// Timed search output against labels.
#[derive(Default)]
struct Totals {
    search_ms: Vec<f64>,
    baseline_ms: Vec<f64>,
    chars: Vec<usize>,
    bytes: Vec<usize>,
    recall: Vec<f64>,
    /// 1 / rank of the first right section, 0 without one.
    reciprocal: Vec<f64>,
    /// Questions without an answer in the KB: hits, share of the question the best hit covers.
    no_answer: Vec<(usize, f64)>,
    precision: Shares,
    precision5: Vec<f64>,
    trace: Shares,
    baseline_recall: Vec<f64>,
    baseline_precision: Shares,
    categories: BTreeMap<String, Vec<(f64, f64, f64)>>,
    rows: Vec<Value>,
}

fn ms(since: Instant) -> f64 {
    since.elapsed().as_secs_f64() * 1000.0
}

fn measure(store: &Store, question: &Value, sections: &[Row], known: &HashSet<Label>, t: &mut Totals) -> Res<()> {
    let expected = labels(question, known)?;
    let query = question.get("query").and_then(Value::as_str).unwrap_or("");
    let started = Instant::now();
    let result = engine::search(store, query, Search { top: 5, project: None, semantic: None })?;
    let took = ms(started);
    t.search_ms.push(took);
    let rendered = cli::fitted(Value::Object(result), size(&store.cfg, "query_max_chars"), None, true)? + "\n";
    t.chars.push(len(&rendered));
    t.bytes.push(rendered.len());
    let answer = pyjson::loads(&rendered)?;
    let delivered: Vec<&Row> =
        answer.get("results").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_object).collect();
    let category = question.get("category").or_else(|| question.get("kind")).filter(|c| !c.is_null()); // "kind": older name
    let name = category.map(|c| c.as_str().ok_or_else(|| KErr::q("Optional question category must be a string"))).transpose()?;
    if expected.is_empty() {
        // Measured apart: such a question has no recall, precision or rank.
        let part = |key: &str| answer.get("coverage").and_then(|c| c.get(key)).and_then(Value::as_f64).unwrap_or(0.0);
        let covered = if part("concepts") > 0.0 { part("best") / part("concepts") } else { 0.0 };
        t.no_answer.push((delivered.len(), covered));
        let mut row = obj! {"query" => query, "relevant" => 0, "hits" => delivered.len(),
            "matched_share" => pyjson::f64_value(num::round_n(covered, 3)), "output_chars" => len(&rendered),
            "search_ms" => pyjson::f64_value(num::round_n(took, 3))};
        if let (Some(c), Some(row)) = (name, row.as_object_mut()) {
            row.insert("category".into(), Value::from(c));
        }
        t.rows.push(row);
        return Ok(());
    }
    let good = |hits: &[&Row]| {
        let found: Vec<Label> = hits.iter().map(|h| label_of(h)).filter(|l| expected.contains(l)).collect();
        (found.iter().collect::<HashSet<_>>().len(), found.len())
    };
    let (distinct, right) = good(&delivered);
    let recall = distinct as f64 / expected.len() as f64;
    t.recall.push(recall);
    let precision = t.precision.push(right, delivered.len());
    let p5 = good(delivered.get(..5).unwrap_or(&delivered)).1 as f64 / 5.0;
    t.precision5.push(p5);
    let first = delivered.iter().position(|h| expected.contains(&label_of(h)));
    let reciprocal = first.map_or(0.0, |i| 1.0 / (i + 1) as f64);
    t.reciprocal.push(reciprocal);
    if let Some(name) = name {
        t.categories.entry(name.to_owned()).or_default().push((recall, p5, reciprocal));
    }
    // Plain text baseline: counts of the normalized words, no heading / path / graph bonus.
    let started = Instant::now();
    let folded = fold(query);
    let terms = split_ws(&folded);
    let count = |sec: &Row| terms.iter().map(|w| s(sec, "normalized").matches(w).count()).sum::<usize>();
    let mut baseline: Vec<(usize, &Row)> = sections.iter().map(|sec| (count(sec), sec)).collect();
    baseline.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| s(a.1, "path").cmp(s(b.1, "path"))).then(int(a.1, "start").cmp(&int(b.1, "start"))));
    let hits: Vec<&Row> = baseline.iter().take(5).filter(|b| b.0 > 0).map(|b| b.1).collect();
    t.baseline_ms.push(ms(started));
    let (distinct, right) = good(&hits);
    let baseline_recall = distinct as f64 / expected.len() as f64;
    t.baseline_recall.push(baseline_recall);
    t.baseline_precision.push(right, hits.len());
    let mut traced = 0;
    for hit in delivered.iter().filter(|h| s(h, "source_status") == "CURRENT" && int(h, "start").is_some_and(|n| n > 0)) {
        traced += usize::from(store.scope.read(s(hit, "path"))?.1 == s(hit, "hash"));
    }
    t.trace.push(traced, delivered.len());
    let mut row = obj! {"query" => query, "recall_at_5" => pyjson::f64_value(recall), "precision" => precision,
        "precision_at_5" => pyjson::f64_value(p5), "reciprocal_rank" => pyjson::f64_value(reciprocal), "baseline_recall_at_5" => pyjson::f64_value(baseline_recall),
        "output_chars" => len(&rendered), "search_ms" => pyjson::f64_value(num::round_n(took, 3))};
    if let (Some(c), Some(row)) = (name, row.as_object_mut()) {
        row.insert("category".into(), Value::from(c));
    }
    t.rows.push(row);
    Ok(())
}

pub fn run(store: &Store, question_file: &str) -> Res<Value> {
    const REPORT: &str = ".qkb/exports/benchmark.json";
    let normalized = slashes(question_file);
    let private = |part: &str| {
        let part = casefold(part);
        ["secrets", "credentials", "keys", ".ssh", ".aws"].contains(&part.as_str()) || part.starts_with(".env")
    };
    if !normalized.ends_with(".json") || normalized.split('/').any(private) {
        return Err(KErr::q("Benchmark input must be an explicitly selected nonsensitive repository JSON file"));
    }
    let questions = pyjson::loads(&read_text(&safe_path(&store.root, &normalized)?)?)?;
    let questions = questions.as_array().filter(|q| (1..=1000).contains(&q.len()));
    let questions = questions.ok_or_else(|| KErr::q("Benchmark requires 1..1000 labeled questions"))?;
    if s(&engine::status(store, false)?, "state") != "CURRENT" {
        return Err(KErr::q("Update the index before benchmarking"));
    }
    let sections = store.rows("SELECT * FROM sections ORDER BY path,start", [])?;
    let known: HashSet<Label> = sections.iter().map(label_of).collect();
    let mut t = Totals::default();
    for q in questions {
        measure(store, q, &sections, &known, &mut t)?;
    }
    let mut corpus_chars = 0;
    for f in store.rows("SELECT path FROM files", [])? {
        corpus_chars += len(&store.scope.read(s(&f, "path"))?.0);
    }
    let corpus = store.row("SELECT coalesce(sum(bytes),0) AS n FROM files", [])?.and_then(|r| int(&r, "n"));
    // Null: no question of that kind.
    let float = |values: &[f64]| if values.is_empty() { Value::Null } else { pyjson::f64_value(mean(values)) };
    let category = |(name, v): (&String, &Vec<(f64, f64, f64)>)| {
        let (recall, p5): (Vec<f64>, Vec<f64>) = v.iter().map(|x| (x.0, x.1)).unzip();
        let rank: Vec<f64> = v.iter().map(|x| x.2).collect();
        (name.clone(), obj! {"questions" => v.len(), "recall_at_5" => float(&recall), "precision_at_5" => float(&p5),
                             "mrr_at_5" => float(&rank)})
    };
    let categories: Row = t.categories.iter().map(category).collect();
    let average_chars = t.chars.iter().sum::<usize>() as f64 / t.chars.len() as f64;
    let reduction = (corpus_chars > 0).then(|| 1.0 - average_chars / corpus_chars as f64);
    let recorded = |key: &str| -> Res<f64> { Ok(store.getmeta(key)?.and_then(|v| py_float(&v)).unwrap_or(0.0)) };
    let mut report = obj! {"dataset" => normalized.as_str(), "questions" => questions.len(), "corpus_bytes" => corpus,
        "corpus_chars" => corpus_chars, "files" => store.count("files")?, "sections" => store.count("sections")?,
        "nodes" => store.count("nodes")?, "edges" => store.count("edges")?,
        "index_bytes" => std::fs::metadata(&store.path)?.len(),
        "indexed_content_bytes" => sections.iter().map(|x| s(x, "content").len()).sum::<usize>(),
        "recall_at_5" => float(&t.recall), "relevant_section_precision" => t.precision.mean(),
        "evidence_traceability" => t.trace.mean(), "baseline_recall_at_5" => float(&t.baseline_recall),
        "baseline_precision" => t.baseline_precision.mean(), "average_search_ms" => float(&t.search_ms),
        "baseline_average_search_ms" => float(&t.baseline_ms), "p50_search_ms" => percentile(&t.search_ms, 50),
        "p95_search_ms" => percentile(&t.search_ms, 95), "precision_at_5" => float(&t.precision5),
        "mrr_at_5" => float(&t.reciprocal),
        "by_category" => categories, "average_output_chars" => mean_int(&t.chars),
        "average_estimated_tokens_utf8_upper" => mean_int(&t.bytes), "context_reduction_chars" => reduction,
        "build_seconds" => recorded("last_build_seconds")?, "last_update_seconds" => recorded("last_update_seconds")?,
        "results" => t.rows,
        "scope_note" => "Measured labeled local retrieval only; not answer accuracy, semantic discovery equivalence, \
                         real-project token savings or end-to-end model cost"};
    if !t.no_answer.is_empty()
        && let Some(r) = report.as_object_mut()
    {
        let shares: Vec<f64> = t.no_answer.iter().map(|a| a.1).collect();
        let empty = t.no_answer.iter().filter(|a| a.0 == 0).count();
        let block = obj! {"questions" => shares.len(), "without_hits" => empty, "average_matched_share" => float(&shares)};
        r.insert("no_answer".into(), block);
    }
    let path = safe_path(&store.root, REPORT)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    fs::write_text_native(&path, &(pyjson::dumps(&report, Opts::utf8().indent(2)) + "\n"))?; // Python wrote this file in text mode
    if let Some(r) = report.as_object_mut() {
        r.insert("report".into(), Value::from(REPORT));
    }
    Ok(report)
}
