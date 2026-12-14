// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli / doctor
//  Before asking why Bazus missed something: could it see it at all?
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::io::{IsTerminal, Write};

use anyhow::{bail, Result};
use bazus_model::{gap, MINUTE, SECOND};
use bazus_recorder::{check_this_pc, now, Check, Status};
use bazus_store::{Home, Store};

pub fn run() -> Result<()> {
    println!("Bazus {} is looking at this PC. This takes a few seconds.\n", env!("CARGO_PKG_VERSION"));
    let mut checks = history();
    checks.extend(check_this_pc());

    let colour = std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none();
    let widest = checks.iter().map(|c| c.name.chars().count()).max().unwrap_or(0);
    let mut out = std::io::stdout().lock();
    for check in &checks {
        let (word, paint) = match check.status {
            Status::Works => ("works ", "32"),
            Status::Note => ("note  ", "33"),
            Status::Broken => ("BROKEN", "31"),
        };
        let word = if colour { format!("\x1b[{paint}m{word}\x1b[0m") } else { word.to_string() };
        let _ = writeln!(out, "  {word}  {:widest$}  {}", check.name, check.detail);
    }
    let broken = checks.iter().filter(|c| c.status == Status::Broken).count();
    let _ = writeln!(out);
    if broken > 0 {
        bail!(
            "{broken} of {} checks failed. Bazus will miss things on this PC. \
             Please paste all of the above into a bug report.",
            checks.len()
        );
    }
    let _ = writeln!(out, "Everything Bazus needs works on this PC.");
    Ok(())
}

/// The part that is not about Windows: Bazus's own folder and its recording.
fn history() -> Vec<Check> {
    let line = |name: &str, status, detail: String| Check { name: name.into(), status, detail };
    let home = match Home::find() {
        Ok(home) => home,
        Err(error) => return vec![line("Data folder", Status::Broken, format!("{error}"))],
    };
    let database = home.database();
    let mut checks = vec![line(
        "Data folder",
        Status::Works,
        database.parent().unwrap_or(&database).display().to_string(),
    )];

    // Taking the lock for a moment is the only reliable way to ask whether
    // somebody else holds it. It is let go at once.
    checks.push(match home.claim() {
        Ok(None) => line("Recording", Status::Works, "Bazus is recording right now".into()),
        Ok(Some(_)) => line(
            "Recording",
            Status::Note,
            "nothing is recording. Open the Bazus app, or run: bazus record".into(),
        ),
        Err(error) => line("Recording", Status::Broken, format!("{error}")),
    });

    let span = if database.exists() {
        Store::open_to_read(&database).and_then(|store| store.span())
    } else {
        Ok(None)
    };
    checks.push(match span {
        Ok(Some((oldest, newest))) => line(
            "History",
            if now() - newest < 10 * MINUTE { Status::Works } else { Status::Note },
            format!(
                "{} of history, newest record {} ago",
                gap(now() - oldest),
                gap((now() - newest).max(SECOND))
            ),
        ),
        Ok(None) => line("History", Status::Note, "nothing has been recorded yet".into()),
        Err(error) => line("History", Status::Broken, format!("{error:#}")),
    });
    if home.office().exists() {
        checks.push(line("Office", Status::Works, "this PC reports to an office".into()));
    }
    checks
}
