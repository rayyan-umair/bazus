// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 07 sudden-restart
//  The hardest one to be honest about: often the logs do not know.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, Role, MINUTE};

use super::shared::HISTORY;
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 7,
    id: "sudden-restart",
    family: "power",
    kind: FindingKind::Problem,
    title: "The PC restarted without shutting down",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let stops = window.events_of("WER-SystemErrorReporting", &[1001]);
    let restarts: Vec<_> = window
        .events_of("Kernel-Power", &[41])
        .into_iter()
        // Windows logs 41 after a blue screen too. Rule 6 owns those.
        .filter(|r| !stops.iter().any(|s| (s.at - r.at).abs() < 15 * MINUTE))
        .collect();
    let Some(latest) = restarts.last() else { return Vec::new() };

    let mut draft = Draft::new(&RULE, "Windows", "The PC restarted without shutting down")
        .effects(&restarts, |_, _| "Windows started again without a clean shutdown".into());
    if let Some(last) = window.samples.iter().rev().find(|s| s.at < latest.at) {
        draft = draft.note(last.at, Role::Context, HISTORY, "Last normal activity recorded");
    }

    // Event 41 stores this only when somebody held the power button.
    let held = restarts.iter().all(|e| e.field(&["PowerButtonTimestamp"]).is_some_and(|t| t != "0"));
    vec![if held {
        draft
            .cause(Confidence::Likely, "Power button", "Somebody held the power button")
            .why("Windows recorded the power button being held down just before it went off.")
            .next("If the PC had frozen, look at what happened in the minutes before.")
            .finish()
    } else {
        draft
            .why("There is no crash file and no planned restart. A power cut, a hardware fault or a pulled plug all look like this.")
            .next("If it happens again, note whether other devices lost power, then check the cable and the power supply.")
            .finish()
    }]
}
