// ═══════════════════════════════════════════════════════════════════════
//  bazus · lab
//  Trust is not a feature you can add. It has to be measured.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The lab holds two kinds of story:
//!
//! * **faults**, where something really is wrong and the cause is known, and
//! * **decoys**, which look suspicious but have an innocent explanation.
//!
//! Finding the right cause in a fault earns a point. Blaming somebody in a
//! decoy is worse than missing a fault, because it sends a person off to fix
//! a thing that was never broken.

mod judge;
mod story;

use std::{fs, path::Path};

use anyhow::{Context, Result};

pub use judge::{expected_here, judge, Mark, Score};
pub use story::{Case, Expected, Method};

/// Reads every `fault.json` below a folder, in order.
pub fn load(folder: &Path) -> Result<Vec<Case>> {
    let mut cases = Vec::new();
    for entry in fs::read_dir(folder).with_context(|| format!("cannot open {}", folder.display()))? {
        let file = entry?.path().join("fault.json");
        if file.is_file() {
            let text = fs::read_to_string(&file)?;
            let case: Case =
                serde_json::from_str(&text).with_context(|| format!("{} is not valid", file.display()))?;
            cases.push(case);
        }
    }
    cases.sort_by_key(|c| c.number);
    Ok(cases)
}
