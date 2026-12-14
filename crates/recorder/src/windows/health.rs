// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / health
//  The slow numbers: free space, drive health, battery wear.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{os::windows::process::CommandExt, path::PathBuf, process::Command};

use anyhow::{ensure, Context, Result};
use bazus_model::{Moment, Reading, ReadingKind};
use serde::Deserialize;
use windows_sys::Win32::{
    Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives},
    System::{Threading::CREATE_NO_WINDOW, WindowsProgramming::DRIVE_FIXED},
};

use super::wide;

pub fn free_space(at: Moment) -> Vec<Reading> {
    // SAFETY: takes nothing and returns one bit per drive letter.
    let letters = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|n| letters & (1 << n) != 0)
        .filter_map(|n| {
            let drive = format!("{}:", (b'A' + n) as char);
            let root = wide(&format!("{drive}\\"));
            let (mut free, mut total) = (0u64, 0u64);
            // SAFETY: `root` is zero-terminated. The numbers are written to
            // variables that live here, and null skips the one not needed.
            let known = unsafe {
                GetDriveTypeW(root.as_ptr()) == DRIVE_FIXED
                    && GetDiskFreeSpaceExW(root.as_ptr(), std::ptr::null_mut(), &mut total, &mut free) != 0
            };
            (known && total > 0).then(|| Reading {
                at,
                kind: ReadingKind::DiskFree,
                subject: drive,
                value: 100.0 * free as f64 / total as f64,
            })
        })
        .collect()
}

/// The one place that starts another program.
///
/// These two facts need either a driver-level request or this. Twice a day, a
/// second of PowerShell is the lesser evil. The command is fixed text, and
/// nothing from the PC is ever inserted into it.
const QUESTION: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
$disks = @(Get-PhysicalDisk | ForEach-Object { @{ name = "$($_.FriendlyName)".Trim(); health = [int]$_.HealthStatus } })
$new = @(Get-CimInstance -Namespace root/wmi -ClassName BatteryStaticData)[0].DesignedCapacity
$now = @(Get-CimInstance -Namespace root/wmi -ClassName BatteryFullChargedCapacity)[0].FullChargedCapacity
@{ disks = $disks; battery_new = [long]$new; battery_now = [long]$now } | ConvertTo-Json -Depth 3 -Compress
"#;

#[derive(Deserialize)]
struct Answer {
    #[serde(default)]
    disks: Vec<Disk>,
    #[serde(default)]
    battery_new: i64,
    #[serde(default)]
    battery_now: i64,
}

#[derive(Deserialize)]
struct Disk {
    name: String,
    health: i32,
}

pub fn drives_and_battery(at: Moment) -> Result<Vec<Reading>> {
    // The full path, so that a file called powershell.exe in some other
    // folder is never started by accident.
    let root = std::env::var_os("SystemRoot").context("Windows does not say where it is")?;
    let shell = PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let output = Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", QUESTION])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    ensure!(output.status.success(), "PowerShell did not answer");
    Ok(readings(serde_json::from_slice(&output.stdout)?, at))
}

fn readings(answer: Answer, at: Moment) -> Vec<Reading> {
    let mut found: Vec<Reading> = answer
        .disks
        .into_iter()
        // 5 means "unknown", which many USB drives say. Not a diagnosis.
        .filter(|d| (0..=2).contains(&d.health) && !d.name.is_empty())
        .map(|d| Reading { at, kind: ReadingKind::DiskHealth, subject: d.name, value: f64::from(d.health) })
        .collect();
    if answer.battery_new > 0 && answer.battery_now > 0 {
        found.push(Reading {
            at,
            kind: ReadingKind::BatteryHealth,
            subject: "Battery".into(),
            value: 100.0 * answer.battery_now as f64 / answer.battery_new as f64,
        });
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_laptop_with_an_unknown_usb_drive() {
        let json = r#"{"disks":[{"name":"SSD 870","health":1},{"name":"Stick","health":5}],"battery_new":50000,"battery_now":26000}"#;
        let found = readings(serde_json::from_str(json).unwrap(), 7);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].subject.as_str(), found[0].value), ("SSD 870", 1.0));
        assert_eq!(found[1].value, 52.0);
    }

    #[test]
    fn a_desktop_has_no_battery() {
        let found = readings(serde_json::from_str(r#"{"disks":[]}"#).unwrap(), 7);
        assert!(found.is_empty());
    }
}
