// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 14 slow-startup
//  Nobody notices five seconds. Everybody notices forty.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{ChangeKind, Confidence, Finding, FindingKind, Reading, ReadingKind, Role, DAY};

use super::shared::HISTORY;
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 14,
    id: "slow-startup",
    family: "startup",
    kind: FindingKind::Warning,
    title: "Startup is getting slower",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut piles = window.readings_of(ReadingKind::StartupSeconds);
    let Some(starts) = piles.pop_first().map(|(_, readings)| readings) else { return Vec::new() };
    let additions: Vec<_> = window
        .changes
        .iter()
        .copied()
        .filter(|c| matches!(c.kind, ChangeKind::Startup | ChangeKind::Service) && c.before.is_none())
        .collect();

    for change in additions.iter().rev() {
        let (before, after): (Vec<_>, Vec<_>) = starts.iter().partition(|r| r.at < change.at);
        // Two on each side at least. A single slow start is usually Windows
        // finishing an update.
        if before.len() < 2 || after.len() < 2 {
            continue;
        }
        let (was, is) = (median(&before), median(&after));
        if is < was * 1.25 || is - was < 8.0 {
            continue;
        }
        let rivals = additions.iter().filter(|c| (c.at - change.at).abs() < DAY).count() - 1;
        let confidence = if rivals == 0 { Confidence::Likely } else { Confidence::Possible };
        return vec![Draft::new(&RULE, "Startup", "Windows takes longer to start")
            .cause(confidence, &change.subject, format!("{} now starts with Windows", change.subject))
            .note(
                change.at,
                Role::Cause,
                "Change history",
                format!("{} was added to startup", change.subject),
            )
            .note(
                before[before.len() - 1].at,
                Role::Context,
                HISTORY,
                format!("Startup took about {was:.0} seconds"),
            )
            .note(
                after[after.len() - 1].at,
                Role::Effect,
                HISTORY,
                format!("Startup takes about {is:.0} seconds"),
            )
            .why(format!(
                "Startup went from about {was:.0} to {is:.0} seconds right after {} was added.",
                change.subject
            ))
            .next(format!(
                "Turn {} off under Settings, Apps, Startup. It can still be opened by hand.",
                change.subject
            ))
            .finish()];
    }
    Vec::new()
}

/// The middle value, so one terrible morning does not move it.
fn median(readings: &[&&Reading]) -> f64 {
    let mut values: Vec<f64> = readings.iter().map(|r| r.value).collect();
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}
