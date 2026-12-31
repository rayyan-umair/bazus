// ═══════════════════════════════════════════════════════════════════════
//  bazus · ask / model
//  Two ways to reach a language model: on this PC, or with your own key.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::time::Duration;

use anyhow::{bail, ensure, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use ureq::Agent;

pub trait Model {
    fn complete(&self, rules: &str, prompt: &str) -> Result<String>;
    /// Does the text stay on this PC?
    fn is_local(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Ollama,
    /// Anything that speaks the widely copied `/chat/completions` format.
    OpenAiCompatible,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    pub service: Service,
    pub address: String,
    pub model: String,
    /// Must be switched on by hand before anything leaves this PC.
    #[serde(default)]
    pub allow_remote: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            service: Service::Ollama,
            address: "http://127.0.0.1:11434".into(),
            model: String::new(),
            allow_remote: false,
        }
    }
}

impl Settings {
    /// On the command line the key comes from the environment. The desktop app
    /// keeps it in Windows Credential Manager. It is never written to a file.
    const KEY: &'static str = "BAZUS_AI_KEY";

    pub fn open(&self) -> Result<Box<dyn Model>> {
        self.open_with_key(std::env::var(Self::KEY).ok())
    }

    pub fn open_with_key(&self, key: Option<String>) -> Result<Box<dyn Model>> {
        let key = key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty());
        ensure!(!self.model.trim().is_empty(), "Choose a model in Settings first.");
        let local = is_this_pc(&self.address);
        if !local {
            ensure!(
                self.allow_remote,
                "That address is not on this PC. Allow sending evidence out in Settings first."
            );
            ensure!(self.address.starts_with("https://"), "An address outside this PC must use https.");
        }
        let agent = Agent::config_builder()
            // A large model on a slow PC needs a while for the first word.
            .timeout_global(Some(Duration::from_secs(120)))
            // A redirect could lead the key or the evidence somewhere else.
            .max_redirects(0)
            .build()
            .into();
        Ok(Box::new(Remote { agent, settings: self.clone(), local, key }))
    }
}

/// Sends one tiny question, so a wrong address, model or key shows up during
/// setup instead of in the middle of an investigation.
pub fn try_model(model: &dyn Model) -> Result<()> {
    let reply = model.complete(
        "You are being tested. Reply with JSON only.",
        "Reply with exactly this JSON: {\"ok\": true}",
    )?;
    ensure!(!reply.trim().is_empty(), "The model sent an empty reply.");
    Ok(())
}

/// Only literal loopback addresses. A name like `localhost.example.com` would
/// fool a check that merely looks for the word.
fn is_this_pc(address: &str) -> bool {
    let Some((_, rest)) = address.split_once("://") else { return false };
    let place = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    // In "127.0.0.1:80@example.com" the PC is example.com. The rest is a name
    // and a password, and nobody needs one of those for their own PC.
    if place.contains('@') {
        return false;
    }
    let host = match place.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => place.rsplit_once(':').map_or(place, |(host, _)| host),
    };
    matches!(host, "127.0.0.1" | "localhost" | "::1")
}

struct Remote {
    agent: Agent,
    settings: Settings,
    local: bool,
    key: Option<String>,
}

impl Model for Remote {
    fn is_local(&self) -> bool {
        self.local
    }

    fn complete(&self, rules: &str, prompt: &str) -> Result<String> {
        let address = self.settings.address.trim_end_matches('/');
        let messages = json!([{ "role": "system", "content": rules }, { "role": "user", "content": prompt }]);
        let (url, body, path) = match self.settings.service {
            Service::Ollama => (
                format!("{address}/api/chat"),
                json!({
                    "model": self.settings.model, "messages": messages, "stream": false,
                    "format": "json", "options": { "temperature": 0.1 },
                }),
                "/message/content",
            ),
            Service::OpenAiCompatible => (
                format!("{address}/chat/completions"),
                json!({ "model": self.settings.model, "messages": messages }),
                "/choices/0/message/content",
            ),
        };
        let mut request = self.agent.post(&url);
        if let Some(key) = &self.key {
            request = request.header("Authorization", &format!("Bearer {key}"));
        }
        let reply: Value = match request.send_json(&body) {
            Ok(mut reply) => reply.body_mut().read_json().context("The model sent something unreadable.")?,
            Err(ureq::Error::StatusCode(404)) => {
                bail!("The model {} was not found there.", self.settings.model)
            }
            Err(ureq::Error::StatusCode(401 | 403)) => bail!("The key was refused. Check the API key."),
            Err(error) => bail!("The model could not be reached: {error}"),
        };
        reply
            .pointer(path)
            .and_then(Value::as_str)
            .map(str::to_string)
            .context("The model sent an empty reply.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn near_and_far() {
        for near in ["http://127.0.0.1:11434", "http://localhost:1234/v1", "http://[::1]:11434"] {
            assert!(is_this_pc(near), "{near}");
        }
        for far in [
            "https://api.example.com/v1",
            "http://localhost.example.com",
            "http://127.0.0.1@evil.example",
            "http://127.0.0.1:80@evil.example",
            "http://[::1]:80@evil.example/v1",
            "localhost",
        ] {
            assert!(!is_this_pc(far), "{far}");
        }
    }

    #[test]
    fn far_needs_permission_and_https() {
        let far = Settings {
            service: Service::OpenAiCompatible,
            address: "http://api.example.com/v1".into(),
            model: "m".into(),
            allow_remote: false,
        };
        assert!(far.open().is_err());
        assert!(Settings { allow_remote: true, ..far.clone() }.open().is_err());
        assert!(Settings { allow_remote: true, address: "https://api.example.com/v1".into(), ..far }
            .open()
            .is_ok());
    }

    /// A pretend provider on this PC that answers once and reports what it got.
    fn one_answer(status: &str, body: &str) -> (String, std::thread::JoinHandle<String>) {
        use std::io::{Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let reply = format!(
            "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
        let seen = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            // Read the whole request before answering. Windows resets a
            // connection that is closed with unread bytes in it, and the
            // client would then see a broken connection instead of the reply.
            let mut request = Vec::new();
            let mut chunk = [0; 4096];
            loop {
                let length = socket.read(&mut chunk).unwrap();
                request.extend_from_slice(&chunk[..length]);
                let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
                if let Some(end) = text.find("\r\n\r\n") {
                    let body = text[..end]
                        .lines()
                        .find_map(|line| line.strip_prefix("content-length:"))
                        .and_then(|value| value.trim().parse::<usize>().ok())
                        .unwrap_or(0);
                    if request.len() >= end + 4 + body {
                        break;
                    }
                }
                if length == 0 {
                    break;
                }
            }
            socket.write_all(reply.as_bytes()).unwrap();
            socket.flush().unwrap();
            String::from_utf8_lossy(&request).into_owned()
        });
        (address, seen)
    }

    fn settings(address: String) -> Settings {
        Settings { service: Service::OpenAiCompatible, address, model: "tiny".into(), allow_remote: false }
    }

    #[test]
    fn the_setup_test_sends_the_typed_key() {
        let (address, seen) =
            one_answer("200 OK", r#"{"choices":[{"message":{"content":"{\"ok\": true}"}}]}"#);
        let model = settings(address).open_with_key(Some(" sk-typed ".into())).unwrap();
        try_model(&*model).unwrap();
        let request = seen.join().unwrap();
        assert!(request.starts_with("POST /v1/chat/completions"), "{request}");
        assert!(request.to_ascii_lowercase().contains("authorization: bearer sk-typed\r\n"), "{request}");
    }

    #[test]
    fn a_refused_key_is_said_plainly() {
        let (address, seen) = one_answer("401 Unauthorized", "{}");
        let model = settings(address).open_with_key(Some("wrong".into())).unwrap();
        let error = try_model(&*model).unwrap_err().to_string();
        assert_eq!(error, "The key was refused. Check the API key.");
        assert!(!seen.join().unwrap().is_empty());
    }

    #[test]
    fn an_empty_key_sends_no_header() {
        let (address, seen) = one_answer("200 OK", r#"{"choices":[{"message":{"content":"ok"}}]}"#);
        let model = settings(address).open_with_key(Some("   ".into())).unwrap();
        try_model(&*model).unwrap();
        assert!(!seen.join().unwrap().to_ascii_lowercase().contains("authorization"));
    }
}
