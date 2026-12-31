// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 09 disk-contention
//  The processor was bored, the disk was drowning, and the windows froze.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Role, MINUTE};

use super::shared::{length, plain, shares_of, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 9,
    id: "disk-contention",
    family: "slow",
    kind: FindingKind::Problem,
    title: "Everything waited for the disk",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let runs = window.runs(2 * MINUTE, |s| s.disk >= 90.0);
    // Report the worst stretch; the rest of the story is usually the same.
    let Some(run) = runs.iter().max_by_key(|r| length(r)) else { return Vec::new() };
    let (start, end) = (run[0].at, run[run.len() - 1].at);

    let shares = shares_of(run, |p| p.io_mb_s);
    let busy: Vec<_> = shares.iter().filter(|(_, share)| *share >= 0.15).take(3).collect();
    let average = run.iter().map(|s| s.disk).sum::<f32>() / run.len() as f32;
    let level = if average >= 98.0 {
        "The disk reached 100% and stayed there".to_string()
    } else {
        format!("The disk was {average:.0}% busy on average")
    };
    let how_busy = if average >= 98.0 { "fully busy" } else { "busy most of the time" };
    let draft = Draft::new(&RULE, "Disk", "Your PC slowed down")
        .note(start, Role::Effect, HISTORY, level)
        .note(end, Role::Context, HISTORY, format!("The disk recovered after {}", gap(end - start)));

    let Some((top, top_share)) = busy.first() else {
        return vec![draft
            .why(format!("The disk was {how_busy}, but no single process accounts for it."))
            .next("If it happens often, check the health of the disk.")
            .finish()];
    };
    let names: Vec<&str> = busy.iter().map(|(name, _)| plain(name)).collect();
    let cause = match names.as_slice() {
        [one] => format!("{one} kept the disk busy"),
        [first, second] => format!("{first} and {second} used the disk at the same time"),
        more => format!("{} used the disk at the same time", more.join(", ")),
    };
    let together: f32 = busy.iter().map(|(_, share)| share).sum();
    let confidence = if together >= 0.7 { Confidence::Likely } else { Confidence::Possible };

    let mut draft = draft.cause(confidence, top, cause);
    for (name, share) in &busy {
        // The first moment it did real work, not merely the first time seen.
        let began = run
            .iter()
            .find(|s| s.processes.iter().any(|p| p.name == *name && p.io_mb_s >= 1.0))
            .map_or(start, |s| s.at);
        let what = format!("{} did {:.0}% of the reading and writing", plain(name), share * 100.0);
        draft = draft.note(began, Role::Cause, HISTORY, what);
    }
    vec![draft
        .why(format!(
            "The disk was {how_busy} for {}. {} did {:.0}% of the work, and everything else had to wait its turn.",
            gap(end - start),
            plain(top),
            top_share * 100.0
        ))
        .next(match names.len() {
            1 => format!("Let {} finish, or schedule it for when you are away.", names[0]),
            _ => "Move one of them to a different time.".to_string(),
        })
        .finish()]
}
