// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli / lab
//  Keeping score in public.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use bazus_engine::investigate;
use bazus_lab::{expected_here, judge, load, Case, Mark, Method, Score};
use bazus_model::HOUR;
use clap::Subcommand;

#[derive(Subcommand)]
pub enum LabCommand {
    /// Replay every fault and decoy, and print the score
    Score {
        #[arg(long, default_value = "lab")]
        folder: PathBuf,
        /// Write the result as a Markdown table
        #[arg(long)]
        write: Option<PathBuf>,
    },
    /// Judge what was recorded on this PC after running a fault script
    Check {
        fault: u8,
        #[arg(long, default_value = "lab/faults")]
        faults: PathBuf,
        /// How many hours ago the script was started, at most
        #[arg(long, default_value_t = 3)]
        hours: u32,
    },
}

pub fn run(command: LabCommand) -> Result<()> {
    match command {
        LabCommand::Score { folder, write } => score(&folder, write.as_deref()),
        LabCommand::Check { fault, faults, hours } => check(fault, &faults, hours),
    }
}

fn mark_all(cases: &[Case]) -> Result<Vec<Mark>> {
    cases.iter().map(|c| Ok(judge(c.expect.as_ref(), &investigate(&c.replay()?)))).collect()
}

fn score(folder: &Path, output: Option<&Path>) -> Result<()> {
    let (faults, decoys) = (load(&folder.join("faults"))?, load(&folder.join("decoys"))?);
    let (fault_marks, decoy_marks) = (mark_all(&faults)?, mark_all(&decoys)?);
    let (found, avoided) = (Score::of(&fault_marks), Score::of(&decoy_marks));

    let mut text = String::from(
        "# Replay results\n\n\
         Written by `bazus lab score`. Do not edit by hand.\n\n\
         These are replays: short stories, written together with the rules, that play back what a PC\n\
         would have recorded. They show that the engine reasons as intended and keeps doing so after\n\
         every change. They do not show how often Bazus is right on real PCs. For that, run the\n\
         scripts on a test machine and fill in `live-results.md`.\n\n",
    );
    text += "| | Right | False blame |\n| --- | --- | --- |\n";
    text += &format!("| Faults | {} of {} | {} |\n", found.right, found.total, found.false_blame);
    text += &format!("| Decoys | {} of {} | {} |\n\n", avoided.right, avoided.total, avoided.false_blame);
    for (title, cases, marks) in [("Faults", &faults, &fault_marks), ("Decoys", &decoys, &decoy_marks)] {
        text += &format!(
            "## {title}\n\n| | What happens | Can be caused for real | Result |\n| --- | --- | --- | --- |\n"
        );
        for (case, mark) in cases.iter().zip(marks) {
            let method = match case.method {
                Method::Induced => "yes",
                Method::Injected => "log entries only",
                Method::Replay => "no",
            };
            text += &format!("| {:02} | {} | {method} | {} |\n", case.number, case.title, mark.word());
        }
        text += "\n";
    }
    match output {
        Some(path) => std::fs::write(path, text.trim_end().to_string() + "\n")?,
        None => println!("{text}"),
    }
    println!("{} of {} faults, {} of {} decoys.", found.right, found.total, avoided.right, avoided.total);
    if found.right < found.total || avoided.right < avoided.total {
        bail!("the score is not perfect");
    }
    Ok(())
}

fn check(number: u8, faults: &Path, hours: u32) -> Result<()> {
    let faults = load(faults)?;
    let fault =
        faults.iter().find(|f| f.number == number).with_context(|| format!("there is no fault {number}"))?;
    let expected =
        fault.live.as_ref().with_context(|| format!("fault {number} cannot be caused for real"))?;

    let started = bazus_recorder::now() - i64::from(hours) * HOUR;
    let records = super::recent(14)?;
    let history_from = records.first().map_or(started, |r| r.at());
    let findings = investigate(&records);
    // The test machine has a life of its own. Only judge what happened since
    // the script was started, or yesterday's test would spoil today's.
    let fresh: Vec<_> = findings.into_iter().filter(|f| f.last_at >= started).collect();
    let here = expected_here(expected, &fresh, history_from);
    let mark = judge(Some(&here), &fresh);
    println!("Fault {number:02}, {}: {}", fault.title, mark.word());
    if mark != Mark::Right {
        println!("{mark:?}\n\nWhat Bazus said:\n");
        super::say::findings(&fresh);
    } else if here.confidence != expected.confidence {
        println!("Bazus had less than a day of history here, so \"possible\" is the right answer.");
    }
    Ok(())
}
