// ═══════════════════════════════════════════════════════════════════════
//  bazus · lab / every fault
//  The test that matters most: does Bazus get it right?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{collections::HashSet, path::Path};

use bazus_engine::{investigate, RULES};
use bazus_lab::{judge, load, Case, Mark, Method};

fn folder(name: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lab").join(name)
}

fn failures(cases: &[Case]) -> Vec<String> {
    cases
        .iter()
        .filter_map(|case| {
            let findings = investigate(&case.replay().expect(&case.title));
            let mark = judge(case.expect.as_ref(), &findings);
            (mark != Mark::Right).then(|| format!("{:02} {}: {mark:?}", case.number, case.title))
        })
        .collect()
}

#[test]
fn every_fault_is_explained_correctly() {
    let wrong = failures(&load(&folder("faults")).unwrap());
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

#[test]
fn no_decoy_gets_an_innocent_blamed() {
    let wrong = failures(&load(&folder("decoys")).unwrap());
    assert!(wrong.is_empty(), "\n{}\n", wrong.join("\n"));
}

#[test]
fn every_rule_has_a_fault_to_prove_itself_on() {
    let faults = load(&folder("faults")).unwrap();
    let tested: HashSet<_> =
        faults.iter().filter_map(|f| f.expect.as_ref()).map(|e| e.rule.as_str()).collect();
    let untested: Vec<_> = RULES.iter().map(|r| r.id).filter(|id| !tested.contains(id)).collect();
    assert!(untested.is_empty(), "no fault for {untested:?}");
}

#[test]
fn every_script_that_is_promised_exists() {
    for fault in load(&folder("faults")).unwrap() {
        let has_script = std::fs::read_dir(folder("faults")).unwrap().flatten().any(|entry| {
            entry.file_name().to_string_lossy().starts_with(&format!("{:02}-", fault.number))
                && entry.path().join("run.ps1").exists()
        });
        assert_eq!(has_script, fault.method != Method::Replay, "{:02} {}", fault.number, fault.title);
    }
}

/// Cutting a story off early must never make Bazus more certain of the wrong
/// thing. People open the app while trouble is still unfolding.
#[test]
fn half_a_story_never_causes_false_blame() {
    for fault in load(&folder("faults")).unwrap() {
        let records = fault.replay().unwrap();
        for tenths in 3..10 {
            let part = &records[..records.len() * tenths / 10];
            let mark = judge(fault.expect.as_ref(), &investigate(part));
            assert!(!matches!(mark, Mark::FalseBlame { .. }), "{:02} at {tenths}0%: {mark:?}", fault.number);
        }
    }
}
