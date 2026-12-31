// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / health
//  The slow numbers: free space, drive health, battery wear.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    io::Read,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use anyhow::{bail, ensure, Context, Result};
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
    let mut command = Command::new(shell);
    command.args(["-NoProfile", "-NonInteractive", "-Command", QUESTION]).creation_flags(CREATE_NO_WINDOW);
    Ok(readings(serde_json::from_slice(&answer_within(command, PATIENCE)?)?, at))
}

/// A disk that is about to die can keep Windows' storage service, and
/// everybody who asks it something, waiting forever. The recorder has one
/// thread, so it must not be among them, least of all on that day.
const PATIENCE: Duration = Duration::from_secs(30);

fn answer_within(mut command: Command, patience: Duration) -> Result<Vec<u8>> {
    let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    let mut output = child.stdout.take().context("no way to read the answer")?;
    // Read on the side, or a long answer would fill the pipe and both would wait.
    let reader = std::thread::spawn(move || {
        let mut answer = Vec::new();
        output.read_to_end(&mut answer).map(|_| answer)
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if started.elapsed() > patience {
            let _ = child.kill();
            let _ = child.wait();
            bail!("Windows did not answer within {} seconds", patience.as_secs());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    ensure!(status.success(), "PowerShell did not answer");
    Ok(reader.join().map_err(|_| anyhow::anyhow!("the answer could not be read"))??)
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
    fn an_answer_is_read_and_silence_is_given_up_on() {
        let shell = |line: &str| {
            let mut command = Command::new("cmd");
            command.args(["/c", line]);
            command
        };
        let answer = answer_within(shell("echo well"), Duration::from_secs(20)).unwrap();
        assert_eq!(String::from_utf8_lossy(&answer).trim(), "well");
        // `ping` to this PC, once a second, is the classic way to wait.
        let started = Instant::now();
        assert!(answer_within(shell("ping -n 30 127.0.0.1 >nul"), Duration::from_secs(1)).is_err());
        assert!(started.elapsed() < Duration::from_secs(15));
    }

    #[test]
    fn a_desktop_has_no_battery() {
        let found = readings(serde_json::from_str(r#"{"disks":[]}"#).unwrap(), 7);
        assert!(found.is_empty());
    }
}
