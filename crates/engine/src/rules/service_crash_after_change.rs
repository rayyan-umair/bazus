// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 01 service-crash-after-change
//  The classic: it worked until something touched it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind};

use super::shared::{change_phrase, faulting_modules_near, times_word, undo_step, SCM, SERVICE_CRASHED};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 1,
    id: "service-crash-after-change",
    family: "service-crash",
    kind: FindingKind::Problem,
    title: "A service crashes after something changed",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (service, crashes) in window.events_by_subject(SCM, SERVICE_CRASHED) {
        let times: Vec<_> = crashes.iter().map(|e| e.at).collect();
        // A crash report written in the same minute names the file that
        // failed. That file name is often the only link back to a driver.
        let modules = faulting_modules_near(window, &times);
        let mut names = vec![service.as_str()];
        names.extend(modules.iter().map(String::as_str));

        let Some(suspect) = suspects::find(window, &names, &times, &[]) else { continue };
        if suspect.weighing.confidence() == Confidence::Unknown {
            continue; // Rule 2 reports the crashes without blaming anyone.
        }
        let change = suspect.change;
        let mut why = format!(
            "{service} first crashed {} after {} changed, and has crashed {} since.",
            gap(times[0] - change.at),
            change.subject,
            times_word(crashes.len()),
        );
        if let Some(module) = modules.first() {
            why += &format!(" The crash reports name {module}.");
        }
        if let Some(doubt) = suspect.weighing.doubts() {
            why += " ";
            why += doubt;
        }
        found.push(
            Draft::new(&RULE, &service, format!("{service} keeps crashing"))
                .blame(&suspect, format!("{} is crashing {service}", change_phrase(change)))
                .effects(&crashes, |_, _| format!("{service} stopped unexpectedly"))
                .why(why)
                .next(undo_step(change))
                .finish(),
        );
    }
    found
}
