// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / event_log
//  Reads what is new, remembers where it stopped.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The first time, it reads the last seven days. That is why Bazus has
//! something to say a minute after it is installed, even though it was not
//! there when things went wrong.

use std::{collections::HashMap, ptr::null};

use anyhow::{bail, Result};
use bazus_model::{Event, DAY};
use bazus_store::Store;
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_EVT_CHANNEL_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS},
    System::EventLog::{
        EvtClose, EvtFormatMessage, EvtFormatMessageEvent, EvtNext, EvtOpenPublisherMetadata, EvtQuery,
        EvtQueryChannelPath, EvtQueryForwardDirection, EvtQueryReverseDirection, EvtRender,
        EvtRenderEventXml, EVT_HANDLE,
    },
};

use super::wide;
use crate::{log_xml, sift};

/// Some of these do not exist on every PC, some are switched off, and some
/// need more rights than Bazus has. All of that is fine: it reads what it can.
const CHANNELS: &[&str] = &[
    "System",
    "Application",
    "Microsoft-Windows-TaskScheduler/Operational",
    "Microsoft-Windows-WLAN-AutoConfig/Operational",
    "Microsoft-Windows-Windows Defender/Operational",
    "Microsoft-Windows-PrintService/Operational",
    "Microsoft-Windows-Diagnostics-Performance/Operational",
];

/// A handle that closes itself.
struct Handle(EVT_HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: each handle has exactly one owner, so it is closed once.
        unsafe { EvtClose(self.0) };
    }
}

pub struct EventLogs {
    /// Opening a provider's message file is slow, and the same few providers
    /// write nearly everything.
    publishers: HashMap<String, Option<Handle>>,
    started: bool,
}

impl EventLogs {
    pub fn new() -> Self {
        EventLogs { publishers: HashMap::new(), started: false }
    }

    pub fn read_new(&mut self, store: &Store) -> Result<Vec<Event>> {
        let first_round = !std::mem::replace(&mut self.started, true);
        let mut events = Vec::new();
        let mut problem = None;
        for channel in CHANNELS {
            let bookmark = format!("log/{channel}");
            let mut last: Option<u64> = store.note(&bookmark)?.and_then(|text| text.parse().ok());
            // If somebody deleted the log, its numbering starts over and the
            // old bookmark would wait forever.
            if first_round && last.is_some_and(|last| newest(channel).is_some_and(|newest| newest < last)) {
                last = None;
            }
            let filter = match last {
                Some(last) => format!("*[System[EventRecordID > {last}]]"),
                None => format!("*[System[TimeCreated[timediff(@SystemTime) <= {}]]]", 7 * DAY),
            };
            match self.read_channel(channel, &filter, &mut events) {
                Ok(Some(read_to)) => store.set_note(&bookmark, &read_to.to_string())?,
                Ok(None) => {}
                Err(error) => problem = Some(error),
            }
        }
        // Only a PC where nothing can be read is worth complaining about.
        match problem {
            Some(error) if first_round && events.is_empty() => Err(error),
            _ => Ok(events),
        }
    }

    /// Adds matching events and returns the number of the last one seen.
    fn read_channel(&mut self, channel: &str, filter: &str, events: &mut Vec<Event>) -> Result<Option<u64>> {
        let Some(query) = open(channel, filter, EvtQueryForwardDirection)? else { return Ok(None) };
        let mut read_to = None;
        while let Some(batch) = next_batch(&query) {
            for handle in batch {
                let Some(entry) = render(&handle).as_deref().and_then(log_xml::parse) else { continue };
                read_to = Some(entry.record);
                let mut event = entry.event;
                // Formatting a message is the expensive part. Do it only for
                // entries that will be kept.
                if sift::worth_keeping(&event) {
                    event.message = self.message(&handle, &event).unwrap_or_default();
                }
                events.push(event);
            }
        }
        Ok(read_to)
    }

    /// The sentence Event Viewer shows. Windows does not store it. It is put
    /// together on demand from a template in the provider's own files.
    fn message(&mut self, event: &Handle, about: &Event) -> Option<String> {
        const LONGEST: usize = 600;
        let provider = match about.source.as_str() {
            "DNS Client Events" => "Microsoft-Windows-DNS-Client".to_string(),
            name => name.to_string(),
        };
        let publisher = self.publishers.entry(provider.clone()).or_insert_with(|| {
            // The short name was made by cutting off a prefix, so try both.
            [format!("Microsoft-Windows-{provider}"), provider.clone()].iter().find_map(|name| {
                let name = wide(name);
                // SAFETY: the name is zero-terminated, and null or zero means
                // "use the default" for every other argument.
                let handle = unsafe { EvtOpenPublisherMetadata(0, name.as_ptr(), null(), 0, 0) };
                (handle != 0).then_some(Handle(handle))
            })
        });
        let publisher = publisher.as_ref()?;
        let text = with_growing_buffer(|buffer, size, used| {
            // SAFETY: `buffer` has room for `size` UTF-16 units, and both
            // handles are open.
            unsafe {
                EvtFormatMessage(
                    publisher.0,
                    event.0,
                    0,
                    0,
                    null(),
                    EvtFormatMessageEvent,
                    size,
                    buffer,
                    used,
                ) != 0
            }
        })?;
        Some(text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(LONGEST).collect())
    }
}

/// For `bazus doctor`: can each log be opened, and when was it last written?
/// Returns the log's name with the time of its newest entry, `Ok(None)` for a
/// log that does not exist here, or the reason it cannot be read.
pub fn check() -> Vec<(&'static str, Result<Option<Option<i64>>>)> {
    CHANNELS
        .iter()
        .map(|&channel| {
            let newest = open(channel, "*", EvtQueryReverseDirection).map(|query| {
                query.map(|query| {
                    let first = next_batch(&query)?.into_iter().next()?;
                    Some(log_xml::parse(&render(&first)?)?.event.at)
                })
            });
            (channel, newest)
        })
        .collect()
}

fn open(channel: &str, filter: &str, direction: u32) -> Result<Option<Handle>> {
    let (path, filter) = (wide(channel), wide(filter));
    // SAFETY: both strings are zero-terminated and live until the call ends.
    let handle = unsafe { EvtQuery(0, path.as_ptr(), filter.as_ptr(), EvtQueryChannelPath | direction) };
    if handle != 0 {
        return Ok(Some(Handle(handle)));
    }
    // SAFETY: reads a number that belongs to this thread.
    match unsafe { GetLastError() } {
        ERROR_EVT_CHANNEL_NOT_FOUND => Ok(None),
        code => bail!("the log {channel} cannot be opened (error {code})"),
    }
}

fn newest(channel: &str) -> Option<u64> {
    let query = open(channel, "*", EvtQueryReverseDirection).ok()??;
    let first = next_batch(&query)?.into_iter().next()?;
    Some(log_xml::parse(&render(&first)?)?.record)
}

fn next_batch(query: &Handle) -> Option<Vec<Handle>> {
    let mut handles: [EVT_HANDLE; 32] = [0; 32];
    let mut count = 0;
    // SAFETY: the array has room for as many handles as are asked for.
    let ok = unsafe { EvtNext(query.0, handles.len() as u32, handles.as_mut_ptr(), 5_000, 0, &mut count) };
    if ok == 0 {
        // SAFETY: reads a number that belongs to this thread.
        let code = unsafe { GetLastError() };
        if code != ERROR_NO_MORE_ITEMS {
            eprintln!("bazus: a log stopped early (error {code})");
        }
        return None;
    }
    Some(handles[..count as usize].iter().map(|h| Handle(*h)).collect())
}

fn render(event: &Handle) -> Option<String> {
    with_growing_buffer(|buffer, size, used| {
        let mut properties = 0;
        // SAFETY: this call counts in bytes, so the size is doubled going in
        // and halved coming out.
        unsafe {
            let ok =
                EvtRender(0, event.0, EvtRenderEventXml, size * 2, buffer.cast(), used, &mut properties) != 0;
            *used = used.div_ceil(2);
            ok
        }
    })
}

/// Windows says how much room it needs only after it was given too little.
fn with_growing_buffer(mut call: impl FnMut(*mut u16, u32, &mut u32) -> bool) -> Option<String> {
    let mut buffer = vec![0u16; 2_048];
    for _ in 0..2 {
        let mut used = 0;
        if call(buffer.as_mut_ptr(), buffer.len() as u32, &mut used) {
            let text = &buffer[..(used as usize).min(buffer.len())];
            return Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_string());
        }
        // SAFETY: reads a number that belongs to this thread.
        if unsafe { GetLastError() } != ERROR_INSUFFICIENT_BUFFER {
            return None;
        }
        buffer.resize(used as usize + 1, 0);
    }
    None
}
