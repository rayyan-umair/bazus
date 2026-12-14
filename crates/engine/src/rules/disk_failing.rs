// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 17 disk-failing
//  The one warning nobody should scroll past.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, ReadingKind, Role};

use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 17,
    id: "disk-failing",
    family: "disk-health",
    kind: FindingKind::Warning,
    title: "A drive may be failing",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    // 7 bad block, 51 error during paging, 52 the drive predicts its own
    // failure, 153 an operation had to be retried.
    let errors = window.events_of("disk", &[7, 51, 52, 153]);
    let predicted = errors.iter().any(|e| e.code == 52);
    let bad_blocks = errors.iter().filter(|e| e.code == 7).count();
    let reported = window
        .readings_of(ReadingKind::DiskHealth)
        .into_iter()
        .filter_map(|(disk, readings)| readings.last().map(|r| (disk, r.at, r.value)))
        .find(|(_, _, health)| *health >= 1.0);

    if !predicted && reported.is_none() && bad_blocks < 2 && errors.len() < 10 {
        return Vec::new();
    }
    let sure = predicted || reported.is_some() || bad_blocks >= 2;
    let mut draft = Draft::new(&RULE, "Disk health", "A drive may be failing").effects(&errors, |_, e| {
        match e.code {
            7 => "The drive has a bad block",
            52 => "The drive predicts its own failure",
            51 => "An error happened while using the drive",
            _ => "The drive had to try again",
        }
        .into()
    });
    if let Some((disk, at, _)) = reported {
        draft =
            draft.note(at, Role::Cause, "Drive self-check", format!("{disk} reports that it is not healthy"));
    }
    let confidence = if sure { Confidence::Likely } else { Confidence::Possible };
    vec![draft
        .cause(confidence, reported.map_or("Drive", |r| r.0), "The drive itself is reporting errors")
        .why(if sure {
            "These reports come from the drive, not from an app. They rarely go away by themselves."
        } else {
            "The drive often needs a second try. A loose or damaged cable can cause that too."
        })
        .next("Back up what matters today. Then check the cable, and plan to replace the drive.")
        .finish()]
}
