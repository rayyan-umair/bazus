// ═══════════════════════════════════════════════════════════════════════
//  bazus · view / processes
//  Two hundred processes become thirty rows a person can read.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::collections::{BTreeMap, HashMap};

use bazus_engine::plain;
use bazus_model::{Finding, ProcessLoad};
use serde::{Deserialize, Serialize};

use crate::phrasebook;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessLine {
    /// What people call it. `name` is what the file is called.
    pub title: String,
    pub name: String,
    /// What it is for, when Bazus knows.
    pub what: Option<String>,
    /// A browser is one app and thirty processes. They are added up.
    pub pids: Vec<u32>,
    pub cpu: f32,
    pub memory_mb: f32,
    pub io_mb_s: f32,
    pub handles: u32,
    /// Who started it, oldest ancestor first. Incomplete when an ancestor
    /// has already closed, which is common and harmless.
    pub started_by: Vec<String>,
    /// The headline of a finding that blames this process.
    pub worth_a_look: Option<String>,
    pub can_end: bool,
}

pub fn process_lines(loads: &[ProcessLoad], problems: &[Finding]) -> Vec<ProcessLine> {
    let by_pid: HashMap<u32, &ProcessLoad> = loads.iter().map(|p| (p.pid, p)).collect();
    let mut groups: BTreeMap<String, Vec<&ProcessLoad>> = BTreeMap::new();
    for load in loads {
        groups.entry(load.name.to_lowercase()).or_default().push(load);
    }
    let mut lines: Vec<ProcessLine> = groups
        .into_values()
        .map(|group| {
            let total = |of: fn(&ProcessLoad) -> f32| group.iter().map(|p| of(p)).sum::<f32>();
            // The one whose parent is not part of the group started the rest.
            let eldest =
                group.iter().find(|p| !group.iter().any(|other| other.pid == p.parent)).unwrap_or(&group[0]);
            let name = eldest.name.clone();
            let blamed =
                problems.iter().find(|f| f.culprit.as_ref().is_some_and(|c| c.eq_ignore_ascii_case(&name)));
            ProcessLine {
                title: plain(&name).to_string(),
                what: phrasebook::process(&name).map(str::to_string),
                pids: group.iter().map(|p| p.pid).collect(),
                cpu: total(|p| p.cpu),
                memory_mb: total(|p| p.memory_mb),
                io_mb_s: total(|p| p.io_mb_s),
                handles: group.iter().map(|p| p.handles).sum(),
                started_by: ancestors(eldest, &by_pid),
                worth_a_look: blamed.map(|f| f.headline.clone()),
                can_end: !phrasebook::is_essential(&name),
                name,
            }
        })
        .collect();
    lines.sort_by(|a, b| b.memory_mb.total_cmp(&a.memory_mb));
    lines
}

fn ancestors(process: &ProcessLoad, by_pid: &HashMap<u32, &ProcessLoad>) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut seen = vec![process.pid];
    let mut parent = process.parent;
    // A PID can be reused, so a chain can loop back on itself.
    while let Some(next) = by_pid.get(&parent).filter(|p| !seen.contains(&p.pid)) {
        seen.push(next.pid);
        chain.push(plain(&next.name).to_string());
        parent = next.parent;
    }
    chain.reverse();
    chain
}

#[cfg(test)]
mod tests {
    use super::*;

    fn load(pid: u32, parent: u32, name: &str) -> ProcessLoad {
        ProcessLoad {
            pid,
            parent,
            name: name.into(),
            cpu: 1.0,
            memory_mb: 100.0,
            committed_mb: 0.0,
            io_mb_s: 0.0,
            handles: 10,
        }
    }

    #[test]
    fn a_browser_is_one_row() {
        let loads = [
            load(1, 0, "explorer.exe"),
            load(2, 1, "msedge.exe"),
            load(3, 2, "msedge.exe"),
            load(4, 2, "msedge.exe"),
        ];
        let lines = process_lines(&loads, &[]);
        let edge = lines.iter().find(|l| l.name == "msedge.exe").unwrap();
        assert_eq!((edge.pids.len(), edge.memory_mb, edge.cpu), (3, 300.0, 3.0));
        assert_eq!(edge.started_by, ["Windows Explorer"]);
    }

    #[test]
    fn a_loop_in_the_family_tree_ends() {
        let loads = [load(1, 2, "a.exe"), load(2, 1, "b.exe")];
        assert_eq!(process_lines(&loads, &[]).len(), 2);
    }

    #[test]
    fn windows_cannot_be_ended() {
        let lines =
            process_lines(&[load(4, 0, "System"), load(8, 4, "csrss.exe"), load(9, 4, "ledger.exe")], &[]);
        let endable: Vec<_> = lines.iter().filter(|l| l.can_end).map(|l| l.name.as_str()).collect();
        assert_eq!(endable, ["ledger.exe"]);
    }
}
