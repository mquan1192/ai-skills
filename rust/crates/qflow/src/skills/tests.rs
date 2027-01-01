use super::*;
use crate::testkit::{run_in, solo_tree};

#[test]
fn the_list_and_the_patterns() {
    assert_eq!(qlib::re::force_all(&statics()), Vec::<String>::new());
    let all = known();
    for (name, tier) in [("q-code:rust", "listed"), ("q-lang:python", "signal"), ("q-code:port", "typed")] {
        assert_eq!(all.get(name).map(String::as_str), Some(tier), "{name}");
    }
}

#[test]
fn names_in_a_text() {
    let text = "1. Use the skill `q-code:rust` to fix it.\n2. /q-review:code, then q-code:rust again; q-lang:<lang>\n\
                3. xq-code:go q-code:go- https://q-x:80 q-db:5432 q-core:, q-review:spec-mine; q-api:latest.";
    let found = names(text);
    let found: Vec<(&str, usize)> = found.iter().map(|(n, l)| (n.as_str(), *l)).collect();
    assert_eq!(found, [("q-code:rust", 1), ("q-review:code", 2), ("q-review:spec-mine", 3), ("q-api:latest", 3)]);
}

#[test]
fn a_plan_is_checked() {
    let t = solo_tree("skills");
    t.write("plan.md", "Use the skill q-code:rust to change it.\nThen q-write:edit.\n");
    t.cmd("skills plan.md", &[]).ok().has("OK: 2 skill name(s), all exist.");
    t.write("plan2.md", "Use the skill q-write:rust.\nUse q-code:port and q-nope:x and q-code:nope.\n");
    let r = t.cmd("skills plan.md plan2.md", &[]);
    assert_eq!(r.exit, 1, "{}", r.out);
    r.has("FAIL plan2.md:1: q-write:rust does not exist; there is q-code:rust").has("FAIL: 2 of 6 skill name(s)");
    r.has("NOTE plan2.md:2: q-nope:x is no Q Kit skill (an image tag?)").has("q-code:nope does not exist; there is q-code:change");
    r.has("NOTE plan2.md:2: q-code:port is opened by the user only (/q-code:port)");
    t.write("plan3.md", "Use the skill q-cod:rust.\n");
    t.cmd("skills plan3.md", &[]).has("FAIL plan3.md:1: q-cod:rust does not exist; there is q-code:rust");
    t.write("plan4.md", "Then q-review:independent.\n");
    t.cmd("skills plan4.md", &[]).has("q-review:independent does not exist; it is now q-review:code (/q-review:code light)");
    t.write("plan5.md", "Skill: q-research:docs\nSkill: q-research:brief\n");
    t.cmd("skills plan5.md", &[])
        .has("q-research:docs does not exist; it is now q-research:web (/q-research:web docs)")
        .has("q-research:brief does not exist; it is now q-research:compare (/q-research:compare brief)");
    let r = t.cmd("skills plan2.md --json", &[]);
    let doc = pyjson::loads(&r.out).expect("json");
    assert_eq!((r.exit, &doc["count"], &doc["unknown"]), (1, &Value::from(4), &Value::from(2)));
    assert_eq!(t.cmd("skills no.md", &[]).has("no.md is not a file inside the project").exit, 2);
    assert_eq!(t.cmd("skills ../x.md", &[]).exit, 2);
    assert_eq!(t.cmd("skills plan.md --runs", &[]).exit, 2);
    t.cmd("skills", &[]).ok().has("listed (").has("typed (").has("q-review:code");
    run_in(&["skills", "-h"], None).ok().has("usage: q flow skills [FILE ...]");
}

#[test]
fn a_misspelled_plugin_is_not_an_image() {
    let all = known();
    for (name, near) in [
        ("q-code:x", true),
        ("q-cod:rust", true),
        ("q-reveiw:code", true),
        ("q-desgin:web", true),
        ("q-api:latest", false),
        ("q-db:latest", false),
        ("q-app:stable", false),
    ] {
        assert_eq!(near_plugin(name, &all), near, "{name}");
    }
}

#[test]
fn runs_are_counted() {
    let t = solo_tree("skill-runs");
    t.cmd("skills --runs", &[]).ok().has("no sub-agent run recorded");
    let line = |skills: &str, from: &str| format!("{{\"agent_id\":\"a\",\"skills\":{skills},\"skills_from\":\"{from}\"}}\n");
    let log = [
        line(r#"["q-code:rust","q-write:edit"]"#, "transcript"),
        line(r#"["q-code:rust"]"#, "report"),
        line(r#"["a free text, no name","review:PASS:by:owner"]"#, "transcript"),
        "{\"agent_id\":\"old\"}\n{ broken\n".to_owned(),
    ];
    t.write(AGENT_RUNS, &log.concat());
    let r = t.cmd("skills --runs", &[]);
    r.ok().has("4 sub-agent run(s), 2 opened a skill (1 by report).").has("  2  q-code:rust").has("  1  q-write:edit");
    let doc = pyjson::loads(&t.cmd("skills --runs --json", &[]).out).expect("json");
    assert_eq!((&doc["runs"], &doc["with_skill"]), (&Value::from(4), &Value::from(2)));
    assert_eq!(doc["skills"]["q-code:rust"], Value::from(2));
}
