// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / guard
//  Passwords, tokens, and what happens when somebody keeps guessing.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Mutex,
    time::{Duration, Instant},
};

use anyhow::{anyhow, ensure, Result};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use base64::{prelude::BASE64_URL_SAFE_NO_PAD, Engine};
use sha2::{Digest, Sha256};

// ── Passwords ──────────────────────────────────────────────────────────

/// Passwords are short and guessable, so checking one is made slow on purpose.
pub fn hash_password(password: &str) -> Result<String> {
    ensure!(password.chars().count() >= 12, "Use at least 12 characters. A short sentence works well.");
    ensure!(password.len() <= 1_024, "That password is too long.");
    let mut salt = [0u8; 16];
    getrandom::fill(&mut salt).map_err(|e| anyhow!("no random numbers: {e}"))?;
    let salt = SaltString::encode_b64(&salt).map_err(|e| anyhow!("{e}"))?;
    Ok(Argon2::default().hash_password(password.as_bytes(), &salt).map_err(|e| anyhow!("{e}"))?.to_string())
}

/// Takes the same time whether or not the person exists. Otherwise a stopwatch
/// would reveal which names are real.
pub fn check_password(password: &str, stored: Option<&str>) -> bool {
    const NOBODY: &str =
        "$argon2id$v=19$m=19456,t=2,p=1$bm9ib2R5bm9ib2R5bm8$S2hfPQXUuvYVVGDrOfRn1Vfl6lwmJPNjZcvDkq0k+Y4";
    if password.len() > 1_024 {
        return false;
    }
    let Ok(hash) = PasswordHash::new(stored.unwrap_or(NOBODY)) else { return false };
    let right = Argon2::default().verify_password(password.as_bytes(), &hash).is_ok();
    right && stored.is_some()
}

// ── Tokens ─────────────────────────────────────────────────────────────

/// 256 random bits. Nobody guesses these, so a fast hash is enough for them.
pub fn new_token() -> Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| anyhow!("no random numbers: {e}"))?;
    Ok(BASE64_URL_SAFE_NO_PAD.encode(bytes))
}

/// Only fingerprints are stored. A stolen database contains no usable token.
pub fn fingerprint(token: &str) -> String {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(token.as_bytes()))
}

// ── Sessions ───────────────────────────────────────────────────────────

const SESSION: Duration = Duration::from_secs(12 * 3_600);

/// Kept in memory on purpose: restarting the server signs everybody out.
#[derive(Default)]
pub struct Sessions(Mutex<HashMap<String, Session>>);

#[derive(Clone)]
pub struct Session {
    pub person: String,
    /// The stored password at sign-in. When it is no longer the same, the
    /// person was removed or got a new password, and the session is over.
    pub password: String,
    since: Instant,
}

impl Sessions {
    pub fn start(&self, person: &str, password: &str) -> Result<String> {
        let token = new_token()?;
        let key = fingerprint(&token);
        let mut sessions = self.0.lock().unwrap_or_else(|e| e.into_inner());
        sessions.retain(|_, session| session.since.elapsed() < SESSION);
        let session = Session { person: person.into(), password: password.into(), since: Instant::now() };
        sessions.insert(key, session);
        Ok(token)
    }

    pub fn find(&self, token: &str) -> Option<Session> {
        let key = fingerprint(token);
        let sessions = self.0.lock().unwrap_or_else(|e| e.into_inner());
        sessions.get(&key).filter(|session| session.since.elapsed() < SESSION).cloned()
    }

    pub fn end(&self, token: &str) {
        let key = fingerprint(token);
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&key);
    }
}

// ── Patience ───────────────────────────────────────────────────────────

const TRIES: u32 = 5;
const PAUSE: Duration = Duration::from_secs(5 * 60);

/// Five wrong passwords from one address, then five minutes of silence.
///
/// It counts per address, not per person. Counting per person would let
/// anybody lock a colleague out just by typing their name.
#[derive(Default)]
pub struct Patience(Mutex<HashMap<IpAddr, (u32, Instant)>>);

impl Patience {
    /// Counts the attempt *before* the password is checked, so that many
    /// guesses sent at the same moment cannot all slip through.
    pub fn try_once(&self, from: IpAddr) -> bool {
        let mut tries = self.0.lock().unwrap_or_else(|e| e.into_inner());
        tries.retain(|_, (_, last)| last.elapsed() < PAUSE);
        let (count, last) = tries.entry(from).or_insert((0, Instant::now()));
        if *count >= TRIES {
            return false;
        }
        *count += 1;
        *last = Instant::now();
        true
    }

    pub fn forgive(&self, from: IpAddr) {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).remove(&from);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passwords() {
        assert!(hash_password("short").is_err());
        let hash = hash_password("one stray camel").unwrap();
        assert!(check_password("one stray camel", Some(&hash)));
        assert!(!check_password("one stray horse", Some(&hash)));
        assert!(!check_password("one stray camel", None));
        assert_ne!(hash, hash_password("one stray camel").unwrap());
    }

    #[test]
    fn the_decoy_hash_is_valid_so_it_really_costs_time() {
        let started = Instant::now();
        check_password("anything at all", None);
        assert!(started.elapsed() > Duration::from_millis(3));
    }

    #[test]
    fn sessions_begin_and_end() {
        let sessions = Sessions::default();
        let token = sessions.start("dana", "a hash").unwrap();
        assert_eq!(sessions.find(&token).unwrap().person, "dana");
        assert!(sessions.find("guess").is_none());
        sessions.end(&token);
        assert!(sessions.find(&token).is_none());
    }

    #[test]
    fn patience_runs_out_for_one_address_only() {
        let patience = Patience::default();
        let (a, b) = ("10.0.0.1".parse().unwrap(), "10.0.0.2".parse().unwrap());
        assert!((0..5).all(|_| patience.try_once(a)));
        assert!(!patience.try_once(a));
        assert!(patience.try_once(b));
        patience.forgive(a);
        assert!(patience.try_once(a));
    }
}
