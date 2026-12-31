// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli
//  One stray thing. Everything breaks. Find it, from a terminal.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

mod demo;
mod doctor;
mod lab;
mod office;
mod say;

use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

use anyhow::{bail, Context, Result};
use bazus_casefile::{share_facts, Contents, Secrets};
use bazus_engine::{differences::differences, dismiss::without_dismissed, investigate};
use bazus_model::{Moment, Record, DAY};
use bazus_office::{send_reports, Join};
use bazus_recorder::{now, record_this_pc};
use bazus_store::{Home, Store};
use clap::{Parser, Subcommand};

/// Finds what slowed, crashed or broke your PC, and shows the proof.
#[derive(Parser)]
#[command(version, author = "Rayyan")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Record this PC until you press Ctrl+C
    Record,
    /// Show what went wrong lately, and why
    Problems {
        /// How many days to look back
        #[arg(long, default_value_t = 14, value_parser = clap::value_parser!(u16).range(1..=90))]
        days: u16,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Pack or open a case file
    #[command(subcommand)]
    Case(CaseCommand),
    /// Show how this PC differs from the one a case file came from
    Compare { file: PathBuf },
    /// Measure how good Bazus is
    #[command(subcommand)]
    Lab(lab::LabCommand),
    /// Run a server for a small office
    #[command(subcommand)]
    Office(office::OfficeCommand),
    /// Connect this PC to an office, using a file from `bazus office add-pc`
    Join { file: PathBuf },
    /// Disconnect this PC from its office
    Leave,
    /// Check what Bazus can see on this PC. Paste the result into bug reports
    Doctor,
    /// Write the data behind the browser demo
    #[command(hide = true)]
    Demo { story: PathBuf, output: PathBuf },
}

#[derive(Subcommand)]
enum CaseCommand {
    /// Save the last days to a file that can be sent to somebody
    Save {
        file: PathBuf,
        #[arg(long, default_value_t = 14, value_parser = clap::value_parser!(u16).range(1..=14))]
        days: u16,
        /// What went wrong, in your own words
        #[arg(long, default_value = "")]
        note: String,
    },
    /// Show what Bazus makes of somebody's case
    Open { file: PathBuf },
}

fn main() {
    if let Err(error) = run(Cli::parse().command) {
        eprintln!("bazus: {error:#}");
        std::process::exit(1);
    }
}

fn run(command: Command) -> Result<()> {
    match command {
        Command::Record => record(),
        Command::Problems { days, json } => {
            let store = open()?;
            let findings = without_dismissed(investigate(&recent(days)?), &store.dismissed()?);
            if json {
                println!("{}", serde_json::to_string_pretty(&findings)?);
            } else {
                say::findings(&findings);
            }
            Ok(())
        }
        Command::Case(CaseCommand::Save { file, days, note }) => {
            let records = recent(days)?;
            let manifest = {
                let facts = open()?.facts()?;
                let contents = Contents { records: &records, facts: &facts, note: &note, now: now() };
                bazus_casefile::write(&file, &contents, &Secrets::of_this_pc())?
            };
            println!("Saved {} records to {}.", manifest.records, file.display());
            println!("Names, addresses and networks were replaced. Apps can write anything in a log,");
            println!("so only send this to somebody you would let look at your screen.");
            Ok(())
        }
        Command::Case(CaseCommand::Open { file }) => {
            let case = bazus_casefile::read(&file)?;
            println!("Made by {} on {}.", case.manifest.made_by, say::time(case.manifest.made_at));
            if !case.manifest.note.is_empty() {
                println!("\"{}\"", say::safe(&case.manifest.note));
            }
            println!();
            say::findings(&investigate(&case.records));
            Ok(())
        }
        Command::Compare { file } => {
            let other = bazus_casefile::read(&file)?;
            let mine = share_facts(&open()?.facts()?, &Secrets::of_this_pc());
            say::differences(&differences(&mine, &other.facts, &investigate(&recent(14)?)));
            Ok(())
        }
        Command::Lab(command) => lab::run(command),
        Command::Office(command) => office::run(command),
        Command::Join { file } => {
            let join = Join::read(&file)?;
            let home = Home::find()?;
            bazus_office::report_once(&join, &Store::open(&home.database())?)?;
            // Stored only after it worked, so a typo cannot break a good setup.
            std::fs::write(home.office(), serde_json::to_string_pretty(&join)?)?;
            println!("Connected to {}. Restart Bazus to begin reporting.", join.server);
            println!("The file {} contains a secret. Delete it now.", file.display());
            Ok(())
        }
        Command::Leave => {
            let file = Home::find()?.office();
            if !file.exists() {
                bail!("This PC is not connected to an office.");
            }
            std::fs::remove_file(file)?;
            println!("Disconnected. Restart Bazus to stop reporting.");
            Ok(())
        }
        Command::Doctor => doctor::run(),
        Command::Demo { story, output } => demo::write(&story, &output),
    }
}

fn open() -> Result<Store> {
    let database = Home::find()?.database();
    if !database.exists() {
        bail!("Nothing has been recorded yet. Start the Bazus app, or run: bazus record");
    }
    Ok(Store::open_to_read(&database)?)
}

fn recent(days: u16) -> Result<Vec<Record>> {
    Ok(open()?.records(now() - Moment::from(days) * DAY, now())?)
}

fn record() -> Result<()> {
    let home = Home::find()?;
    let Some(_claim) = home.claim()? else { bail!("Bazus is already recording this PC.") };
    let stop = Arc::new(AtomicBool::new(false));
    let signal = stop.clone();
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed)).context("cannot listen for Ctrl+C")?;

    let office = home.office();
    let reporter = office.exists().then(|| -> Result<_> {
        let (join, store, stop) =
            (Join::read(&office)?, Store::open_to_read(&home.database())?, stop.clone());
        Ok(std::thread::spawn(move || send_reports(&join, &store, &stop)))
    });
    let store = Store::open(&home.database())?;
    println!("Recording to {}. Press Ctrl+C to stop.", home.database().display());
    let result = record_this_pc(store, &stop);
    stop.store(true, Ordering::Relaxed);
    match reporter {
        Some(Ok(thread)) => drop(thread.join()),
        Some(Err(error)) => eprintln!("bazus: cannot report to the office: {error:#}"),
        None => {}
    }
    result
}
