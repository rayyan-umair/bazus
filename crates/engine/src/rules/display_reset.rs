// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 08 display-reset
//  The graphics driver froze and Windows restarted it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{ChangeKind, Finding, FindingKind};

use super::shared::{change_phrase, times_word, undo_step};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 8,
    id: "display-reset",
    family: "display",
    kind: FindingKind::Problem,
    title: "The screen goes black for a moment",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let resets = window.events_of("Display", &[4101]);
    if resets.len() < 2 {
        return Vec::new();
    }
    let times: Vec<_> = resets.iter().map(|e| e.at).collect();
    let draft = Draft::new(&RULE, "Display", "The graphics driver keeps stopping")
        .effects(&resets, |_, _| "The graphics driver stopped and was restarted".into());

    let suspect = suspects::find(window, &["display graphics"], &times, &[ChangeKind::Driver]);
    vec![match suspect {
        Some(suspect) if suspect.weighing.linked => {
            let change = suspect.change;
            let why = format!(
                "It stopped {} after the graphics driver changed, and never in the recorded time before. {}",
                times_word(resets.len()),
                suspect.weighing.doubts().unwrap_or_default()
            );
            draft
                .blame(&suspect, format!("{} is unstable on this PC", change_phrase(change)))
                .why(why.trim())
                .next(undo_step(change))
                .finish()
        }
        _ => draft
            .why("The graphics driver did not change recently. Heat or a failing graphics card can also do this.")
            .next("Update the graphics driver. If it continues, check the temperature while a game or video runs.")
            .finish(),
    }]
}
