// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules / 05 app-hang
//  Not a crash. The app simply stopped answering.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use bazus_model::{Confidence, Finding, FindingKind, Role};

use super::shared::{plain, pressure_at, HISTORY};
use super::Rule;
use crate::{draft::Draft, Window};

pub const RULE: Rule = Rule {
    number: 5,
    id: "app-hang",
    family: "app-hang",
    kind: FindingKind::Problem,
    title: "An app keeps freezing",
    check,
};

fn check(window: &Window) -> Vec<Finding> {
    let mut found = Vec::new();
    for (file, hangs) in window.events_by_subject("Application Hang", &[1002]) {
        if hangs.len() < 2 {
            continue;
        }
        let app = plain(&file);
        let draft = Draft::new(&RULE, &file, format!("{app} keeps freezing"))
            .effects(&hangs, |_, _| format!("{app} stopped responding"));

        // An app waiting for a saturated disk looks frozen. Check what the
        // rest of the PC was doing before accusing the app itself.
        let starved = hangs.iter().filter(|h| pressure_at(window, h.at, |s| s.disk) >= 90.0).count();
        let squeezed = hangs.iter().filter(|h| pressure_at(window, h.at, |s| s.memory) >= 93.0).count();
        found.push(if starved == hangs.len() {
            draft
                .cause(Confidence::Likely, "Disk", format!("{app} was waiting for a disk that was fully busy"))
                .note(hangs[0].at, Role::Cause, HISTORY, "The disk was over 90% busy when it froze")
                .why(format!("The disk was saturated every time {app} froze, so the freeze is a symptom."))
                .next("Look at what else was using the disk at the time.")
                .finish()
        } else if squeezed == hangs.len() {
            draft
                .cause(Confidence::Likely, "Memory", format!("{app} froze because the PC had run out of memory"))
                .note(hangs[0].at, Role::Cause, HISTORY, "Over 93% of memory was in use when it froze")
                .why(format!("Memory was nearly full every time {app} froze, so the freeze is a symptom."))
                .next("Close what you are not using, starting with the biggest user of memory.")
                .finish()
        } else {
            draft
                .why("The rest of the PC was not under pressure when it froze, so the reason is inside the app.")
                .next(format!("Update {app}. If it continues, try it without add-ins."))
                .finish()
        });
    }
    found
}
