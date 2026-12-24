//! tests/test_agents.py, fully offline: plan (request shape, same files -> same SHA-256), estimate (arithmetic on fixed
//! prices, the shipped price table), the four refusal rules of run, a run through a fake transport, and the key-leak
//! check: a canary key never reaches the output, the log or a file. curl itself is tried on a local listener.

use super::*;
use crate::testkit::{Ran, Tree, files_under, json, one_at_a_time, solo_tree};
use std::cell::Cell;
use std::io::{Read, Write};

const KEY_ENV: &str = "ANTHROPIC_API_KEY";
const TASK: &str = ".workflow/tasks/S-1/TASK.json";
const NOTE: &str = "- [ ] Tạo repo thử {session_id}\n";

#[test]
fn every_pattern_compiles() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
}

fn canary() -> String {
    format!("QKCANARY{}", qlib::rand::token_hex(16).unwrap())
}

/// A fake key in the shape of a real one, put together here.
fn ant_shaped() -> String {
    format!("sk-{}{}{}", "ant-", "api03-", qlib::rand::token_hex(32).unwrap())
}

/// A project with task S-1: complete spec, no automatic check, one input file.
fn tree(tag: &str, enabled: bool) -> Tree {
    let t = solo_tree(tag);
    t.write("notes/todo.md", NOTE);
    let task = obj! {
        "id" => "S-1", "title" => "Viết lại phần mở đầu", "write_set" => vec!["notes/intro.md"],
        "inputs" => vec![obj! {"path" => "notes/todo.md", "sha256" => core::sha256_text(NOTE)}],
        "done_when" => "tối đa 3 câu", "label" => "",
        "tier_inputs" => obj! {"spec_complete" => true, "auto_check" => false},
    };
    t.write(TASK, &core::to_json(&task));
    t.set_cfg(|c| c["api"]["enabled"] = enabled.into());
    t
}

fn file(kind: &str) -> String {
    format!(".workflow/log/agents/S-1.{kind}.json")
}

/// What the fake Managed Agents API saw: method, path, body, key and beta header.
struct Seen {
    method: String,
    path: String,
    body: Value,
    key: String,
    beta: String,
}

struct Fake {
    seen: RefCell<Vec<Seen>>,
    stop: &'static str,
    idle_after: usize,
    /// Path and answer of a request that fails.
    error: Option<(&'static str, u16, String)>,
    polls: Cell<usize>,
}

fn fake() -> Fake {
    Fake { seen: RefCell::default(), stop: "end_turn", idle_after: 2, error: None, polls: Cell::new(0) }
}

impl Fake {
    fn send(&self, r: &Request) -> Reply {
        let path = r.url.strip_prefix("https://api.anthropic.com").unwrap().to_owned();
        self.seen.borrow_mut().push(Seen {
            method: r.method.into(),
            path: path.clone(),
            body: r.body.as_deref().map(json).unwrap_or_default(),
            key: r.key.into(),
            beta: r.headers[2].1.into(),
        });
        if let Some((at, status, body)) = &self.error
            && path.starts_with(at)
        {
            return Ok((*status, body.clone()));
        }
        let answer = match (r.method, path.as_str()) {
            (_, "/v1/environments") => obj! {"id" => "env_fake1"},
            (_, "/v1/agents") => obj! {"id" => "agent_fake1", "version" => 1},
            (_, "/v1/sessions") => obj! {"id" => "sesn_fake1"},
            ("POST", _) => return Ok((200, String::new())),
            _ => {
                let n = self.polls.get() + 1;
                self.polls.set(n);
                let id = format!("e{n}");
                let running = obj! {"id" => id, "type" => "session.status_running"};
                if n < self.idle_after {
                    obj! {"data" => vec![running], "next_page" => format!("p={n}")}
                } else {
                    let said = vec![obj! {"type" => "text", "text" => "=== FILE notes/intro.md"}];
                    let message = obj! {"id" => "e8", "type" => "agent.message", "content" => said};
                    let usage = obj! {"id" => "e9", "type" => "session.usage", "usage" => obj! {"list_cost" => "12"}};
                    let reason = obj! {"type" => self.stop};
                    let idle = obj! {"id" => "e10", "type" => "session.status_idle", "stop_reason" => reason};
                    obj! {"data" => vec![message.clone(), message, usage, idle], "next_page" => Value::Null}
                }
            }
        };
        Ok((200, pyjson::dumps(&answer, pyjson::Opts::utf8())))
    }

    fn steps(&self) -> Vec<String> {
        self.seen.borrow().iter().map(|r| format!("{} {}", r.method, r.path)).collect()
    }
}

/// `ma-run <line>` on the project, with a key in the environment and this transport ('' = no key).
fn go_at(t: &Tree, line: &str, key: &str, send: &dyn Fn(&Request) -> Reply, clock: &dyn Fn() -> f64) -> Ran {
    let _one = one_at_a_time();
    let root = t.w.to_string_lossy();
    let argv: Vec<String> = line.split(' ').chain(["--root", &root]).map(str::to_owned).collect();
    let env = |name: &str| (name == KEY_ENV && !key.is_empty()).then(|| key.to_owned());
    let world = World { env: &env, send, sleep: &|_| {}, clock };
    let (o, e, exit) = qlib::out::capture(|| qlib::err::finish(run(&argv, &world)));
    Ran { exit, out: o + &e }
}

fn go(t: &Tree, line: &str, key: &str, send: &dyn Fn(&Request) -> Reply) -> Ran {
    go_at(t, line, key, send, &|| 0.0)
}

fn no_network(r: &Request) -> Reply {
    panic!("network use: {} {}", r.method, r.url)
}

/// A command that must not touch the network.
fn offline(t: &Tree, line: &str, key: &str) -> Ran {
    go(t, line, key, &no_network)
}

#[track_caller]
fn ready(t: &Tree) -> Value {
    offline(t, "plan S-1", "").ok();
    offline(t, "estimate S-1", "").ok();
    t.json(&file("estimate"))
}

// ---------------------------------------------------------------- plan

#[test]
fn the_plan_holds_every_request() {
    let t = tree("ma-plan", false);
    offline(&t, "plan S-1", "")
        .ok()
        .has("OK: plan S-1 sha256 ")
        .has("no network; file .workflow/log/agents/S-1.plan.json");
    let plan = &t.json(&file("plan"))["plan"];
    let of = |key: &str| (0..4).map(|n| s(plan["requests"][n].get(key))).collect::<Vec<String>>();
    assert_eq!(of("step"), ["environment", "agent", "session", "message"]);
    let events = "/v1/sessions/{session_id}/events";
    assert_eq!(of("path"), ["/v1/environments", "/v1/agents", "/v1/sessions", events]);
    // rule 6: default tier opus, effort medium
    assert_eq!([&plan["tier"], &plan["effort"], &plan["model"]], ["opus", "medium", "claude-opus-5-6"]);
    assert_eq!(plan["sessions"], 1);
    assert_eq!(plan["api"]["beta"], "managed-agents-2026-04-01");
    let agent = &plan["requests"][1]["body"];
    assert_eq!(agent["model"], obj! {"id" => "claude-opus-5-6", "effort" => "medium"});
    let web = core::as_values(agent["tools"][0].get("configs"));
    assert!(web.len() == 2 && web.iter().all(|c| c["enabled"] == false), "{web:?}");
    let session = &plan["requests"][2]["body"];
    assert_eq!(session["budget"]["max_list_cost"]["currency"], "USD");
    assert_eq!(session["async_tools"], obj! {"type" => "disabled"});
    let text = s(plan["requests"][3]["body"]["events"][0]["content"][0].get("text"));
    for part in ["Task S-1: Viết lại", "Write set: notes/intro.md", "--- notes/todo.md (sha256 ", "Tạo repo thử"]
    {
        assert!(text.contains(part), "{part}: {text}");
    }
}

#[test]
fn the_same_files_give_the_same_sha() {
    let t = tree("ma-sha", false);
    let sha = || {
        offline(&t, "plan S-1", "").ok();
        t.json(&file("plan"))["plan_sha256"].clone()
    };
    let first = sha();
    assert_eq!(sha(), first);
    let mut own = parse_json(TEMPLATE, "x").unwrap();
    own["tier"] = "haiku".into();
    t.write(".workflow/agents/agent.json", &core::to_json(&own));
    offline(&t, "plan S-1", "").ok().has("claude-haiku-5-5").has("agent template tier");
    assert_ne!(sha(), first);
}

#[test]
fn the_plan_refuses_a_changed_foreign_or_unreadable_input() {
    let t = tree("ma-input", false);
    t.write("notes/todo.md", "changed\n");
    offline(&t, "plan S-1", "").refused("notes/todo.md: SHA-256 differs");
    let with = |path: &str| {
        let mut task = t.json(TASK);
        task["inputs"] = vec![obj! {"path" => path}].into();
        t.write(TASK, &core::to_json(&task));
        offline(&t, "plan S-1", "")
    };
    with("../x.md").refused("outside the project");
    with("notes/none.md").refused("file not found");
    std::fs::write(t.p("notes/a.bin"), b"\0\x01\xff\0").unwrap();
    with("notes/a.bin").refused("not a text file");
    std::fs::write(t.p("notes/big.md"), "x".repeat(MAX_INPUT_BYTES + 1)).unwrap();
    with("notes/big.md").refused("larger than 200000 bytes");
    std::fs::write(t.p("notes/jp.md"), b"\x93\xfa\x96\x7b\n").unwrap();
    with("notes/jp.md").ok();
    assert!(t.read(&file("plan")).contains("日本"));
}

#[cfg(unix)]
#[test]
fn an_input_behind_a_link_out_of_the_project_is_refused() {
    let t = tree("ma-link", false);
    let out = t.top.0.join("outside.txt");
    crate::testkit::wf(&out, "private\n");
    std::fs::remove_file(t.p("notes/todo.md")).unwrap();
    std::os::unix::fs::symlink(&out, t.p("notes/todo.md")).unwrap();
    let mut task = t.json(TASK);
    task["inputs"] = vec![obj! {"path" => "notes/todo.md"}].into();
    t.write(TASK, &core::to_json(&task));
    offline(&t, "plan S-1", "").refused("outside the project");
}

#[test]
fn a_wrong_id_word_or_project_is_named() {
    let t = tree("ma-id", false);
    offline(&t, "plan ../x", "").refused("must be letters");
    offline(&t, "plan NOPE-1", "").refused("task NOPE-1 not found");
    assert_eq!(offline(&t, "fly S-1", "").has("invalid choice: 'fly'").exit, 2);
    assert_eq!(offline(&t, "plan", "").exit, 2);
    offline(&t, "run --help", "").ok().has("usage: q flow ma-run plan <ID>");
    let _one = one_at_a_time();
    let world = World { env: &|_| None, send: &no_network, sleep: &|_| {}, clock: &|| 0.0 };
    assert_eq!(run(&[], &world).unwrap_err().exit_code(), 1);
}

// ---------------------------------------------------------------- estimate

const FIXED: &str = r#"{"checked_at": "2026-12-18", "session_hour_usd": 0.08,
    "models": {"claude-opus-5-5": {"input_per_mtok": 4, "output_per_mtok": 20},
               "claude-haiku-5-5": {"input_per_mtok": 0.1, "output_per_mtok": 0.5, "long_context":
                   {"over_prompt_tokens": 100000, "input_per_mtok": 0.5, "output_per_mtok": 2.5}}},
    "estimate_defaults": {"turns": 2, "output_tokens_per_turn": 100, "chars_per_token": 3, "overhead_tokens": 0}}"#;

fn cost(model: &str, chars: i64, hours: f64, turns: i64, per_turn: i64) -> Result<Value, QErr> {
    let plan = obj! {"task" => "T", "model" => model, "sessions" => 1, "prompt_chars" => chars};
    estimate(&plan, &json(FIXED), hours, turns, per_turn)
}

#[test]
fn the_arithmetic_is_exact_and_rounds_up() {
    let e = cost("claude-opus-5-5", 3000, 1.0, 2, 100).unwrap();
    // prompt 1000 tokens; input 2 * 1000 + 100 * 2 * 1 / 2 = 2100; output 200
    assert_eq!([&e["prompt_tokens"], &e["input_tokens"], &e["output_tokens"]], [1000, 2100, 200]);
    // tokens 0.0124 -> 0.02; runtime 0.08; total 0.0924 -> 0.10
    assert_eq!([&e["token_usd"], &e["runtime_usd"], &e["total_usd"]], ["0.02", "0.08", "0.10"]);
    assert_eq!(cost("claude-opus-5-5", 3000, 2.5, 2, 100).unwrap()["runtime_usd"], "0.20");
}

#[test]
fn a_long_context_has_its_own_price() {
    let e = cost("claude-haiku-5-5", 3 * 99_000, 1.0, 1, 100).unwrap();
    assert_eq!(e["long_context_price"], false);
    let e = cost("claude-haiku-5-5", 3 * 99_000, 1.0, 20, 1000).unwrap();
    // 2,170,000 in and 20,000 out at 0.5 / 2.5 = 1.135 -> 1.14
    assert_eq!((&e["long_context_price"], &e["token_usd"]), (&true.into(), &"1.14".into()));
}

#[test]
fn what_cannot_be_counted_is_refused() {
    assert!(cost("x", 1, 1.0, 1, 1).unwrap_err().msg.contains("no price for x"));
    for (key, value) in [("chars_per_token", 1e-300), ("overhead_tokens", 1e19)] {
        let mut prices = json(FIXED);
        prices["estimate_defaults"][key] = value.into();
        let plan = obj! {"task" => "T", "model" => "claude-opus-5-5", "sessions" => 1, "prompt_chars" => 10};
        assert!(estimate(&plan, &prices, 1.0, 1, 1).unwrap_err().msg.contains("too large"), "{key}");
    }
    assert!(cost("claude-opus-5-5", 1, 1.0, i64::MAX, 2).unwrap_err().msg.contains("too large"));
}

#[test]
fn amounts() {
    let usd = |t: &str| Usd::parse(t).unwrap();
    for (t, cents) in [("4.50", 450), ("4.509", 450), ("9", 900), ("1e2", 10_000), ("0.001", 0), (".5", 50)] {
        assert_eq!(usd(t).floor_cents(), cents, "{t}");
    }
    for (t, up) in [("0.001", "0.01"), ("1.10", "1.10"), ("1.1000001", "1.11"), ("12", "12.00"), ("1e-05", "0.01")] {
        assert_eq!(usd(t).up_to_cent().unwrap(), up, "{t}");
    }
    for t in ["", "nan", "inf", "1,5", "--1", "1.2.3", "1e", ".", "1e99", "１"] {
        assert!(Usd::parse(t).is_none(), "{t}");
    }
    assert!(usd("-5") < Usd::ZERO && usd("0.10") == usd("0.1") && usd("3.069") < usd("3.07"));
}

#[test]
fn every_model_of_the_tier_table_has_a_price() {
    let prices = parse_json(PRICES, "x").unwrap();
    assert_eq!([&prices["checked_at"], &prices["batch_applies"]], [&Value::from("2026-12-22"), &false.into()]);
    for m in tiers::check_table(&parse_json(MODELS, "x").unwrap()).unwrap().models {
        assert!(prices["models"][&m.id]["input_per_mtok"].is_number(), "{}", m.id);
    }
    for id in ["claude-opus-5-5", "claude-sonnet-5-5"] {
        assert!(prices["models"][id]["input_per_mtok"].is_number(), "{id}");
    }
}

#[test]
fn the_estimate_fits_the_plan_and_names_the_caps() {
    let t = tree("ma-est", false);
    offline(&t, "estimate S-1", "").refused(r"run plan first\) not found");
    let est = ready(&t);
    assert_eq!(est["plan_sha256"], t.json(&file("plan"))["plan_sha256"]);
    assert_eq!(est["session_hours"], pyjson::f64_value(1.0));
    let r = offline(&t, "estimate S-1 --hours 3", "");
    r.ok()
        .has("| Session hours (each) | 3.0 |")
        .has("| Total USD (to approve) | ")
        .has("WARN session hours 3.0 > api.max_session_hours 1: run will refuse");
    for (more, why) in [
        ("--hours 0", "--hours must be more than 0"),
        ("--hours nan", "--hours must be more than 0"),
        ("--turns 0", "--turns must be 1 or more"),
        ("--output-per-turn x", "--output-per-turn must be a whole number"),
    ] {
        offline(&t, &format!("estimate S-1 {more}"), "").refused(why);
    }
    let mut saved = t.json(&file("plan"));
    saved["plan"]["model"] = "claude-haiku-5-5".into();
    t.write(&file("plan"), &core::to_json(&saved));
    offline(&t, "estimate S-1", "").refused("edited by hand");
}

// ---------------------------------------------------------------- the four rules of run: no request leaves

#[test]
fn run_is_refused_without_each_of_the_four_points() {
    let key = canary();
    let t = tree("ma-no", false);
    ready(&t);
    offline(&t, "run S-1 --approved-usd 100", &key).refused("api.enabled is not true");
    let t = tree("ma-no2", true);
    let r = offline(&t, "run S-1 --approved-usd 100", &key);
    r.refused("no estimate for S-1");
    let total = s(ready(&t).get("total_usd"));
    offline(&t, "run S-1 --approved-usd 100", "").refused("variable ANTHROPIC_API_KEY is not set");
    offline(&t, "run S-1 --approved-usd 100", "two\nlines").refused("holds a line break");
    offline(&t, "run S-1", &key).refused("--approved-usd is missing");
    let below = format!("{:.2}", total.parse::<f64>().unwrap() - 0.01);
    offline(&t, &format!("run S-1 --approved-usd {below}"), &key).refused("is below the estimate");
    for amount in ["-5", "nan", "0", "much", "0.009", "1e-38", "0.5e-37"] {
        offline(&t, &format!("run S-1 --approved-usd {amount}"), &key).refused("must be a positive amount");
    }
    offline(&t, "run S-1 --approved-usd 100 --poll-seconds 0", &key).refused("--poll-seconds must be 1..3600");
    let mut task = t.json(TASK);
    task["title"] = "another".into();
    t.write(TASK, &core::to_json(&task));
    offline(&t, "run S-1 --approved-usd 100", &key).refused("estimate was made for another plan");
    assert!(!t.exists(".workflow/log/agents/ma_run.log") && !t.exists(&file("run")));
}

#[test]
fn run_is_refused_over_the_caps() {
    let t = tree("ma-cap", true);
    offline(&t, "plan S-1", "").ok();
    offline(&t, "estimate S-1 --hours 2", "").ok();
    offline(&t, "run S-1 --approved-usd 1000", &canary()).refused("session hours 2.0 > api.max_session_hours 1");
    t.set_cfg(|c| c["api"]["max_sessions"] = 0.into());
    offline(&t, "run S-1 --approved-usd 1000", &canary()).refused("sessions 1 > api.max_sessions 0");
    t.set_cfg(|c| c["api"]["max_sessions"] = true.into());
    offline(&t, "plan S-1", "").refused("api.max_sessions must be a number >= 0");
}

#[test]
fn every_missing_point_is_named_at_once() {
    let t = tree("ma-all", false);
    let r = offline(&t, "run S-1", "");
    r.refused("api.enabled is not true").has("is not set").has("--approved-usd is missing").has("no estimate");
}

#[test]
fn a_key_in_the_config_is_refused_unseen() {
    let t = tree("ma-cfg", true);
    for value in [ant_shaped(), format!("AKIA{}", "Q".repeat(16)), "a b".into()] {
        t.set_cfg(|c| c["api"]["key_env"] = value.as_str().into());
        offline(&t, "plan S-1", "").refused("must be the NAME of an environment variable").lacks(&value);
    }
}

#[test]
fn only_a_variable_of_this_api_is_read() {
    let t = tree("ma-name", true);
    for name in ["GITHUB_TOKEN", "AWS_SECRET_ACCESS_KEY", "MY_ANTHROPIC_KEY", "anthropic_api_key"] {
        t.set_cfg(|c| c["api"]["key_env"] = name.into());
        offline(&t, "plan S-1", "").refused("starts with ANTHROPIC_ or CLAUDE_").has(name);
    }
    for name in ["ANTHROPIC_TEAM_KEY", "CLAUDE_TEAM_KEY"] {
        t.set_cfg(|c| c["api"]["key_env"] = name.into());
        offline(&t, "run S-1 --approved-usd 1", "").refused(&format!("variable {name} is not set"));
    }
}

// ---------------------------------------------------------------- run through the fake transport

#[test]
fn a_run_creates_sends_and_reads_until_idle() {
    let t = tree("ma-run", true);
    ready(&t);
    let (key, api) = (canary(), fake());
    let r = go(&t, "run S-1 --approved-usd 4.50", &key, &|r| api.send(r));
    r.ok().has("OK: run S-1 session sesn_fake1 status idle end_turn; 1 message(s); budget 4.50 USD");
    let events = "/v1/sessions/sesn_fake1/events";
    let want = [
        "POST /v1/environments",
        "POST /v1/agents",
        "POST /v1/sessions",
        &format!("POST {events}"),
        &format!("GET {events}"),
        &format!("GET {events}?page=p%3D1"),
    ];
    assert_eq!(api.steps(), want);
    let seen = api.seen.borrow();
    assert!(seen.iter().all(|r| r.key == key && r.beta == "managed-agents-2026-04-01"));
    let session = &seen[2].body;
    assert_eq!(session["agent"], obj! {"type" => "agent", "id" => "agent_fake1"});
    assert_eq!(session["environment_id"], "env_fake1");
    let cost = obj! {"amount" => "450", "currency" => "USD"};
    assert_eq!(session["budget"], obj! {"type" => "limit", "max_list_cost" => cost});
    // an input file that holds a placeholder is sent as it is
    let sent = s(seen[3].body["events"][0]["content"][0].get("text"));
    assert!(sent.contains(NOTE), "{sent}");
    let record = t.json(&file("run"));
    let ids = obj! {"environment" => "env_fake1", "agent" => "agent_fake1", "session" => "sesn_fake1"};
    assert_eq!(record["ids"], ids);
    assert_eq!(record["messages"], Value::from(vec!["=== FILE notes/intro.md"]));
    assert_eq!(record["usage"], obj! {"list_cost" => "12"});
    assert_eq!(t.read(".workflow/log/agents/ma_run.log").lines().count(), 6);
}

#[test]
fn a_waiting_session_needs_a_person() {
    let t = tree("ma-wait", true);
    ready(&t);
    let api = Fake { stop: "requires_action", ..fake() };
    let r = go(&t, "run S-1 --approved-usd 9", &canary(), &|r| api.send(r));
    assert_eq!(r.has("STOPPED: run S-1").has("NEXT: the session needs a person (requires_action)").exit, 3);
}

#[test]
fn the_hour_limit_sends_an_interrupt() {
    let t = tree("ma-hour", true);
    ready(&t);
    let api = Fake { idle_after: 99, ..fake() };
    let ticks = Cell::new(0.0);
    let clock = || {
        ticks.set(ticks.get() + 1801.0);
        ticks.get()
    };
    let r = go_at(&t, "run S-1 --approved-usd 9", &canary(), &|r| api.send(r), &clock);
    assert_eq!(r.exit, 3, "{}", r.out);
    let seen = api.seen.borrow();
    let last = seen.last().unwrap();
    assert_eq!((last.method.as_str(), &last.body["events"][0]["type"]), ("POST", &"user.interrupt".into()));
    assert_eq!(t.json(&file("run"))["stop_reason"], "hour_limit");
}

#[test]
fn an_error_is_told_and_recorded_with_what_was_made() {
    let t = tree("ma-err", true);
    ready(&t);
    let run = "run S-1 --approved-usd 9";
    let api = Fake { error: Some(("/v1/agents", 400, "{\"message\":\n\"bad model\"}".into())), ..fake() };
    go(&t, run, &canary(), &|r| api.send(r)).refused(r#"POST /v1/agents: HTTP 400: \{"message": "bad model"\}"#);
    let record = t.json(&file("run"));
    assert_eq!(record["ids"], obj! {"environment" => "env_fake1"});
    assert!(s(record.get("error")).contains("bad model"));
    go(&t, run, &canary(), &|_| Err("curl: (6) no host".into())).refused("no answer .curl: .6. no host.");
    go(&t, run, &canary(), &|_| Ok((200, "<html>".into()))).refused("answer is not JSON");
    go(&t, run, &canary(), &|_| Ok((200, r#"{"id": "../x"}"#.into()))).refused("environment create gave no id");
}

#[test]
fn an_amount_that_cannot_be_compared_is_below_the_estimate() {
    let usd = |t: &str| Usd::parse(t).unwrap();
    assert!(!covers(usd("1e-38"), usd("3.07")) && !covers(usd("3.06"), usd("3.07")));
    assert!(covers(usd("3.07"), usd("3.07")) && covers(usd("9"), usd("3.07")));
}

#[test]
fn the_hours_of_the_estimate_are_the_limit_of_the_run() {
    let t = tree("ma-short", true);
    offline(&t, "plan S-1", "").ok();
    offline(&t, "estimate S-1 --hours 0.1", "").ok();
    let api = Fake { idle_after: 99, ..fake() };
    let ticks = Cell::new(0.0);
    let clock = || {
        ticks.set(ticks.get() + 200.0);
        ticks.get()
    };
    go_at(&t, "run S-1 --approved-usd 9", &canary(), &|r| api.send(r), &clock);
    assert_eq!(t.json(&file("run"))["stop_reason"], "hour_limit");
    assert_eq!(api.polls.get(), 2, "360 seconds, not an hour");
}

#[test]
fn what_was_made_is_on_disk_before_the_next_request() {
    let t = tree("ma-early", true);
    ready(&t);
    let api = fake();
    let send = |r: &Request| {
        let made = if t.exists(&file("run")) { t.json(&file("run"))["ids"].as_object().unwrap().len() } else { 0 };
        assert_eq!(made, api.seen.borrow().len().min(3), "{} {}", r.method, r.url);
        api.send(r)
    };
    go(&t, "run S-1 --approved-usd 9", &canary(), &send).ok();
}

#[test]
fn a_failed_poll_is_tried_again_and_a_lost_session_is_interrupted() {
    let t = tree("ma-poll", true);
    ready(&t);
    let line = "run S-1 --approved-usd 9";
    let (api, failed) = (fake(), Cell::new(0));
    let shaky = |r: &Request| {
        if r.method == "GET" && failed.get() < 3 {
            failed.set(failed.get() + 1);
            return if failed.get() == 1 { Err("curl: (28) timed out".into()) } else { Ok((529, "busy".into())) };
        }
        api.send(r)
    };
    go(&t, line, &canary(), &shaky).ok().has("status idle end_turn");

    for broken in ["GET", "POST"] {
        let api = fake();
        let dead = |r: &Request| {
            let answer = api.send(r);
            if r.method == broken && r.url.contains("/events") { Err("curl: (6) no host".into()) } else { answer }
        };
        go(&t, line, &canary(), &dead).refused("events: no answer .curl: .6. no host");
        let seen = api.seen.borrow();
        let last = seen.last().unwrap();
        assert_eq!((last.method.as_str(), &last.body["events"][0]["type"]), ("POST", &"user.interrupt".into()));
        assert_eq!(t.json(&file("run"))["ids"]["session"], "sesn_fake1");
    }
}

// ---------------------------------------------------------------- the key never leaks

#[test]
fn the_key_is_never_printed_or_written() {
    for key in [canary(), ant_shaped(), format!("Q\"K\\{}", canary())] {
        let t = tree("ma-leak", true);
        let echo = |status: u16| Fake {
            error: Some(("/v1/sessions", status, format!("{}{key} echo {key}", "x".repeat(290)))),
            ..fake()
        };
        let said = obj! {"id" => "e1", "type" => "agent.message", "content" => vec![obj! {"type" => "text", "text" => key.as_str()}]};
        let idle = obj! {"id" => "e2", "type" => "session.status_idle", "stop_reason" => obj! {"type" => key.as_str()}};
        let page = pyjson::dumps(&obj! {"data" => vec![said, idle]}, pyjson::Opts::utf8());
        let (plain, refused) = (fake(), echo(401));
        let repeat = |r: &Request| {
            if r.method == "GET" { Ok((200, page.clone())) } else { plain.send(r) }
        };
        let approved = "run S-1 --approved-usd 9";
        let mut shown = String::new();
        for r in [
            offline(&t, "plan S-1", &key),
            offline(&t, "estimate S-1", &key),
            offline(&t, "run S-1", &key),
            offline(&t, "run S-1 --approved-usd 0.01", &key),
            go(&t, approved, &key, &|r| refused.send(r)),
            go(&t, approved, &key, &|_| Err(format!("curl said {key}"))),
            go(&t, approved, &key, &repeat),
        ] {
            shown += &r.out;
        }
        assert!(shown.contains("needs a person ([MASKED])"), "{shown}");
        let escaped = pyjson::dumps(&key.as_str().into(), pyjson::Opts::utf8());
        for leak in [key.as_str(), escaped.trim_matches('"'), &key[..key.len() - 8]] {
            assert!(!shown.contains(leak), "{shown}");
            for f in files_under(&t.w) {
                assert!(!String::from_utf8_lossy(&std::fs::read(t.p(&f)).unwrap()).contains(leak), "{f}");
            }
        }
    }
}

#[test]
fn a_key_shaped_text_is_masked_without_being_known() {
    let m = Masker::default();
    let key = ant_shaped();
    assert_eq!(m.text(&format!("キー{key}.")), "キー[MASKED].");
    m.add("abc"); // too short: it would blank half of every line
    assert_eq!(m.text("abc sk-short"), "abc sk-short");
}

#[test]
fn the_files_in_the_program_hold_no_key() {
    let files = [API.as_bytes(), PRICES, MODELS, TEMPLATE];
    for f in files.map(|f| std::str::from_utf8(f).unwrap()) {
        assert_eq!(core::find_secrets_in_text(f), []);
    }
    assert!(API.contains("\"base_url\": \"https://api.anthropic.com\""));
}

// ---------------------------------------------------------------- curl

/// One request to a listener on this machine; the raw request and what `curl` gave back.
fn local(answer: &'static str, protocol: &str, body: Option<String>) -> (String, Reply) {
    let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = server.local_addr().unwrap().port();
    server.set_nonblocking(true).unwrap();
    let done = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|scope| {
        let heard = scope.spawn(|| {
            let mut got = Vec::new();
            while !done.load(std::sync::atomic::Ordering::Relaxed) {
                let Ok((mut c, _)) = server.accept() else {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                };
                c.set_nonblocking(false).unwrap();
                c.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
                let mut part = [0; 65536];
                while let Ok(n) = c.read(&mut part)
                    && n > 0
                {
                    got.extend(&part[..n]);
                }
                c.write_all(answer.as_bytes()).unwrap();
                break;
            }
            String::from_utf8(got).unwrap()
        });
        let request = Request {
            method: "POST",
            url: format!("http://127.0.0.1:{port}/v1/x"),
            headers: [("content-type", "application/json"), ("a", "b\"c\\d"), ("e", "f")],
            key: "QKCANARY-local",
            body,
            timeout: Duration::from_secs(20),
        };
        let reply = curl(&request, protocol);
        done.store(true, std::sync::atomic::Ordering::Relaxed);
        (heard.join().unwrap(), reply)
    })
}

#[test]
fn curl_sends_the_request_as_it_is() {
    let body = "{\"t\": \"Tạo 日本 \\\\ \\\" \\n @x\t\"}";
    let answer = "HTTP/1.1 201 Created\r\nContent-Length: 8\r\nConnection: close\r\n\r\n{\"a\":\n1}";
    let (heard, reply) = local(answer, "=http", Some(body.into()));
    assert_eq!(reply, Ok((201, "{\"a\":\n1}".into())));
    let (head, got) = heard.split_once("\r\n\r\n").unwrap();
    assert_eq!(got, body);
    assert!(head.starts_with("POST ") && head.contains("/v1/x HTTP/1.1\r\n"), "{head}");
    assert!(head.contains("x-api-key: QKCANARY-local"), "{head}");
    assert!(head.contains("a: b\"c\\d"), "{head}");
}

/// Older versions of curl stop at a config line of 100 KB.
#[test]
fn a_large_body_is_sent_whole_and_is_no_config_line() {
    let body = format!("{{\"t\": \"{}\"}}", "日本\\n".repeat(40_000));
    let answer = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}";
    let (heard, reply) = local(answer, "=http", Some(body.clone()));
    assert_eq!(reply, Ok((200, "{}".into())));
    assert!(heard.split_once("\r\n\r\n").unwrap().1 == body);
    let request = Request {
        method: "POST",
        url: "https://x".into(),
        headers: [("a", "b"), ("c", "d"), ("e", "f")],
        key: "k",
        body: Some(body),
        timeout: Duration::from_secs(1),
    };
    assert!(config(&request).len() < 1000);
}

#[test]
fn curl_refuses_another_protocol() {
    let (heard, reply) = local("", "=https", None);
    assert!(heard.is_empty() && reply.is_err(), "{heard} {reply:?}");
}
