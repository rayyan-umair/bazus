// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / doctor
//  Asks every sense once, and says plainly which ones work on this PC.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Each Windows PC is set up a little differently: a log switched off here,
//! disk counters missing there. When Bazus misses something, the first
//! question is always "could it see it at all?". This answers that, in a form
//! a person can paste into a bug report.

use std::{thread::sleep, time::Duration};

use bazus_model::{gap, ReadingKind, MINUTE};

use super::{counters::Counters, event_log, facts, health, processes::Processes};
use crate::{now, Check, Status};

pub fn check() -> Vec<Check> {
    let mut checks = vec![load(), processes()];
    checks.extend(logs());
    checks.extend([changes(), install_days(), free_space(), drive_health(), own_cost()]);
    checks
}

fn line(name: impl Into<String>, status: Status, detail: impl Into<String>) -> Check {
    Check { name: name.into(), status, detail: detail.into() }
}

fn load() -> Check {
    let reading = Counters::open().and_then(|mut counters| {
        // Processor use is a difference between two moments.
        sleep(Duration::from_secs(1));
        counters.read().map(|load| (load, counters.sees_the_disk()))
    });
    match reading {
        Ok((load, true)) => line(
            "Performance",
            Status::Works,
            format!("processor {:.0}%, memory {:.0}%, disk {:.0}%", load.cpu, load.memory, load.disk),
        ),
        Ok((load, false)) => line(
            "Performance",
            Status::Broken,
            format!(
                "processor {:.0}% and memory {:.0}% work, but the disk counter is switched off. \
                 Run \"lodctr /r\" as administrator to switch it back on",
                load.cpu, load.memory
            ),
        ),
        Err(error) => line("Performance", Status::Broken, format!("{error:#}")),
    }
}

fn processes() -> Check {
    match Processes::default().read() {
        Ok(list) if !list.is_empty() => {
            line("Processes", Status::Works, format!("{} apps and services running", list.len()))
        }
        Ok(_) => line("Processes", Status::Broken, "the list of processes came back empty"),
        Err(error) => line("Processes", Status::Broken, format!("{error:#}")),
    }
}

fn logs() -> Vec<Check> {
    let at = now();
    event_log::check()
        .into_iter()
        .map(|(channel, newest)| {
            // "Microsoft-Windows-TaskScheduler/Operational" says "TaskScheduler".
            let short = channel.trim_start_matches("Microsoft-Windows-").trim_end_matches("/Operational");
            let name = format!("Log: {short}");
            // The big two must work. The others are extras that some PCs lack.
            let needed = matches!(channel, "System" | "Application");
            match newest {
                Ok(Some(Some(when))) => {
                    line(name, Status::Works, format!("newest entry {} ago", gap((at - when).max(MINUTE))))
                }
                Ok(Some(None)) if needed => line(name, Status::Broken, "it opens, but it is empty"),
                Ok(Some(None)) => line(name, Status::Note, "empty. Windows ships some logs switched off"),
                Ok(None) if needed => line(name, Status::Broken, "this PC does not have it"),
                Ok(None) => line(name, Status::Note, "this PC does not have it, which is fine"),
                Err(error) => {
                    line(name, if needed { Status::Broken } else { Status::Note }, format!("{error:#}"))
                }
            }
        })
        .collect()
}

fn changes() -> Check {
    let all = facts::collect();
    let count = |kind| all.iter().filter(|f| f.kind == kind).count();
    use bazus_model::ChangeKind::*;
    let (apps, drivers, services) = (count(App), count(Driver), count(Service));
    let detail = format!("{apps} apps, {drivers} drivers, {services} services, {} settings", count(Setting));
    if apps == 0 || services == 0 {
        line("Installed things", Status::Broken, detail + ". Something is missing from that list")
    } else {
        line("Installed things", Status::Works, detail)
    }
}

fn install_days() -> Check {
    let days = facts::install_days();
    let week = crate::notice::remembered(&facts::collect(), &days, now()).len();
    line(
        "Install dates",
        if days.is_empty() { Status::Note } else { Status::Works },
        format!("{} apps have one, {week} of them from the past week", days.len()),
    )
}

fn free_space() -> Check {
    let drives = health::free_space(now());
    if drives.is_empty() {
        return line("Free space", Status::Broken, "no drive could be measured");
    }
    let list: Vec<String> = drives.iter().map(|r| format!("{} {:.0}% free", r.subject, r.value)).collect();
    line("Free space", Status::Works, list.join(", "))
}

fn drive_health() -> Check {
    match health::drives_and_battery(now()) {
        Ok(readings) => {
            let drives = readings.iter().filter(|r| r.kind == ReadingKind::DiskHealth).count();
            let battery = readings.iter().any(|r| r.kind == ReadingKind::BatteryHealth);
            let detail = format!(
                "{drives} drives report their health{}",
                if battery { ", and so does the battery" } else { ". No battery, or it says nothing" }
            );
            line("Drive health", if drives > 0 { Status::Works } else { Status::Note }, detail)
        }
        Err(error) => line(
            "Drive health",
            Status::Broken,
            format!("Windows PowerShell gave no usable answer about the drives ({error:#})"),
        ),
    }
}

fn own_cost() -> Check {
    match super::counters::own_cost() {
        Some(cost) => line("Own cost", Status::Works, format!("this check uses {:.0} MB", cost.memory_mb)),
        None => line("Own cost", Status::Broken, "Bazus cannot measure itself"),
    }
}
