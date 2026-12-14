// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / counters
//  Processor, memory and disk, for the PC as a whole.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::mem::{size_of, zeroed};

use anyhow::{ensure, Result};
use windows_sys::Win32::{
    Foundation::FILETIME,
    System::{
        Performance::{
            PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterValue,
            PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        },
        ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
        SystemInformation::{GetSystemTimeAsFileTime, GlobalMemoryStatusEx, MEMORYSTATUSEX},
        Threading::{GetCurrentProcess, GetProcessTimes, GetSystemTimes},
    },
};

use super::wide;
use crate::OwnCost;

pub struct Load {
    pub cpu: f32,
    pub memory: f32,
    pub disk: f32,
}

pub struct Counters {
    /// `None` on PCs where disk counters are switched off. Processor and
    /// memory still work there, so this is not worth failing over.
    disk: Option<DiskCounter>,
    last: (u64, u64),
}

impl Counters {
    pub fn open() -> Result<Self> {
        Ok(Counters { disk: DiskCounter::open().ok(), last: system_times()? })
    }

    /// Whether Windows lets Bazus read how busy the disk is.
    pub fn sees_the_disk(&self) -> bool {
        self.disk.is_some()
    }

    pub fn read(&mut self) -> Result<Load> {
        let (idle, total) = system_times()?;
        let (was_idle, was_total) = std::mem::replace(&mut self.last, (idle, total));
        let passed = total.saturating_sub(was_total).max(1);
        let rested = idle.saturating_sub(was_idle).min(passed);
        Ok(Load {
            cpu: 100.0 * (passed - rested) as f32 / passed as f32,
            memory: memory_in_use()?,
            disk: self.disk.as_mut().and_then(DiskCounter::busy).unwrap_or(0.0),
        })
    }
}

fn system_times() -> Result<(u64, u64)> {
    // SAFETY: three valid, writable FILETIMEs, which is all the call asks for.
    unsafe {
        let (mut idle, mut kernel, mut user) = (zeroed(), zeroed(), zeroed());
        ensure!(GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0, "processor times are not available");
        // Windows counts idle time as kernel time, so the sum is everything.
        Ok((number(idle), number(kernel) + number(user)))
    }
}

fn memory_in_use() -> Result<f32> {
    // SAFETY: the structure is zeroed and carries its own size, as required.
    unsafe {
        let mut status: MEMORYSTATUSEX = zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        ensure!(GlobalMemoryStatusEx(&mut status) != 0, "memory status is not available");
        let used = status.ullTotalPhys - status.ullAvailPhys;
        Ok(100.0 * used as f32 / status.ullTotalPhys.max(1) as f32)
    }
}

pub fn own_cost() -> Option<OwnCost> {
    // SAFETY: the handle of the current process is always valid and needs no
    // closing. Every structure is zeroed, writable and passed with its size.
    unsafe {
        let me = GetCurrentProcess();
        let (mut created, mut exited, mut kernel, mut user, mut now) =
            (zeroed(), zeroed(), zeroed(), zeroed(), zeroed());
        let mut memory: PROCESS_MEMORY_COUNTERS = zeroed();
        memory.cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if GetProcessTimes(me, &mut created, &mut exited, &mut kernel, &mut user) == 0
            || K32GetProcessMemoryInfo(me, &mut memory, memory.cb) == 0
        {
            return None;
        }
        GetSystemTimeAsFileTime(&mut now);
        let lived = number(now).saturating_sub(number(created)).max(1) as f64;
        let processors = std::thread::available_parallelism().map_or(1, usize::from) as f64;
        Some(OwnCost {
            cpu: 100.0 * (number(kernel) + number(user)) as f64 / lived / processors,
            memory_mb: memory.WorkingSetSize as f64 / 1e6,
        })
    }
}

fn number(time: FILETIME) -> u64 {
    u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime)
}

struct DiskCounter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}

impl DiskCounter {
    fn open() -> Result<Self> {
        // "% Disk Time" can read 400 on a fast drive. Idle time cannot lie:
        // a disk is busy whenever it is not idle.
        let path = wide(r"\PhysicalDisk(_Total)\% Idle Time");
        // SAFETY: `path` is zero-terminated and outlives both calls. The query
        // is closed in `drop`.
        unsafe {
            let mut query = zeroed();
            ensure!(PdhOpenQueryW(std::ptr::null(), 0, &mut query) == 0, "no performance query");
            let mut me = DiskCounter { query, counter: zeroed() };
            ensure!(
                PdhAddEnglishCounterW(me.query, path.as_ptr(), 0, &mut me.counter) == 0,
                "no disk counter"
            );
            PdhCollectQueryData(me.query);
            Ok(me)
        }
    }

    fn busy(&mut self) -> Option<f32> {
        // SAFETY: both handles were opened together and are still open. The
        // union is read as the type that was asked for.
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let mut value: PDH_FMT_COUNTERVALUE = zeroed();
            let status =
                PdhGetFormattedCounterValue(self.counter, PDH_FMT_DOUBLE, std::ptr::null_mut(), &mut value);
            (status == 0).then(|| (100.0 - value.Anonymous.doubleValue as f32).clamp(0.0, 100.0))
        }
    }
}

impl Drop for DiskCounter {
    fn drop(&mut self) {
        // SAFETY: closed exactly once. Closing the query frees its counter.
        unsafe { PdhCloseQuery(self.query) };
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn bazus_knows_its_own_weight() {
        let cost = super::own_cost().unwrap();
        assert!((0.0..=100.0).contains(&cost.cpu), "{cost:?}");
        assert!(cost.memory_mb > 0.5, "{cost:?}");
    }
}
