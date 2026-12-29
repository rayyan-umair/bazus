// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 16 disk-filling
//  Simple arithmetic, done early enough to matter.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, ReadingKind, Role, DAY};

use super::shared::HISTORY;
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 16,
    id: "disk-filling",
    family: "disk-space",
    kind: FindingKind::Warning,
    title: "A drive is almost full",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (drive, readings) in window.readings_of(ReadingKind::DiskFree) {
        let (Some(first), Some(last)) = (readings.first(), readings.last()) else { continue };
        let days = (last.at - first.at) as f64 / DAY as f64;
        let lost = first.value - last.value;
        // Only project from at least three days. A single big download would
        // otherwise predict disaster by Thursday.
        let days_left = (days >= 3.0 && lost > 1.0).then_some(last.value / (lost / days));

        let nearly_full = last.value < 5.0;
        let soon_full = last.value < 20.0 && days_left.is_some_and(|d| d < 14.0);
        if !nearly_full && !soon_full {
            continue;
        }
        let mut draft = Draft::new(&RULE, drive, format!("Drive {drive} is {:.0}% full", 100.0 - last.value))
            .note(last.at, Role::Effect, HISTORY, format!("{:.0}% of {drive} is free", last.value));
        if lost > 1.0 {
            draft = draft.note(first.at, Role::Context, HISTORY, format!("{:.0}% was free", first.value));
        }
        draft = match days_left {
            Some(d) if d < 14.0 => draft
                .cause(Confidence::Likely, drive, "It is filling up steadily")
                .why(format!("It lost {lost:.0}% of its space in {days:.0} days. At that pace it is full in about {d:.0}.")),
            _ => draft
                .cause(Confidence::Likely, drive, "There is very little space left")
                .why("Windows needs free space for updates and for memory it moves to the disk. Below 5%, things start to fail in odd ways."),
        };
        found.push(draft.next("Open Settings, System, Storage, and start with the largest group.").finish());
    }
    found
}
