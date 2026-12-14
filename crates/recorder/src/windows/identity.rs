// ═══════════════════════════════════════════════════════════════════════
//  bazus · recorder / windows / identity
//  "And you are?" Asks a program's file what it says about itself.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! The answer is whatever the author typed. Malware types "Microsoft
//! Corporation" too. So the interface writes "Says it is from", and nothing
//! in Bazus ever treats this as a sign of trust.

use std::{ffi::c_void, ptr::null_mut};

use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

use super::{processes::Opened, wide};
use crate::Identity;

pub fn identify(pid: u32) -> Option<Identity> {
    let path = Opened::new(pid, 0)?.path()?;
    let block = version_block(&path).unwrap_or_default();
    Some(Identity {
        description: read_text(&block, "FileDescription"),
        company: read_text(&block, "CompanyName"),
        path,
    })
}

fn version_block(path: &str) -> Option<Vec<u32>> {
    let path = wide(path);
    // SAFETY: the path is zero-terminated. The second call gets a buffer of
    // the size that the first one asked for.
    unsafe {
        let size = GetFileVersionInfoSizeW(path.as_ptr(), null_mut());
        if size == 0 {
            return None;
        }
        let mut block = vec![0u32; (size as usize).div_ceil(4)];
        (GetFileVersionInfoW(path.as_ptr(), 0, size, block.as_mut_ptr().cast()) != 0).then_some(block)
    }
}

/// Returns the part of the block stored under a name, as 16-bit units.
fn look_up(block: &[u32], name: &str) -> Option<Vec<u16>> {
    if block.is_empty() {
        return None;
    }
    let name = wide(name);
    let mut start: *mut c_void = null_mut();
    let mut length = 0u32;
    // SAFETY: the block was filled by Windows, and the name is zero-terminated.
    let found = unsafe { VerQueryValueW(block.as_ptr().cast(), name.as_ptr(), &mut start, &mut length) } != 0;
    if !found || start.is_null() || length == 0 {
        return None;
    }
    // The length counts characters for text and bytes for everything else, and
    // files with wrong lengths exist. Never read past the block.
    let room = (block.as_ptr() as usize + std::mem::size_of_val(block)).checked_sub(start as usize)? / 2;
    let count = (length as usize).min(room);
    // SAFETY: `start` lies inside the block, and `count` stays inside it.
    Some((0..count).map(|n| unsafe { start.cast::<u16>().add(n).read_unaligned() }).collect())
}

fn read_text(block: &[u32], field: &str) -> Option<String> {
    // The texts are filed under a language, and the file says which it has.
    let language = look_up(block, r"\VarFileInfo\Translation")?;
    let (language, encoding) = (language.first()?, language.get(1)?);
    let text = look_up(block, &format!(r"\StringFileInfo\{language:04x}{encoding:04x}\{field}"))?;
    let text: Vec<u16> = text.into_iter().take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&text).trim().to_string()).filter(|t| !t.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_process_has_a_path() {
        let me = identify(std::process::id()).unwrap();
        assert!(me.path.to_lowercase().ends_with(".exe"), "{}", me.path);
    }

    #[test]
    fn nobody_has_no_identity() {
        assert!(identify(0xFFFF_FFF0).is_none());
        assert!(read_text(&[], "CompanyName").is_none());
    }
}
