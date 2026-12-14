// ═══════════════════════════════════════════════════════════════════════
//  bazus · engine / rules
//  The register of everything Bazus knows how to recognise.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! One rule, one file. To add one, copy the file closest to your idea, give
//! it the next number, and add a line to each list below. The fault lab will
//! refuse to pass until the new rule also has a fault to prove itself on.

use bazus_model::{Finding, FindingKind};

use crate::Window;

pub(crate) mod shared;

mod app_crash_after_update;
mod app_crash_same_place;
mod app_hang;
mod backup_stopped;
mod battery_worn;
mod blue_screen;
mod damaged_file_system;
mod disk_contention;
mod disk_failing;
mod disk_filling;
mod display_reset;
mod handle_leak;
mod memory_full;
mod memory_leak;
mod names_not_found;
mod processor_hog;
mod running_hot;
mod service_crash_after_change;
mod service_crash_loop;
mod service_wont_start;
mod slow_startup;
mod sudden_restart;
mod task_failing;
mod update_failing;
mod wifi_drops;

pub struct Rule {
    pub number: u8,
    pub id: &'static str,
    /// Rules in one family describe the same trouble at different levels of
    /// understanding. For one subject, only the best of a family is shown.
    pub family: &'static str,
    pub kind: FindingKind,
    pub title: &'static str,
    pub check: fn(&Window) -> Vec<Finding>,
}

/// Within a family, the more specific rule comes first.
pub static RULES: [Rule; 25] = [
    service_crash_after_change::RULE,
    service_crash_loop::RULE,
    app_crash_after_update::RULE,
    app_crash_same_place::RULE,
    app_hang::RULE,
    blue_screen::RULE,
    sudden_restart::RULE,
    display_reset::RULE,
    disk_contention::RULE,
    processor_hog::RULE,
    memory_leak::RULE,
    memory_full::RULE,
    handle_leak::RULE,
    slow_startup::RULE,
    running_hot::RULE,
    disk_filling::RULE,
    disk_failing::RULE,
    damaged_file_system::RULE,
    update_failing::RULE,
    service_wont_start::RULE,
    task_failing::RULE,
    backup_stopped::RULE,
    wifi_drops::RULE,
    names_not_found::RULE,
    battery_worn::RULE,
];

#[cfg(test)]
mod tests {
    use super::RULES;
    use std::collections::HashSet;

    #[test]
    fn rules_are_numbered_in_order_and_named_once() {
        let names: HashSet<_> = RULES.iter().map(|r| r.id).collect();
        assert_eq!(names.len(), RULES.len());
        for (place, rule) in RULES.iter().enumerate() {
            assert_eq!(rule.number as usize, place + 1, "{}", rule.id);
        }
    }
}
