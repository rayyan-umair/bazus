// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / processes
//  Every process on the PC, from a single system call.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The obvious way is to open each process and ask it four questions. With
//! 200 processes that is a thousand calls every two seconds, and Windows
//! refuses to open other users' processes anyway, which hides exactly the
//! services worth watching.
//!
//! `NtQuerySystemInformation` returns one block of memory with all of them in
//! it. Task Manager works the same way. The layout of that block has been the
//! same on 64-bit Windows since Vista.

use std::{
    collections::HashMap,
    mem::{offset_of, size_of},
    time::Instant,
};

use anyhow::{bail, ensure, Context, Result};
use bazus_model::ProcessLoad;
use windows_sys::{
    Wdk::System::SystemInformation::{NtQuerySystemInformation, SystemProcessInformation},
    Win32::{
        Foundation::{CloseHandle, HANDLE, STATUS_INFO_LENGTH_MISMATCH, UNICODE_STRING},
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, TerminateProcess, PROCESS_QUERY_LIMITED_INFORMATION,
            PROCESS_TERMINATE,
        },
    },
};

/// The start of each entry in the block. Fields that Bazus does not read are
/// still listed, because they decide where the others are.
#[repr(C)]
struct Entry {
    next: u32,
    threads: u32,
    private_working_set: i64,
    hard_faults: u32,
    thread_peak: u32,
    cycles: u64,
    created: i64,
    user_time: i64,
    kernel_time: i64,
    name: UNICODE_STRING,
    priority: i32,
    pid: usize,
    parent: usize,
    handles: u32,
    session: u32,
    key: usize,
    peak_virtual: usize,
    virtual_size: usize,
    page_faults: u32,
    peak_working_set: usize,
    working_set: usize,
    quota: [usize; 4],
    pagefile: usize,
    peak_pagefile: usize,
    private_bytes: usize,
    reads: i64,
    writes: i64,
    others: i64,
    bytes_read: i64,
    bytes_written: i64,
    bytes_other: i64,
}

// If a field were ever added or resized by mistake, this stops the build.
#[cfg(target_pointer_width = "64")]
const _: () = {
    assert!(offset_of!(Entry, name) == 0x38);
    assert!(offset_of!(Entry, pid) == 0x50);
    assert!(offset_of!(Entry, working_set) == 0x90);
    assert!(offset_of!(Entry, private_bytes) == 0xC8);
    assert!(offset_of!(Entry, bytes_other) == 0xF8);
    assert!(size_of::<Entry>() == 0x100);
};

/// The numbers that only grow, kept from last time to work out a rate.
#[derive(Clone, Copy)]
struct Totals {
    created: i64,
    time: i64,
    bytes: i64,
}

#[derive(Default)]
pub struct Processes {
    /// Kept between calls. Asking for a megabyte every two seconds would be
    /// a silly way to measure memory use.
    block: Vec<u64>,
    before: HashMap<usize, Totals>,
    asked: Option<Instant>,
}

impl Processes {
    pub fn read(&mut self) -> Result<Vec<ProcessLoad>> {
        let length = self.fill()?;
        let seconds = self.asked.replace(Instant::now()).map_or(0.0, |then| then.elapsed().as_secs_f32());
        let processors = std::thread::available_parallelism().map_or(1, usize::from) as f32;

        let mut loads = Vec::new();
        let mut totals = HashMap::with_capacity(self.before.len());
        let mut offset = 0;
        while offset + size_of::<Entry>() <= length {
            // SAFETY: the check above keeps the whole entry inside the part of
            // the block that Windows filled. It is copied out, because nothing
            // promises that every entry starts on an aligned address.
            let entry: Entry =
                unsafe { self.block.as_ptr().byte_add(offset).cast::<Entry>().read_unaligned() };

            let now = Totals {
                created: entry.created,
                time: entry.user_time + entry.kernel_time,
                bytes: entry.bytes_read + entry.bytes_written,
            };
            totals.insert(entry.pid, now);
            // The same PID with another birthday is another process.
            let before = self.before.get(&entry.pid).filter(|b| b.created == now.created);
            let per_second = |now: i64, before: i64| match seconds {
                s if s > 0.0 => (now - before).max(0) as f32 / s,
                _ => 0.0,
            };
            // PID 0 is the idle process: the time nobody needed.
            if entry.pid != 0 {
                loads.push(ProcessLoad {
                    pid: entry.pid as u32,
                    parent: entry.parent as u32,
                    name: self.name_of(&entry, length),
                    // Times are counted in units of 100 nanoseconds.
                    cpu: before.map_or(0.0, |b| {
                        (per_second(now.time, b.time) / 1e7 / processors * 100.0).min(100.0)
                    }),
                    memory_mb: entry.private_working_set.max(0) as f32 / 1e6,
                    committed_mb: entry.private_bytes as f32 / 1e6,
                    io_mb_s: before.map_or(0.0, |b| per_second(now.bytes, b.bytes) / 1e6),
                    handles: entry.handles,
                });
            }
            if entry.next == 0 {
                break;
            }
            offset += entry.next as usize;
        }
        self.before = totals;
        Ok(loads)
    }

    /// Asks Windows to fill the block, with more room each time it refuses.
    fn fill(&mut self) -> Result<usize> {
        if self.block.is_empty() {
            self.block.resize(64 * 1024, 0);
        }
        for _ in 0..8 {
            let size = (self.block.len() * size_of::<u64>()) as u32;
            let mut needed = 0;
            // SAFETY: the pointer and the size describe the same buffer.
            let status = unsafe {
                NtQuerySystemInformation(
                    SystemProcessInformation,
                    self.block.as_mut_ptr().cast(),
                    size,
                    &mut needed,
                )
            };
            if status >= 0 {
                return Ok(needed.min(size) as usize);
            }
            ensure!(status == STATUS_INFO_LENGTH_MISMATCH, "process list refused ({status:#x})");
            // Processes may start between two calls, so ask for extra.
            self.block.resize(needed as usize / size_of::<u64>() + 8 * 1024, 0);
        }
        bail!("the process list keeps growing")
    }

    fn name_of(&self, entry: &Entry, length: usize) -> String {
        let start = entry.name.Buffer as usize;
        let block = self.block.as_ptr() as usize;
        let bytes = entry.name.Length as usize;
        // The name is stored in the same block. Trust that, but check it.
        if bytes == 0 || start < block || start + bytes > block + length {
            return "System".into();
        }
        let name: Vec<u16> = (0..bytes / 2)
            // SAFETY: the range was just checked. Unaligned, as above.
            .map(|n| unsafe { entry.name.Buffer.add(n).read_unaligned() })
            .collect();
        String::from_utf16_lossy(&name)
    }
}

/// An open process that closes its handle by itself.
pub struct Opened(HANDLE);

impl Opened {
    pub fn new(pid: u32, rights: u32) -> Option<Self> {
        // SAFETY: plain numbers go in. The handle that comes out is checked,
        // and from then on owned by this value alone.
        let handle = unsafe { OpenProcess(rights | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        (!handle.is_null()).then_some(Opened(handle))
    }

    pub fn path(&self) -> Option<String> {
        let mut path = vec![0u16; 32_768];
        let mut length = path.len() as u32;
        // SAFETY: the buffer and its length are passed together.
        let known = unsafe { QueryFullProcessImageNameW(self.0, 0, path.as_mut_ptr(), &mut length) } != 0;
        known.then(|| String::from_utf16_lossy(&path[..length as usize]))
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        // SAFETY: opened in `new`, closed exactly once, here.
        unsafe { CloseHandle(self.0) };
    }
}

/// Ends a process if it still has the expected name.
pub fn end(pid: u32, name: &str) -> Result<()> {
    let process = Opened::new(pid, PROCESS_TERMINATE)
        .with_context(|| format!("Windows does not allow you to end {name}, or it has already closed."))?;
    // The handle pins this one process. Even if it ends now, its PID cannot
    // be given to another before the handle is closed.
    let path = process.path().unwrap_or_default();
    let same = path.rsplit('\\').next().is_some_and(|file| file.eq_ignore_ascii_case(name));
    ensure!(same, "{name} has already closed.");
    // SAFETY: an open handle with the right to terminate.
    ensure!(unsafe { TerminateProcess(process.0, 1) } != 0, "Windows could not end {name}.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_very_process_is_on_the_list() {
        let mut processes = Processes::default();
        processes.read().unwrap();
        // Do some work, so there is something to measure.
        let until = Instant::now() + std::time::Duration::from_millis(300);
        while Instant::now() < until {
            std::hint::spin_loop();
        }
        let list = processes.read().unwrap();
        let me = list.iter().find(|p| p.pid == std::process::id()).expect("not found");
        assert!(me.name.to_lowercase().ends_with(".exe"), "{}", me.name);
        assert!(list.len() > 2);
    }
}
