// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / weigh
//  How sure are we allowed to be?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! "It broke after the update" is the oldest mistake in troubleshooting.
//! After is not because. So before Bazus says *likely*, the story has to
//! survive five plain questions, and they are all in this one file so that
//! anyone can argue with them.

use bazus_model::Confidence;

#[derive(Debug, Clone, Copy)]
pub struct Weighing {
    /// Do the two names have anything to do with each other?
    pub linked: bool,
    /// Was there a decent stretch before the change with no trouble at all?
    pub clean_before: bool,
    /// How many times has it happened since?
    pub repeats: usize,
    /// How many other changes would explain it just as well?
    pub rivals: usize,
    /// Do we know the change came first, or only that it might have?
    pub timing_known: bool,
}

impl Weighing {
    pub fn confidence(self) -> Confidence {
        // Without a link, timing is all there is, and timing alone never
        // gets past "possible". With several unrelated changes to pick from,
        // picking one would be a coin toss.
        if !self.linked {
            return if self.rivals == 0 && self.repeats >= 2 && self.timing_known {
                Confidence::Possible
            } else {
                Confidence::Unknown
            };
        }
        let solid = self.clean_before && self.repeats >= 2 && self.rivals == 0 && self.timing_known;
        if solid {
            Confidence::Likely
        } else {
            Confidence::Possible
        }
    }

    /// What is missing, so a "possible" can explain why it is not a "likely".
    pub fn doubts(self) -> Option<&'static str> {
        if !self.linked {
            Some("The timing fits, but nothing else connects the two.")
        } else if !self.timing_known {
            Some("Bazus was not running when it changed, so it cannot prove which came first.")
        } else if self.rivals > 0 {
            Some("Something else related changed around the same time.")
        } else if !self.clean_before {
            Some("There is not enough history from before the change to compare with.")
        } else if self.repeats < 2 {
            Some("It has only happened once.")
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOLID: Weighing =
        Weighing { linked: true, clean_before: true, repeats: 4, rivals: 0, timing_known: true };

    #[test]
    fn a_complete_story_is_likely() {
        assert_eq!(SOLID.confidence(), Confidence::Likely);
        assert_eq!(SOLID.doubts(), None);
    }

    #[test]
    fn any_single_gap_costs_the_word_likely() {
        let gaps = [
            Weighing { linked: false, ..SOLID },
            Weighing { clean_before: false, ..SOLID },
            Weighing { repeats: 1, ..SOLID },
            Weighing { rivals: 1, ..SOLID },
            Weighing { timing_known: false, ..SOLID },
        ];
        for gap in gaps {
            assert!(gap.confidence() < Confidence::Likely, "{gap:?}");
            assert!(gap.doubts().is_some(), "{gap:?} must explain itself");
        }
    }

    #[test]
    fn coincidence_among_several_changes_blames_nobody() {
        let crowd = Weighing { linked: false, rivals: 2, ..SOLID };
        assert_eq!(crowd.confidence(), Confidence::Unknown);
    }
}
