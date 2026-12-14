// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 18 damaged-file-system
//  The filing cabinet itself is damaged, not just a file in it.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{gap, Confidence, Finding, FindingKind, Level, Role, DAY};

use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 18,
    id: "damaged-file-system",
    family: "file-system",
    kind: FindingKind::Problem,
    title: "Windows found damage on a drive",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let damage = window.events_of("Ntfs", &[55, 98]);
    // 98 is written for healthy drives too, at information level.
    let damage: Vec<_> = damage.into_iter().filter(|e| e.level <= Level::Error).collect();
    let Some(first) = damage.first() else { return Vec::new() };
    let drive = damage.iter().find_map(|e| e.subject()).unwrap_or("a drive").to_string();

    let sudden = window
        .events_of("Kernel-Power", &[41])
        .into_iter()
        .rfind(|e| e.at <= first.at && first.at - e.at < DAY);
    let draft = Draft::new(&RULE, &drive, format!("Windows found damage on {drive}"))
        .effects(&damage, |_, _| "Windows found damage in the file system".into());
    let repair =
        format!("Back up first. Then open a terminal as administrator and run: chkdsk {drive} /scan");
    vec![match sudden {
        Some(restart) => draft
            .cause(Confidence::Possible, "Sudden restart", "The PC went off without shutting down shortly before")
            .note(restart.at, Role::Cause, "Kernel-Power 41", "Windows started without a clean shutdown")
            .why(format!(
                "The damage was found {} after a sudden restart. Losing power while writing is a common way to get it.",
                gap(first.at - restart.at)
            ))
            .next(repair)
            .finish(),
        None => draft
            .why("There was no sudden restart beforehand, so a failing drive is worth ruling out.")
            .next(repair)
            .finish(),
    }]
}
