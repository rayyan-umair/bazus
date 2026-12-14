// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 25 battery-worn
//  Batteries age quietly, then all at once on a train.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, ReadingKind, Role};

use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 25,
    id: "battery-worn",
    family: "battery",
    kind: FindingKind::Warning,
    title: "The battery is worn out",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (battery, readings) in window.readings_of(ReadingKind::BatteryHealth) {
        let Some(last) = readings.last() else { continue };
        // Some batteries report nonsense for a day after a firmware update.
        // Below 5% the laptop would hardly switch on, so treat it as noise.
        if last.value >= 60.0 || last.value < 5.0 {
            continue;
        }
        found.push(
            Draft::new(&RULE, battery, "The battery is worn out")
                .cause(Confidence::Likely, battery, "It has aged")
                .note(
                    last.at,
                    Role::Effect,
                    "Battery self-check",
                    format!("A full charge holds {:.0}% of what it did when new", last.value),
                )
                .why(format!("At {:.0}%, expect a bit more than half the time you had when the laptop was new, and sudden drops near the end.", last.value))
                .next("Plan to replace it. Until then, plug in before anything important.")
                .finish(),
        );
    }
    found
}
