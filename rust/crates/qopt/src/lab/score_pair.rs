//! `q lab score-pair A.jsonl B.jsonl`: two runs of one evaluation, case by case. New command, no Python source.
//! Reads the results files of `q lab trigger-eval run`, or any JSON lines with a case id and pass / fail. Writes nothing.

use qlib::args::{self, Opt, Pos, Spec};
use qlib::err::QErr;
use qlib::pyjson::{self, Opts, Value};
use qlib::{fs, obj, out, text};
use std::collections::HashMap;

const SELF: &str = "q lab score-pair";
const ID_KEYS: [&str; 5] = ["id", "case_id", "case", "task_id", "name"];
/// The fields that can say pass or fail. "ok" and "completed" in one of them say only that the run ended.
const PASS_KEYS: [&str; 7] = ["pass", "passed", "result", "outcome", "success", "ok", "status"];
/// These come before a `score`; `success`, `ok` and `status` can speak of the call and come after it.
const BEFORE_SCORE: usize = 4;
const COST_KEYS: [&str; 3] = ["cost", "cost_usd", "total_cost_usd"];
const TOKEN_KEYS: [&str; 2] = ["tokens", "total_tokens"];
/// Ids shown per list without `--all`.
const SHOWN: usize = 10;
const OUTPUT_CAP: usize = 28000;
/// Below this number of changed cases the exact test cannot reach 5 %, even with all changes in one direction.
const MIN_CHANGES: u64 = 6;

const SPEC: Spec = Spec::new(
    SELF,
    &[
        Opt::flag("all").help("every case id, not the first 10 of each list"),
        Opt::flag("json"),
    ],
    &[Pos::one("before"), Pos::one("after")],
);

/// The runs of one case in one file.
#[derive(Default)]
struct Case {
    id: String,
    /// Pass or fail of each valid run.
    runs: Vec<bool>,
    invalid: usize,
    /// Runs that ended and do not say whether the case passed.
    unclear: usize,
    /// Costs and token counts that are negative or no number.
    unusable: usize,
    cost: Vec<f64>,
    tokens: Vec<f64>,
    /// `should_trigger` of a trigger case: the case is another one when the two files disagree.
    should: Option<bool>,
}

impl Case {
    /// Half of the runs or more pass; a trigger case that must stay silent needs more than half, as in `trigger-eval
    /// score`. None = no valid run.
    fn passed(&self) -> Option<bool> {
        if self.runs.is_empty() || self.unclear > 0 {
            return None;
        }
        let good = 2 * self.runs.iter().filter(|r| **r).count();
        Some(if self.should == Some(false) { good > self.runs.len() } else { good >= self.runs.len() })
    }

    fn mixed(&self) -> bool {
        self.runs.contains(&true) && self.runs.contains(&false)
    }
}

#[derive(Default)]
struct Side {
    cases: Vec<Case>,
    at: HashMap<String, usize>,
    broken: usize,
}

impl Side {
    fn get(&self, id: &str) -> Option<&Case> {
        self.at.get(id).and_then(|&i| self.cases.get(i))
    }

    fn invalid(&self) -> usize {
        self.cases.iter().map(|c| c.invalid).sum()
    }

    fn unusable(&self) -> usize {
        self.cases.iter().map(|c| c.unusable).sum()
    }
}

fn shown_id(v: &Value) -> Option<String> {
    match v {
        Value::String(s) if !text::strip(s).is_empty() => Some(s.clone()),
        Value::Number(_) => Some(pyjson::repr(v)),
        _ => None,
    }
}

enum Outcome {
    Pass,
    Fail,
    /// "error", "timeout", "invalid": the run did not finish.
    Broken,
    /// "ok", "completed": the run ended, and nothing says how.
    Ended,
}

fn read_outcome(v: &Value) -> Option<Outcome> {
    let of = |good: bool| if good { Outcome::Pass } else { Outcome::Fail };
    match v {
        Value::Bool(b) => Some(of(*b)),
        Value::Number(n) if n.as_f64() == Some(1.0) => Some(Outcome::Pass),
        Value::Number(n) if n.as_f64() == Some(0.0) => Some(Outcome::Fail),
        Value::String(s) => match text::strip(s).to_lowercase().as_str() {
            "pass" | "passed" | "true" => Some(Outcome::Pass),
            "fail" | "failed" | "failure" | "false" => Some(Outcome::Fail),
            "error" | "timeout" | "invalid" | "crash" | "skipped" => Some(Outcome::Broken),
            "ok" | "success" | "succeeded" | "completed" | "complete" | "done" | "finished" => Some(Outcome::Ended),
            _ => None,
        },
        _ => None,
    }
}

/// None = nothing in the row speaks of an outcome. `binary` = every score of the file is 1 or 0; where a pass begins on
/// another scale is not known here.
fn outcome(run: &Value, binary: bool) -> Option<Outcome> {
    let mut said: Vec<(usize, Outcome)> = Vec::new();
    for (n, key) in PASS_KEYS.iter().enumerate() {
        // a status that is a number is an exit code or an HTTP status
        let value = run.get(*key).filter(|v| *key != "status" || v.is_string());
        said.extend(value.and_then(read_outcome).map(|o| (n, o)));
    }
    let clear = |o: &Outcome| matches!(o, Outcome::Pass | Outcome::Fail);
    if let Some(at) = said.iter().position(|(n, o)| *n < BEFORE_SCORE && clear(o)) {
        return Some(said.swap_remove(at).1);
    }
    if said.iter().any(|(_, o)| matches!(o, Outcome::Broken)) {
        return Some(Outcome::Broken);
    }
    if let Some(score) = run.get("score").filter(|v| !v.is_null()) {
        let read = read_outcome(score).filter(|o| binary && clear(o));
        return read.or_else(|| (!said.is_empty()).then_some(Outcome::Ended));
    }
    match said.iter().position(|(_, o)| clear(o)) {
        Some(at) => Some(said.swap_remove(at).1),
        None => said.pop().map(|(_, o)| o),
    }
}

/// The first of these fields that is there: a number from 0 up, or `Err` = a value that is none.
fn number(run: &Value, keys: &[&str]) -> Option<Result<f64, ()>> {
    let v = keys.iter().find_map(|k| run.get(*k).filter(|v| !v.is_null()))?;
    Some(v.as_f64().filter(|x| x.is_finite() && *x >= 0.0).ok_or(()))
}

fn tokens(run: &Value) -> Option<Result<f64, ()>> {
    number(run, &TOKEN_KEYS).or_else(|| {
        let from = run.get("usage").unwrap_or(run);
        match (number(from, &["input_tokens"]), number(from, &["output_tokens"])) {
            (Some(Ok(input)), Some(Ok(output))) => Some(Ok(input + output)),
            (Some(Err(())), _) | (_, Some(Err(()))) => Some(Err(())),
            (one, other) => one.or(other),
        }
    })
}

/// One run goes into its case. `Err` = no pass or fail in a run that counts as valid.
fn add_run(case: &mut Case, run: &Value, binary: bool) -> Result<(), ()> {
    let valid = run.get("valid").map_or_else(|| !run.get("error").is_some_and(pyjson::truthy), pyjson::truthy);
    let passed = match (valid, case.should, run.get("triggered")) {
        (false, _, _) => Outcome::Broken,
        (true, Some(should), Some(triggered)) if pyjson::truthy(triggered) == should => Outcome::Pass,
        (true, Some(_), Some(_)) => Outcome::Fail,
        _ => outcome(run, binary).ok_or(())?,
    };
    match passed {
        Outcome::Broken => {
            case.invalid += 1;
            return Ok(());
        }
        Outcome::Ended => {
            case.unclear += 1;
            return Ok(());
        }
        Outcome::Pass => case.runs.push(true),
        Outcome::Fail => case.runs.push(false),
    }
    for (value, list) in [(number(run, &COST_KEYS), &mut case.cost), (tokens(run), &mut case.tokens)] {
        match value {
            Some(Ok(v)) => list.push(v),
            Some(Err(())) => case.unusable += 1,
            None => {}
        }
    }
    Ok(())
}

/// The cases of a file. A row with `runs` holds all runs of its case, and a later one replaces it (as `--resume` of
/// trigger-eval writes it); several rows without `runs` are several runs.
fn read(path: &str) -> Result<Side, String> {
    let raw = std::fs::read(path).map_err(|e| format!("cannot read {path}: {e}"))?;
    let body = String::from_utf8(raw).map_err(|_| format!("{path} is not UTF-8"))?;
    let body = fs::universal_newlines(body.trim_start_matches('\u{feff}'));
    let mut side = Side::default();
    let mut rows = Vec::new();
    for (n, line) in text::splitlines(&body, false).iter().enumerate().filter(|(_, l)| !text::strip(l).is_empty()) {
        // Python writes a cost that is no number as a bare NaN, which is no JSON: read as a text, it is left out
        let named = || {
            ["-Infinity", "Infinity", "NaN"].iter().fold(line.to_string(), |s, w| {
                s.replace(&format!(": {w}"), &format!(": \"{w}\"")).replace(&format!(":{w}"), &format!(":\"{w}\""))
            })
        };
        match pyjson::loads(line).or_else(|_| pyjson::loads(&named())) {
            Ok(row) => rows.push((n, row)),
            Err(_) => side.broken += 1,
        }
    }
    let runs = rows.iter().flat_map(|(_, r)| r.get("runs").and_then(Value::as_array).map_or(std::slice::from_ref(r), Vec::as_slice));
    let mut scores = runs.filter_map(|r| r.get("score").and_then(Value::as_f64));
    let binary = scores.all(|x| x == 0.0 || x == 1.0);
    for (n, row) in rows {
        let Some(id) = ID_KEYS.iter().find_map(|k| row.get(*k).and_then(shown_id)) else {
            if row.get("tool").is_some() {
                continue; // the first line of a trigger-eval file
            }
            return Err(format!("{path} line {}: no case id; give one of {}", n + 1, ID_KEYS.join(", ")));
        };
        let i = *side.at.entry(id.clone()).or_insert_with(|| {
            side.cases.push(Case { id: id.clone(), ..Case::default() });
            side.cases.len() - 1
        });
        let Some(case) = side.cases.get_mut(i) else { continue };
        let should = row.get("should_trigger").map(pyjson::truthy);
        let missing = |()| {
            format!("{path} line {}: no pass or fail for {id}; give one of {} as true / false or pass / fail, or a score of 1 / 0", n + 1, PASS_KEYS.join(", "))
        };
        if let Some(runs) = row.get("runs").and_then(Value::as_array) {
            *case = Case { id: id.clone(), should, ..Case::default() };
            for run in runs {
                add_run(case, run, binary).map_err(missing)?;
            }
        } else {
            case.should = should.or(case.should);
            add_run(case, &row, binary).map_err(missing)?;
        }
    }
    if side.cases.is_empty() {
        return Err(format!("{path} holds no case"));
    }
    Ok(side)
}

/// Two-sided exact McNemar test (the sign test on the changed cases): the chance of a split at least this uneven when a
/// change is as likely in one direction as in the other.
fn exact_p(worse: u64, better: u64) -> f64 {
    let n = worse + better;
    let least = worse.min(better);
    // ln C(n, k) - n ln 2, so that a large n does not underflow
    let mut ln = -(n as f64) * std::f64::consts::LN_2;
    let mut tail = ln.exp();
    for k in 1..=least {
        ln += ((n - k + 1) as f64).ln() - (k as f64).ln();
        tail += ln.exp();
    }
    (2.0 * tail).min(1.0)
}

/// Wilson interval, 95 %, in percent.
fn interval(good: usize, all: usize) -> (f64, f64) {
    let (z, n) = (1.959_963_984_540_054_f64, all as f64);
    if all == 0 {
        return (0.0, 100.0);
    }
    let p = good as f64 / n;
    let base = 1.0 + z * z / n;
    let mid = (p + z * z / (2.0 * n)) / base;
    let half = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / base;
    ((mid - half).max(0.0) * 100.0, (mid + half).min(1.0) * 100.0)
}

fn mean(values: &[f64]) -> Option<f64> {
    // divided first: the sum of very large values is no number any more
    let n = values.len() as f64;
    if values.is_empty() { None } else { Some(values.iter().sum::<f64>() / n).filter(|m| m.is_finite()).or(Some(values.iter().map(|v| v / n).sum())) }
}

struct Pair {
    /// Case ids; see `LISTS` for the names.
    lists: [Vec<String>; 7],
    compared: usize,
    passed: [usize; 2],
    mixed: [usize; 2],
    /// `(mean of A, mean of B, cases)` over the cases that have the number in both files.
    cost: Option<(f64, f64, usize)>,
    tokens: Option<(f64, f64, usize)>,
}

const LISTS: [(&str, &str); 7] = [
    ("pass_to_fail", "pass -> fail"),
    ("fail_to_pass", "fail -> pass"),
    ("only_in_a", "only in A"),
    ("only_in_b", "only in B"),
    ("no_valid_run", "no valid run in A or B, left out"),
    ("case_changed", "should_trigger differs, left out"),
    ("unclear", "pass or fail unclear in A or B (the run ended, no result or a score that is not 1 or 0), left out"),
];

fn compare(a: &Side, b: &Side) -> Pair {
    let mut p = Pair { lists: Default::default(), compared: 0, passed: [0; 2], mixed: [0; 2], cost: None, tokens: None };
    let [worse, better, only_a, only_b, unrun, changed, unclear] = &mut p.lists;
    let (mut cost, mut token) = (Vec::new(), Vec::new());
    for x in &a.cases {
        let id = x.id.clone();
        let Some(y) = b.get(&x.id) else {
            only_a.push(id);
            continue;
        };
        if x.should != y.should {
            changed.push(id);
            continue;
        }
        if x.unclear + y.unclear > 0 {
            unclear.push(id);
            continue;
        }
        let (Some(before), Some(after)) = (x.passed(), y.passed()) else {
            unrun.push(id);
            continue;
        };
        p.compared += 1;
        p.passed[0] += usize::from(before);
        p.passed[1] += usize::from(after);
        p.mixed[0] += usize::from(x.mixed());
        p.mixed[1] += usize::from(y.mixed());
        cost.extend(mean(&x.cost).zip(mean(&y.cost)));
        token.extend(mean(&x.tokens).zip(mean(&y.tokens)));
        match (before, after) {
            (true, false) => worse.push(id),
            (false, true) => better.push(id),
            _ => {}
        }
    }
    only_b.extend(b.cases.iter().filter(|c| a.get(&c.id).is_none()).map(|c| c.id.clone()));
    let means = |v: &[(f64, f64)]| {
        let (x, y): (Vec<f64>, Vec<f64>) = v.iter().copied().unzip();
        mean(&x).zip(mean(&y)).map(|(x, y)| (x, y, v.len()))
    };
    p.cost = means(&cost);
    p.tokens = means(&token);
    p
}

/// `(code, sentence)`.
fn verdict(worse: u64, better: u64) -> (&'static str, String) {
    let (n, p) = (worse + better, exact_p(worse, better));
    if n < MIN_CHANGES {
        ("not_enough", format!(
            "not enough cases to tell: {n} changed, and fewer than {MIN_CHANGES} changes can never pass 5 %, even all in one direction. Add cases"
        ))
    } else if p < 0.05 {
        let (code, word) = if better > worse { ("b_better", "better") } else { ("b_worse", "worse") };
        (code, format!("B is {word} than A on these cases (p = {} < 0.05)", shown_p(p)))
    } else {
        ("no_difference_shown", format!(
            "no difference shown (p = {}). That is not proof that A and B are equal", shown_p(p)
        ))
    }
}

fn shown_p(p: f64) -> String {
    if p < 0.0001 { "below 0.0001".to_owned() } else { format!("{p:.4}") }
}

fn compared_line(what: &str, digits: usize, m: (f64, f64, usize)) -> String {
    let (a, b, n) = m;
    let rise = (b - a) / a * 100.0;
    let change = if rise.is_finite() { format!(" ({rise:+.1} %)") } else { String::new() };
    let shown = |v: f64| if v < 1e15 { format!("{v:.digits$}") } else { format!("{v:e}") };
    format!("{what} per run: A {}, B {}{change}, mean of {n} case(s) that have it in both files", shown(a), shown(b))
}

/// `q lab score-pair A.jsonl B.jsonl`
pub fn main(argv: &[String]) -> Result<i32, QErr> {
    let Some(args) = args::parse(&SPEC, argv)? else { return Ok(0) };
    let names = ["before", "after"].map(|n| args.pos(n).unwrap_or_default());
    let mut sides = Vec::new();
    for name in names {
        match read(name) {
            Ok(side) => sides.push(side),
            Err(why) => {
                out::err_line(&format!("score_pair: {why}"));
                return Ok(2);
            }
        }
    }
    let [a, b] = sides.as_slice() else { return Ok(2) };
    let p = compare(a, b);
    if p.compared == 0 {
        out::err_line("score_pair: the two files share no case with a valid run on both sides; nothing to compare");
        if let Some(ids) = p.lists.last().filter(|ids| !ids.is_empty()) {
            let first: Vec<String> = ids.iter().take(SHOWN).map(|id| text::slice(id, 0, Some(60)).to_owned()).collect();
            let more = if ids.len() > SHOWN { ", …" } else { "" };
            out::err_line(&format!(
                "score_pair: pass or fail is unclear in {} case(s): {}{more}. A status like \"ok\" says that the run ended; give pass as true / false or score as 1 / 0",
                ids.len(),
                first.join(", ")
            ));
        }
        return Ok(2);
    }
    let count = |i: usize| p.lists.get(i).map_or(0, Vec::len);
    let (worse, better) = (count(0) as u64, count(1) as u64);
    let (code, sentence) = verdict(worse, better);
    let broken = a.broken + b.broken;
    let incomplete = (2..LISTS.len()).any(|i| count(i) > 0) || broken > 0;
    let exit = i32::from(code == "b_worse" || incomplete);

    if args.flag("json") {
        let side = |i: usize, s: &Side| {
            let good = p.passed.get(i).copied().unwrap_or(0);
            let (low, high) = interval(good, p.compared);
            obj! {
                "file" => names.get(i).copied().unwrap_or_default(), "cases" => s.cases.len(), "passed" => good,
                "rate" => good as f64 / p.compared as f64, "ci95" => vec![low / 100.0, high / 100.0],
                "invalid_runs" => s.invalid(), "unreadable_lines" => s.broken, "unusable_numbers" => s.unusable(),
                "mixed_cases" => p.mixed.get(i).copied().unwrap_or(0)
            }
        };
        let pair = |m: Option<(f64, f64, usize)>| m.map_or(Value::Null, |(x, y, n)| obj! {"a" => x, "b" => y, "cases" => n});
        let mut keep = usize::MAX;
        loop {
            let mut data = obj! {
                "a" => side(0, a), "b" => side(1, b), "compared" => p.compared, "p_value" => exact_p(worse, better),
                "verdict" => code, "message" => sentence.clone(), "complete" => !incomplete,
                "cost_per_run" => pair(p.cost), "tokens_per_run" => pair(p.tokens)
            };
            let mut cut = false;
            if let Some(map) = data.as_object_mut() {
                for ((key, _), ids) in LISTS.iter().zip(&p.lists) {
                    cut |= ids.len() > keep;
                    let list: Vec<String> = ids.iter().take(keep).cloned().collect();
                    map.insert((*key).into(), obj! {"count" => ids.len(), "ids" => list});
                }
                map.insert("truncated".into(), Value::from(cut));
            }
            let s = pyjson::dumps(&data, Opts::utf8().indent(1));
            if text::len(&s) <= OUTPUT_CAP || keep == 0 {
                out::line(&s);
                return Ok(exit);
            }
            keep = keep.min(count(0).max(count(1)).max(count(2)).max(count(3)).max(count(4)).max(count(5)).max(count(6))) / 2;
        }
    }

    out::line(&format!("score_pair: {} case(s) in both files, A = {}, B = {}", p.compared, names[0], names[1]));
    for (i, (name, s)) in [("A", a), ("B", b)].into_iter().enumerate() {
        let good = p.passed.get(i).copied().unwrap_or(0);
        let (low, high) = interval(good, p.compared);
        let mut line = format!(
            "{name}: {good}/{} pass = {:.1} % (95 % interval {low:.1} to {high:.1})",
            p.compared,
            good as f64 / p.compared as f64 * 100.0
        );
        for (n, what) in [
            (s.invalid(), "invalid run(s), not counted"),
            (s.broken, "unreadable line(s)"),
            (p.mixed.get(i).copied().unwrap_or(0), "case(s) pass in some runs and fail in others"),
            (s.unusable(), "cost or token value(s) negative or not a number, left out"),
        ] {
            if n > 0 {
                line += &format!("; {n} {what}");
            }
        }
        out::line(&line);
    }
    let (mut room, mut more) = (if args.flag("all") { OUTPUT_CAP } else { usize::MAX }, false);
    for (i, ((_, title), ids)) in LISTS.iter().zip(&p.lists).enumerate() {
        if ids.is_empty() && i > 1 {
            continue;
        }
        let take = if args.flag("all") { ids.len() } else { SHOWN };
        let mut shown = Vec::new();
        for id in ids.iter().take(take) {
            let id = if args.flag("all") { id.clone() } else { text::slice(id, 0, Some(60)).to_owned() };
            let size = text::len(&id) + 2;
            if size > room {
                break;
            }
            room -= size;
            shown.push(id);
        }
        let left = ids.len() - shown.len();
        more |= left > 0;
        let tail = if left > 0 { format!(" … {left} more") } else { String::new() };
        let list = if ids.is_empty() { "none".to_owned() } else { shown.join(", ") + &tail };
        out::line(&format!("{title} ({}): {list}", ids.len()));
    }
    if more && !args.flag("all") {
        out::line(&format!("every id: {SELF} \"{}\" \"{}\" --all", names[0], names[1]));
    }
    if let Some(m) = p.cost {
        out::line(&compared_line("cost", 4, m));
    }
    if let Some(m) = p.tokens {
        out::line(&compared_line("tokens", 0, m));
    }
    out::line(&format!(
        "exact paired test (McNemar, two-sided): {} changed, {worse} worse and {better} better, p = {}",
        worse + better,
        shown_p(exact_p(worse, better))
    ));
    if incomplete {
        out::line("incomplete: some cases or lines are not in the comparison (see above); a gap that hits the hard cases tilts the result");
    }
    out::line(&format!("verdict: {sentence}"));
    Ok(exit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(a: &str, b: &str, more: &[&str]) -> (i32, String) {
        let d = fs::temp_dir("sp_").unwrap_or_default();
        let word = |n: &str| d.join(n).to_string_lossy().into_owned();
        std::fs::write(d.join("a.jsonl"), a).unwrap_or_default();
        std::fs::write(d.join("b.jsonl"), b).unwrap_or_default();
        let mut argv = vec![word("a.jsonl"), word("b.jsonl")];
        argv.extend(more.iter().map(|s| (*s).to_owned()));
        let (o, e, code) = out::capture(|| main(&argv).unwrap_or(99));
        std::fs::remove_dir_all(&d).unwrap_or_default();
        (code, o + &e)
    }

    /// `P` / `F` per case, ids c0, c1, …
    fn rows(marks: &str) -> String {
        marks.chars().enumerate().map(|(i, c)| format!("{{\"id\": \"c{i}\", \"pass\": {}}}\n", c == 'P')).collect()
    }

    fn close(x: f64, y: f64) -> bool {
        (x - y).abs() <= 1e-9 * y.abs().max(1.0)
    }

    // The numbers come from a separate calculation in Python (integers and fractions, no floats in the sum).
    #[test]
    fn statistics() {
        for (b, c, want) in [
            (0, 0, 1.0),
            (1, 1, 1.0),
            (5, 0, 0.0625),
            (0, 6, 0.03125),
            (3, 8, 0.2265625),
            (2, 10, 0.03857421875),
            (10, 25, 0.016_673_847_800_120_67),
            (400, 500, 0.000_956_444_136_918_946_1),
            (1000, 1100, 0.030_720_707_864_242_296),
        ] {
            assert!((exact_p(b, c) - want).abs() < 1e-9, "{b} {c}: {}", exact_p(b, c));
            assert!(close(exact_p(b, c), exact_p(c, b)));
        }
        for (good, all, low, high) in [
            (30, 40, 59.806_038_579_231_97, 85.812_881_360_903_7),
            (0, 10, 0.0, 27.753_279_986_288_9),
            (10, 10, 72.246_720_013_711_1, 100.0),
        ] {
            let (l, h) = interval(good, all);
            assert!((l - low).abs() < 1e-6 && (h - high).abs() < 1e-6, "{good}/{all}: {l} {h}");
        }
    }

    #[test]
    fn five_changes_can_never_tell() {
        let (code, text) = run(&rows("FFFFFPPP"), &rows("PPPPPPPP"), &[]);
        assert!(code == 0 && text.contains("verdict: not enough cases to tell: 5 changed"), "{text}");
        assert!(text.contains("fail -> pass (5): c0, c1, c2, c3, c4") && text.contains("p = 0.0625"), "{text}");
        let (code, text) = run(&rows("FFFFFFPP"), &rows("PPPPPPPP"), &[]);
        assert!(code == 0 && text.contains("verdict: B is better") && text.contains("p = 0.0313"), "{text}");
        let (code, text) = run(&rows("PPPPPPPP"), &rows("FFFFFFPP"), &[]);
        assert!(code == 1 && text.contains("verdict: B is worse") && text.contains("pass -> fail (6)"), "{text}");
        let (code, text) = run(&rows("PPPFFFFFFFF"), &rows("FFFPPPPPPPP"), &[]);
        assert!(code == 0 && text.contains("no difference shown (p = 0.2266)"), "{text}");
        assert!(run(&rows("PPFF"), &rows("PPFF"), &[]).1.contains("0 changed"));
    }

    #[test]
    fn missing_cases_and_invalid_runs() {
        let a = rows("PPF") + "{\"id\": \"gone\", \"passed\": \"pass\"}\n{\"id\": \"dead\", \"status\": \"pass\"}\n";
        let b = rows("PPF") + "{\"id\": \"new\", \"result\": \"FAIL\"}\n{\"id\": \"dead\", \"status\": \"timeout\"}\n{\"id\": \"c0\", \"pa";
        let (code, text) = run(&a, &b, &[]);
        assert_eq!(code, 1, "{text}");
        for want in [
            "3 case(s) in both files",
            "only in A (1): gone",
            "only in B (1): new",
            "no valid run in A or B, left out (1): dead",
            "1 invalid run(s), not counted; 1 unreadable line(s)",
            "incomplete:",
        ] {
            assert!(text.contains(want), "{want}: {text}");
        }
        assert!(run(&rows("P"), "{\"id\": \"other\", \"pass\": true}\n", &[]).1.contains("share no case"));
        assert_eq!(run(&rows("P"), "", &[]).0, 2);
        let (code, text) = run(&rows("P"), "{\"id\": \"c0\", \"score\": 0.7}\n", &[]);
        assert!(code == 2 && text.contains("line 1: no pass or fail for c0"), "{text}");
        assert!(run("{\"pass\": true}\n", &rows("P"), &[]).1.contains("line 1: no case id"));
    }

    #[test]
    fn a_run_that_ended_is_no_pass() {
        // `fields` for cases c0 to c6 against a file where all pass
        let of = |fields: &str| run(&(0..7).map(|i| format!("{{\"id\": \"c{i}\", {fields}}}\n")).collect::<String>(), &rows("PPPPPPP"), &[]);
        for fail in [
            "\"status\": \"ok\", \"score\": 0",
            "\"status\": \"completed\", \"score\": 0.0",
            "\"status\": \"completed\", \"pass\": false",
            "\"ok\": true, \"score\": 0",
            "\"success\": true, \"passed\": \"fail\"",
            "\"result\": \"ok\", \"score\": false",
            "\"result\": \"The answer is 7\", \"status\": \"failed\"",
            "\"score\": 0",
        ] {
            let (code, text) = of(fail);
            assert!(code == 0 && text.contains("fail -> pass (7)"), "{fail}: {text}");
        }
        for pass in [
            "\"status\": \"ok\", \"score\": 1",
            "\"status\": \"passed\"",
            "\"ok\": true",
            "\"success\": true, \"status\": \"completed\"",
            "\"status\": 0, \"pass\": true",
        ] {
            let (code, text) = of(pass);
            assert!(code == 0 && text.contains("A: 7/7") && text.contains("0 changed"), "{pass}: {text}");
        }
        for unclear in ["\"status\": \"ok\"", "\"status\": \"completed\"", "\"result\": \"success\"", "\"status\": \"ok\", \"score\": 0.4", "\"ok\": true, \"score\": 3"] {
            let (code, text) = of(unclear);
            assert!(code == 2 && text.contains("pass or fail is unclear in 7 case(s): c0, c1"), "{unclear}: {text}");
        }
        assert!(of("\"status\": \"error\", \"score\": 0").1.contains("share no case with a valid run"));
        // one unclear case is named and left out, and the comparison is not complete
        let (code, text) = run(&rows("PP"), "{\"id\": \"c0\", \"pass\": true}\n{\"id\": \"c1\", \"status\": \"ok\"}\n", &[]);
        assert!(code == 1 && text.contains("1 case(s) in both files") && text.contains("left out (1): c1"), "{text}");
        // 1 is the lowest score of a scale from 1 to 5
        let scale = "{\"id\": \"c0\", \"status\": \"ok\", \"score\": 1}\n{\"id\": \"c1\", \"status\": \"ok\", \"score\": 4}\n";
        assert!(run(scale, &rows("PP"), &[]).1.contains("unclear in 2 case(s): c0, c1"));
    }

    #[test]
    fn costs_that_are_no_costs() {
        let of = |a: &str, b: &str| {
            let line = |i: usize, c: &str| format!("{{\"id\": \"c{i}\", \"pass\": true, \"cost\": {c}, \"tokens\": 100}}\n");
            run(&(line(0, a) + &line(1, "0.2")), &(line(0, b) + &line(1, "0.4")), &[]).1
        };
        for bad in ["-1", "NaN", "Infinity", "\"free\""] {
            let text = of(bad, "0.4");
            assert!(text.contains("A: 2/2 pass") && text.contains("1 cost or token value(s) negative or not a number, left out"), "{bad}: {text}");
            assert!(text.contains("cost per run: A 0.2000, B 0.4000 (+100.0 %), mean of 1 case(s)"), "{bad}: {text}");
        }
        for text in [of("1e308", "1e308"), of("0", "0.1"), of("0.2", "1e308"), of("0.2", "0.4")] {
            assert!(!text.contains("inf") && !text.contains("NaN") && !text.contains("left out"), "{text}");
            assert!(text.lines().all(|l| l.len() < 200), "{text}");
        }
        assert!(!of("null", "0.4").contains("left out"));
    }

    #[test]
    fn several_runs_and_their_cost() {
        let line = |id: &str, pass: bool, cost: f64, tokens: i64| {
            format!("{{\"case\": \"{id}\", \"pass\": {pass}, \"cost_usd\": {cost}, \"usage\": {{\"input_tokens\": {tokens}, \"output_tokens\": 100}}}}\n")
        };
        // x: 2 of 3 pass; y: 1 of 3
        let a = [line("x", true, 0.1, 900), line("x", true, 0.1, 900), line("x", false, 0.1, 900), line("y", true, 0.3, 1900),
            line("y", false, 0.3, 1900), line("y", false, 0.3, 1900)].concat();
        let b = [line("x", false, 0.2, 900), line("y", true, 0.6, 1900)].concat();
        let (code, text) = run(&a, &b, &[]);
        assert_eq!(code, 0);
        assert!(text.contains("pass -> fail (1): x") && text.contains("fail -> pass (1): y"), "{text}");
        assert!(text.contains("2 case(s) pass in some runs and fail in others"), "{text}");
        assert!(text.contains("cost per run: A 0.2000, B 0.4000 (+100.0 %), mean of 2 case(s)"), "{text}");
        assert!(text.contains("tokens per run: A 1500, B 1500 (+0.0 %)"), "{text}");
    }

    #[test]
    fn trigger_eval_results() {
        let head = "{\"tool\": \"trigger_eval\", \"version\": \"1\", \"runs\": 2, \"at\": \"x\"}\n";
        let case = |id: &str, should: bool, runs: &[(bool, bool)]| {
            let runs: Vec<String> =
                runs.iter().map(|(v, t)| format!("{{\"valid\": {v}, \"triggered\": {t}, \"skills\": []}}")).collect();
            format!("{{\"id\": \"{id}\", \"should_trigger\": {should}, \"runs\": [{}]}}\n", runs.join(", "))
        };
        let a = [head.to_owned(), case("s-en-t01", true, &[(true, true), (true, false)]), case("s-en-n01", false, &[(true, false)]),
            case("s-en-n02", false, &[(true, false)])].concat();
        // the first row of t01 was cut by a timeout and runs again; n01 is triggered in half of its runs
        let b = [head.to_owned(), case("s-en-t01", true, &[(false, false)]), case("s-en-t01", true, &[(true, true)]),
            case("s-en-n01", false, &[(true, true), (true, false)]), case("s-en-n02", true, &[(true, true)])].concat();
        let (code, text) = run(&a, &b, &[]);
        assert!(text.contains("pass -> fail (1): s-en-n01") && text.contains("fail -> pass (0): none"), "{text}");
        assert!(code == 1 && text.contains("should_trigger differs, left out (1): s-en-n02"), "{text}");
        assert!(!text.contains("invalid run"), "{text}");
    }

    #[test]
    fn short_list_json_and_cap() {
        let (_, text) = run(&rows(&"P".repeat(30)), &rows(&"F".repeat(30)), &[]);
        assert!(text.contains("c9 … 20 more") && text.contains("--all") && !text.contains("c10"), "{text}");
        assert!(run(&rows(&"P".repeat(30)), &rows(&"F".repeat(30)), &["--all"]).1.contains("c29"));
        let (code, text) = run(&rows(&"P".repeat(9000)), &rows(&"F".repeat(9000)), &["--json"]);
        let data = pyjson::loads(&text).unwrap_or_default();
        assert_eq!((code, data["verdict"].as_str(), data["pass_to_fail"]["count"].as_i64()), (1, Some("b_worse"), Some(9000)));
        assert!(text.len() < 30000 && data["truncated"] == Value::Bool(true));
        assert!(run(&rows(&"P".repeat(9000)), &rows(&"F".repeat(9000)), &["--all"]).1.len() < 30000);
    }
}
