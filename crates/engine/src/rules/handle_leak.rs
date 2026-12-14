// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 13 handle-leak
//  The quiet leak: no memory, just thousands of doors left open.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, Role, HOUR};

use super::shared::{plain, steady_growth, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 13,
    id: "handle-leak",
    family: "handles",
    kind: FindingKind::Problem,
    title: "A process keeps opening things",
    check,
};

/// A healthy browser or Explorer sits at a few thousand.
const SUSPICIOUS: f32 = 10_000.0;

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for ((file, _pid), history) in window.processes() {
        let points: Vec<(i64, f32)> = history.iter().map(|(at, p)| (*at, p.handles as f32)).collect();
        let Some(growth) = steady_growth(&points, HOUR) else { continue };
        if growth.to < SUSPICIOUS || growth.to < 3.0 * growth.from {
            continue;
        }
        let app = plain(file);
        let (start, end) = (points[0].0, points[points.len() - 1].0);
        found.push(
            Draft::new(&RULE, file, format!("{app} keeps opening things and not closing them"))
                .cause(Confidence::Likely, file, format!("{app} has a handle leak"))
                .note(start, Role::Cause, HISTORY, format!("{app} had {:.0} handles open", growth.from))
                .note(end, Role::Effect, HISTORY, format!("It had {:.0} handles open", growth.to))
                .why(
                    "A handle is a ticket for a file, window or connection. When an app never returns them, Windows slows down and other apps can start to fail.",
                )
                .next(format!("Restart {app}, and check whether a newer version exists."))
                .finish(),
        );
    }
    found
}
