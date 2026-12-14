// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 04 app-crash-same-place
//  Nothing changed, but every crash points at the same spot.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind};

use super::shared::{app_crashes, crash_line, is_messenger, modules_of, plain};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 4,
    id: "app-crash-same-place",
    family: "app-crash",
    kind: FindingKind::Problem,
    title: "An app always crashes in the same file",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (file, crashes) in app_crashes(window) {
        if crashes.len() < 3 {
            continue;
        }
        let app = plain(&file);
        let modules = modules_of(&crashes);
        let draft = Draft::new(&RULE, &file, format!("{app} keeps crashing"))
            .effects(&crashes, |_, e| crash_line(app, e));
        found.push(match modules.as_slice() {
            // ntdll and friends are where crashes surface, not where they
            // start. Blaming them would blame Windows for every bad app.
            [module] if !is_messenger(module) && !module.eq_ignore_ascii_case(&file) => draft
                .cause(Confidence::Possible, module, format!("The crashes happen inside {module}"))
                .why(format!(
                    "All {} crash reports name {module}. It is loaded by {app} but is a separate file, often an add-in or a shared component.",
                    crashes.len()
                ))
                .next(format!("Turn off add-ins in {app}, or update the product that {module} belongs to."))
                .finish(),
            _ => draft
                .why("The crash reports do not point at one outside file, and nothing related changed.")
                .next(format!("Update {app}. If it continues, reinstall it."))
                .finish(),
        });
    }
    found
}
