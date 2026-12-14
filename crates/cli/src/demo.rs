// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli / demo
//  The browser demo is not a drawing. It is the real engine, on a story.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{fs, path::Path};

use anyhow::{Context, Result};
use bazus_engine::{
    differences::differences,
    fleet::{compare, Machine},
    investigate,
    watch::Watch,
};
use bazus_lab::Case;
use bazus_model::{ChangeKind, Fact, Finding, Record, DAY};
use bazus_view::{opening_range, snapshot, Request};
use serde_json::json;

const PCS: [&str; 13] = [
    "Reception",
    "Accounts",
    "Dana",
    "Sales 1",
    "Sales 2",
    "Omar",
    "Priya",
    "Workshop",
    "Warehouse",
    "Design",
    "Meeting room",
    "Front desk",
    "Spare laptop",
];

pub fn write(story: &Path, output: &Path) -> Result<()> {
    let case: Case =
        serde_json::from_str(&fs::read_to_string(story)?).context("the demo story is not valid")?;
    let records = case.replay()?;
    let now = records.last().map(Record::at).context("the demo story is empty")?;
    let problems = investigate(&records);
    let (from, to) = opening_range(&problems, now);

    let watches = problems
        .iter()
        .filter(|f| f.rule == "app-crash-after-update")
        .map(|f| {
            let watch =
                Watch { finding: f.id.clone(), headline: f.headline.clone(), since: f.last_at + 1, days: 7 };
            (watch, 2 * DAY)
        })
        .collect();
    let (here, there) = two_pcs();
    let compared = differences(&here, &there, &problems);
    let machines = office(&problems);
    let shown = snapshot(Request { pc: "Reception", now, records: &records, problems, from, to, watches });

    let pcs: Vec<_> = machines
        .iter()
        .map(|m| json!({ "name": m.name, "last_seen": now, "problems": m.findings.len() }))
        .collect();
    let data = json!({ "snapshot": shown, "compared": compared, "office": { "pcs": pcs, "findings": compare(&machines) } });
    fs::write(output, serde_json::to_string(&data)?)?;
    println!("Wrote {}.", output.display());
    Ok(())
}

/// Thirteen PCs. The first four got the new printer driver.
fn office(problems: &[Finding]) -> Vec<Machine> {
    let printing = problems.iter().find(|f| f.subject == "Print Spooler");
    let fact = |kind, subject: &str, value: &str| Fact {
        kind,
        subject: subject.into(),
        value: value.into(),
        hints: vec![],
    };
    PCS.iter()
        .enumerate()
        .map(|(n, name)| Machine {
            name: name.to_string(),
            facts: vec![
                fact(ChangeKind::Driver, "Contoso Laser 400", if n < 4 { "3.3.1" } else { "3.2.0" }),
                fact(ChangeKind::App, "Nightfall Backup", if n % 3 == 0 { "8.2" } else { "8.1" }),
                fact(ChangeKind::WindowsUpdate, "Windows", "26200.7840"),
            ],
            findings: printing.filter(|_| n < 4).cloned().into_iter().collect(),
        })
        .collect()
}

/// Reception, where nothing prints, and the PC next to it, where all is well.
fn two_pcs() -> (Vec<Fact>, Vec<Fact>) {
    use ChangeKind::{App, Driver, Service, Setting, Startup, WindowsUpdate};
    let rows = [
        (Driver, "Contoso Laser 400", Some("3.3.1"), Some("3.2.0")),
        (Driver, "Realtek Audio", Some("6.0.9700"), Some("6.0.9700")),
        (WindowsUpdate, "Windows", Some("26200.7840"), Some("26200.7840")),
        (App, "Ledger", Some("12.0"), Some("11.3")),
        (App, "Nightfall Backup", Some("8.2"), Some("8.1")),
        (App, "Lumen", Some("5.4"), None),
        (App, "Harbor Browser", Some("131"), Some("131")),
        (Startup, "Nightfall Backup", Some("C:\\Program Files\\Nightfall\\nightfall.exe --tray"), None),
        (Service, "Document Scanner Service", None, Some("Enabled, C:\\Scanner\\scansvc.exe")),
        (Setting, "Power plan", Some("Balanced"), Some("High performance")),
        (Setting, "DNS servers", Some("automatic"), Some("automatic")),
    ];
    let side = |pick: fn(Option<&str>, Option<&str>) -> Option<String>| -> Vec<Fact> {
        rows.iter()
            .filter_map(|(kind, subject, here, there)| {
                let value = pick(*here, *there)?;
                Some(Fact { kind: *kind, subject: subject.to_string(), value, hints: vec![] })
            })
            .collect()
    };
    (side(|here, _| here.map(str::to_string)), side(|_, there| there.map(str::to_string)))
}
