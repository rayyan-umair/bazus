// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 10 processor-hog
//  Somebody is using everyone else's share.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Role, MINUTE};

use super::shared::{length, plain, shares_of, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 10,
    id: "processor-hog",
    family: "slow-cpu",
    kind: FindingKind::Problem,
    title: "One process kept the processor busy",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let runs = window.runs(5 * MINUTE, |s| s.cpu >= 85.0);
    let Some(run) = runs.iter().max_by_key(|r| length(r)) else { return Vec::new() };
    let (start, end) = (run[0].at, run[run.len() - 1].at);
    let shares = shares_of(run, |p| p.cpu);
    let Some((name, share)) = shares.first() else { return Vec::new() };

    let level = if run.iter().all(|s| s.cpu >= 85.0) {
        "The processor went over 85% and stayed there"
    } else {
        "The processor was over 85% most of the time"
    };
    let draft = Draft::new(&RULE, "Processor", "The processor was fully busy")
        .note(start, Role::Effect, HISTORY, level)
        .note(end, Role::Context, HISTORY, format!("It calmed down after {}", gap(end - start)));
    vec![if *share >= 0.6 {
        let app = plain(name);
        let what = format!("{app} used {:.0}% of the processor time", share * 100.0);
        draft
            .cause(Confidence::Likely, name, format!("{app} was using most of the processor"))
            .note(start, Role::Cause, HISTORY, what)
            .why(format!(
                "The processor was busy for {}, and {app} did {:.0}% of the work.",
                gap(end - start),
                share * 100.0
            ))
            .next(format!(
                "If you asked {app} to do something heavy, this is normal. If not, save your work and restart it."
            ))
            .finish()
    } else {
        draft
            .why("The work was spread over many processes, so no single one is to blame.")
            .next("Close what you are not using. If it happens daily, look at what starts with Windows.")
            .finish()
    }]
}
