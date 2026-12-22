//! test_cards_manifest.py: baseline (write-once), added / changed / removed, rename rule, digest, links, bad zones,
//! single-file zones (also through gate, ticket freeze and release).

use super::outscan::dir_link;
use crate::core::sha256_text;
use crate::testkit::*;

const OUT: &str = "2026-11/09_01-fake-task/out";

fn baseline(card: &str) -> String {
    format!("docs/cards/{card}/baseline.manifest")
}

/// The `<hash>  <path>` lines of an output.
fn lines(r: &Ran) -> Vec<String> {
    let line = qlib::re::Re::new("^([0-9a-f]{64}|-)  ", 0).unwrap();
    r.out.lines().filter(|l| line.is_match(l)).map(str::to_owned).collect()
}

/// A card whose zones are files: `Tree::card` makes a folder for each zone, so the folder goes away again.
fn file_card(t: &Tree, card: &str, zones: &[&str], protected: &[&str]) {
    t.card(card, NewCard { zones, protected, ..NewCard::default() });
    std::fs::remove_dir(t.p(zones[0])).unwrap();
    t.ticket(card, 1, "LEAD", "BUILD", "P1", "ACCEPTED", Hand::default());
}

#[test]
fn baseline_changes_digest_links() {
    let t = tree("manifest");
    t.card(C, NewCard { zones: &[Z1, Z2], protected: &["scripts/process/"], ..NewCard::default() });
    let base = baseline(C);
    let (z1, z2) = (|f: &str| format!("{Z1}/{f}"), |f: &str| format!("{Z2}/{f}"));
    t.write("tools/fake/keep.txt", "keep");
    t.write("tools/fake/old.txt", "old content");
    t.write("scripts/process/guard.py", "guard");
    let show = || t.run(&["manifest", C]);
    let take = |role: &str| t.run(&["manifest", C, "--baseline", "--as", role]);
    show().refused(r"baseline\.manifest missing");
    take("BUILD").refused("");
    assert!(!t.exists(&base), "no open ticket for the caller");
    t.ticket(C, 1, "LEAD", "BUILD", "P1", "ACCEPTED", Hand::default());
    take("REVIEW").refused("");
    assert!(!t.exists(&base), "not the holder");
    take("BUILD").ok();
    let text = t.read(&base);
    let want =
        [("guard", "scripts/process/guard.py"), ("keep", "tools/fake/keep.txt"), ("old content", "tools/fake/old.txt")];
    assert_eq!(text, want.map(|(body, path)| format!("{}  {path}\n", sha256_text(body))).concat());
    take("BUILD").refused("write-once");
    assert_eq!(t.read(&base), text);

    // BUILD: a full copy of the targets into the zones, then edits
    t.write(&z1("keep.txt"), "keep"); // unchanged copy: not in the manifest
    t.write(&z1("new.txt"), "old content"); // old.txt renamed to new.txt
    t.write(&z1("guard.py"), "guard"); // protected file moved OUT of scripts/process/
    t.write(&z2("run.py"), "run");
    t.write(&z1("empty.txt"), "");
    t.write(&z1(".hidden"), "h");
    let r = show();
    r.ok().matches(r"protected: .*scripts/process/guard\.py \(removed\)");
    let got = lines(&r);
    let paths: Vec<&str> = got.iter().map(|l| l.split_once("  ").unwrap().1).collect();
    assert_eq!(
        paths,
        [
            "scripts/process/guard.py",
            "scripts/process/run.py",
            "tools/fake/.hidden",
            "tools/fake/empty.txt",
            "tools/fake/guard.py",
            "tools/fake/new.txt",
            "tools/fake/old.txt",
        ],
        "sorted by path, ordinal; a rename = the old path removed and the new one added"
    );
    assert!(got[0].starts_with("-  ") && got[6].starts_with("-  "), "{got:?}");
    assert!(got[5].starts_with(&sha256_text("old content")));
    let d1 = t.digest(C);
    assert_eq!(d1, sha256_text(&(got.join("\n") + "\n")), "digest = SHA-256 of the manifest text");
    assert_eq!(t.digest(C), d1);
    t.write(&z2("run.py"), "run!");
    assert_ne!(t.digest(C), d1);
    t.write(&z2("run.py"), "run");
    assert_eq!(t.digest(C), d1);
    if dir_link(&t.p("kb"), &t.p(&z1("junc"))) {
        show().refused("junction / symlink").has("junc");
    }
}

#[test]
fn bad_zones() {
    let t = tree("manifest2");
    let card = |name: &str, zones: &[&str]| {
        t.card(name, NewCard { zones, ..NewCard::default() });
        t.write(&baseline(name), "");
        t.run(&["manifest", name])
    };
    let a = format!("{OUT}/tools/a");
    card("002-zones", &[&a]).ok();
    std::fs::remove_dir(t.p(&a)).unwrap();
    t.run(&["manifest", "002-zones"]).refused("zone folder missing");
    let up = format!("{OUT}/../../kb");
    let private = format!("{OUT}/_m/part");
    for bad in [&up, &private, "kb/x", "C:/x/out/y", "2026-11/09_01-fake-task/in/x"] {
        card("003-bad", &[bad]).refused("REFUSED: zone");
    }
    card("004-overlap", &[&format!("{OUT}/tools"), &a]).refused("overlap");
    std::fs::create_dir_all(t.p(&a)).unwrap();
    t.write(&baseline("002-zones"), "not a manifest line");
    t.run(&["manifest", "002-zones"]).refused("malformed");
}

#[test]
fn single_file_zone() {
    let t = tree("filezone");
    let (card, readme, folder) = ("005-file", &format!("{OUT}/README.md"), &format!("{OUT}/tools/b"));
    let show = |card: &str| t.run(&["manifest", card]);
    let take = |card: &str| t.run(&["manifest", card, "--baseline", "--as", "BUILD"]);
    file_card(&t, card, &[readme, folder], &[]);
    t.write("README.md", "old readme");
    t.write("tools/b/x.txt", "x");
    take(card).ok();
    let want = [("old readme", "README.md"), ("x", "tools/b/x.txt")];
    assert_eq!(t.read(&baseline(card)), want.map(|(b, p)| format!("{}  {p}\n", sha256_text(b))).concat());
    t.write(readme, "old readme");
    t.write(&format!("{folder}/x.txt"), "x");
    show(card).ok().has("entries: 0").has(readme);
    t.write(readme, "new readme");
    show(card).has(&format!("{}  README.md", sha256_text("new readme"))).has("changed 1");
    let digest = t.digest(card);
    t.write(readme, "new readme!");
    assert_ne!(t.digest(card), digest);
    t.remove(readme);
    show(card).ok().matches(r"(?m)^-  README\.md$").has("removed 1");
    t.write(readme, "new readme");

    // a file zone whose live target does not exist yet
    let guide = "2026-11/09_02-other/out/docs/guide/NEW.md";
    file_card(&t, "006-added", &[guide], &[]);
    take("006-added").ok();
    assert_eq!(t.read(&baseline("006-added")), "");
    show("006-added").refused("zone folder missing").has("neither a folder nor a file");
    t.write(guide, "new guide");
    show("006-added").matches(r"(?m)^[0-9a-f]{64}  docs/guide/NEW\.md$").has("added 1");

    // file against folder overlap, <task>/out/ itself, file against folder mismatch
    let card = |name: &str, zones: &[&str]| {
        t.card(name, NewCard { zones, ..NewCard::default() });
        t.write(&baseline(name), "");
    };
    card("007-overlap", &[&format!("{OUT}/tools"), &format!("{folder}/x.txt")]);
    show("007-overlap").refused("overlap");
    for bad in [OUT, &format!("{OUT}/")] {
        card("008-out", &[bad]);
        show("008-out").refused("REFUSED: zone").has("not a zone");
    }
    card("009-mismatch", &[folder]);
    std::fs::remove_dir_all(t.p(folder)).unwrap();
    t.write(folder, "a file where the live target is a folder");
    show("009-mismatch").refused("is a file but the live target");
}

#[test]
fn single_file_zone_from_gate_to_release() {
    let t = tree("filezone-flow");
    let (card, target) = ("010-prot", "scripts/process/README.md");
    let (file, folder) = (format!("2026-11/09_03-proc/out/{target}"), "2026-11/09_03-proc/out/tools/t");
    t.set_cfg(|c| c["gate"]["tests"] = json(r#"[{"name": "unit", "run": "exit 0"}]"#));
    file_card(&t, card, &[&file, folder], &[target]);
    t.write(target, "live readme");
    t.cmd("manifest 010-prot --baseline --as BUILD", &[]).ok();
    t.write(&file, "changed readme");
    t.write(&format!("{folder}/notes.md"), "x");
    t.run(&["manifest", card]).matches(r"protected: .*scripts/process/README\.md \(changed\)");
    t.cmd("gate 010-prot --as BUILD", &[]).ok();
    let digest = t.digest(card);
    assert_eq!(t.json(&receipt(card))["manifest_digest"], digest);
    t.cmd("ticket done 010-prot --as BUILD --note", &["P1 done"]).ok();
    t.cmd("ticket send 010-prot --as BUILD --to REVIEW --phase REVIEW --note review", &[]).ok();
    let j = t.json(&handoff(card, 2));
    assert_eq!(j["manifest_digest"], digest);
    assert!(j["manifest"].to_string().contains(target));
    t.cmd("ticket accept 010-prot --as REVIEW", &[]).ok();
    t.cmd("ticket done 010-prot --as REVIEW --report receipts/review-01.md --note", &["PASS light review"]).ok();
    let dry = || t.cmd("release 010-prot --if-safe --as LEAD --dry-run", &[]);
    dry().refused("no Decisions line with the owner's quoted sentence");
    let page = format!("docs/cards/{card}/CARD.md");
    let line = "## Decisions\n- owner 13/11 16:30: \"ok install\" -> approves scripts/process/README.md\n";
    t.write(&page, &t.read(&page).replace("## Decisions\n", line));
    dry().ok().has("DRY RUN: all checks pass");
    t.write(target, "live readme edited after P1");
    dry().refused(r"live target changed since baseline\.manifest \(scripts/process/README\.md\)");
}
