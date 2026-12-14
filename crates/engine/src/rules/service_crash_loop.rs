// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 02 service-crash-loop
//  Repeated crashes with nobody to blame are still worth reporting.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind};

use super::shared::{faulting_modules_near, SCM, SERVICE_CRASHED};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 2,
    id: "service-crash-loop",
    family: "service-crash",
    kind: FindingKind::Problem,
    title: "A service crashes again and again for no visible reason",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (service, crashes) in window.events_by_subject(SCM, SERVICE_CRASHED) {
        // Windows restarts a crashed service by itself. Once or twice a
        // fortnight is noise; three times is a pattern.
        if crashes.len() < 3 {
            continue;
        }
        let times: Vec<_> = crashes.iter().map(|e| e.at).collect();
        let modules = faulting_modules_near(window, &times);
        let draft = Draft::new(&RULE, &service, format!("{service} keeps crashing"))
            .effects(&crashes, |_, _| format!("{service} stopped unexpectedly"));
        found.push(match modules.as_slice() {
            // One file every time is a real lead, even without a change.
            [module] => draft
                .cause(Confidence::Possible, module, format!("The crashes happen inside {module}"))
                .why(format!(
                    "Every crash report names {module}. Nothing related changed recently, so Bazus cannot say why it started."
                ))
                .next(format!("Find out which product {module} belongs to and update or reinstall it."))
                .finish(),
            _ => draft
                .why("Nothing that changed recently seems connected to it.")
                .next("Check whether the product this service belongs to has an update.")
                .finish(),
        });
    }
    found
}
