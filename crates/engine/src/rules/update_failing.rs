// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 19 update-failing
//  The same update, the same error, every night.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, ReadingKind, Role};

use super::shared::times_word;
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 19,
    id: "update-failing",
    family: "updates",
    kind: FindingKind::Problem,
    title: "A Windows update keeps failing",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (update, failures) in window.events_by_subject("WindowsUpdateClient", &[20]) {
        let solved = window
            .events_of("WindowsUpdateClient", &[19])
            .iter()
            .any(|e| e.subject() == Some(update.as_str()) && e.at > failures[failures.len() - 1].at);
        if failures.len() < 2 || solved {
            continue;
        }
        let code = failures.iter().find_map(|e| e.field(&["errorCode", "0"])).unwrap_or("not given");
        let lowest = window
            .readings_of(ReadingKind::DiskFree)
            .get("C:")
            .and_then(|r| r.iter().min_by(|a, b| a.value.total_cmp(&b.value)).copied());
        let draft = Draft::new(&RULE, &update, "A Windows update keeps failing")
            .effects(&failures, |_, _| format!("{update} failed with code {code}"));

        // 0x80070070 is Windows' own way of saying "disk full".
        let full = code.eq_ignore_ascii_case("0x80070070");
        found.push(match lowest {
            Some(space) if full || space.value < 4.0 => draft
                .cause(
                    if full { Confidence::Likely } else { Confidence::Possible },
                    "Disk space",
                    "There is not enough free space to install it",
                )
                .note(
                    space.at,
                    Role::Cause,
                    "Performance history",
                    format!("{:.0}% of C: was free", space.value),
                )
                .why("Updates need room to unpack before they install.")
                .next("Free up space on C:, then try the update again.")
                .finish(),
            _ => draft
                .why(format!(
                    "It failed {} with code {code}. That code alone does not name a cause.",
                    times_word(failures.len())
                ))
                .next(format!(
                    "Run the Windows Update troubleshooter. If that fails, search for code {code}."
                ))
                .finish(),
        });
    }
    found
}
