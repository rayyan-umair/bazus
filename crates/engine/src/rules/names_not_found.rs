// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 24 names-not-found
//  The internet works. The address book does not.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{ChangeKind, Finding, FindingKind, MINUTE};

use super::shared::{change_phrase, since_change, undo_step};
use super::Rule;
use crate::{draft::Draft, suspects, Window};

pub const RULE: Rule = Rule {
    number: 24,
    id: "names-not-found",
    family: "dns",
    kind: FindingKind::Problem,
    title: "Websites cannot be found",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let misses = window.events_of("DNS Client Events", &[1014]);
    // Burst, not trickle: a lone timeout happens on every network. And
    // several names, because one missing name is that website's problem.
    let burst = misses.windows(5).any(|five| five[4].at - five[0].at <= 30 * MINUTE);
    let mut sites: Vec<_> = misses.iter().filter_map(|e| e.subject()).collect();
    sites.sort_unstable();
    sites.dedup();
    if !burst || sites.len() < 2 {
        return Vec::new();
    }
    let times: Vec<_> = misses.iter().map(|e| e.at).collect();
    let draft = Draft::new(&RULE, "Name lookup", "Websites cannot be found")
        // Which websites is nobody's business but the reader's. Evidence can
        // travel to an office or an AI service; the Events screen stays here.
        .effects(&misses, |_, _| "A name lookup got no answer".into());
    let suspect =
        suspects::find(window, &["dns network"], &times, &[ChangeKind::Setting, ChangeKind::Driver]);
    vec![match suspect {
        Some(suspect) if suspect.weighing.linked => {
            let change = suspect.change;
            let why = format!(
                "Lookups started failing {}. {}",
                since_change(change, times[0]),
                suspect.weighing.doubts().unwrap_or_default()
            );
            draft
                .blame(&suspect, format!("{} is sending lookups to the wrong place", change_phrase(change)))
                .why(why.trim())
                .next(undo_step(change))
                .finish()
        }
        _ => draft
            .why("Network settings on this PC did not change, so the router or the provider is the first place to look.")
            .next("Restart the router. If other devices are fine, set DNS on this PC to automatic.")
            .finish(),
    }]
}
