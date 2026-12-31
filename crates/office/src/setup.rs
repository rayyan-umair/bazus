// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / setup
//  Making an office and handing out join files. Shared by the command line
//  and the setup window, so both do exactly the same thing.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    net::{Ipv4Addr, SocketAddr},
    path::Path,
};

use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};

use crate::{tls, Join, Ledger};

/// How this PC serves the office, kept beside the certificates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Server {
    pub listen: SocketAddr,
    /// The address PCs use, like `https://reception:8443`.
    pub address: String,
}

impl Server {
    const FILE: &'static str = "server.json";

    pub fn read(folder: &Path) -> Result<Self> {
        let text =
            std::fs::read_to_string(folder.join(Self::FILE)).context("this PC does not serve an office")?;
        Ok(serde_json::from_str(&text)?)
    }

    fn write(&self, folder: &Path) -> Result<()> {
        Ok(std::fs::write(folder.join(Self::FILE), serde_json::to_string_pretty(self)?)?)
    }
}

/// Is there an office in this folder already?
pub fn exists(folder: &Path) -> bool {
    folder.join(tls::AUTHORITY).exists()
}

/// Certificates, the first person who may sign in, and where to listen.
/// `names` are the names or addresses PCs will use; the first one goes into
/// the join files.
pub fn create_office(
    folder: &Path,
    names: &[String],
    port: u16,
    person: &str,
    password: &str,
) -> Result<Server> {
    let names: Vec<String> = names.iter().map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
    ensure!(!names.is_empty(), "Give at least one name or address for this server.");
    ensure!(port >= 1024, "Choose a port of 1024 or higher.");
    // Checked before anything is written, so a name or a password that is not
    // allowed leaves no half made office behind.
    crate::ledger::check_name(person)?;
    crate::guard::hash_password(password)?;
    let mut all = names.clone();
    // The server PC can then report to itself without a name of its own.
    if !all.iter().any(|n| n == "localhost") {
        all.push("localhost".into());
    }
    tls::create(folder, &all)?;
    Ledger::open(&folder.join("office.db"))?.set_person(person, password)?;
    let server = Server {
        listen: SocketAddr::from((Ipv4Addr::UNSPECIFIED, port)),
        address: format!("https://{}:{port}", names[0]),
    };
    server.write(folder)?;
    Ok(server)
}

/// A new token for a PC, packed with what it needs to trust this office.
/// Making one again for the same name replaces the old token.
pub fn join_for(folder: &Path, pc: &str, server: &str) -> Result<Join> {
    ensure!(exists(folder), "There is no office here yet. Run: bazus office init");
    ensure!(server.starts_with("https://"), "The server address must start with https://");
    let authority = std::fs::read_to_string(folder.join(tls::AUTHORITY))?;
    let token = Ledger::open(&folder.join("office.db"))?.add_pc(pc)?;
    Ok(Join { server: server.to_string(), token, authority })
}

/// A file name that Windows accepts, made from a PC's name.
pub fn join_file_name(pc: &str) -> String {
    let safe: String =
        pc.chars().map(|c| if c.is_alphanumeric() || "-_ ".contains(c) { c } else { '-' }).collect();
    format!("{}.bazusjoin", safe.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_office_from_start_to_join_file() {
        let folder = std::env::temp_dir().join(format!("bazus-setup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let names = ["reception".to_string(), " 192.168.1.20 ".to_string()];

        assert!(create_office(&folder, &names, 8443, "rayyan", "short").is_err());
        assert!(create_office(&folder, &names, 8443, "o'brien@example", "a long enough sentence").is_err());
        assert!(!exists(&folder), "a refused name or password must leave nothing behind");

        let server = create_office(&folder, &names, 8443, "rayyan", "a long enough sentence").unwrap();
        assert_eq!(server.address, "https://reception:8443");
        assert_eq!(Server::read(&folder).unwrap(), server);
        assert!(create_office(&folder, &names, 8443, "rayyan", "a long enough sentence").is_err());

        let join = join_for(&folder, "Front desk", &server.address).unwrap();
        assert!(join.authority.contains("BEGIN CERTIFICATE"));
        assert!(Ledger::open(&folder.join("office.db")).unwrap().has_people().unwrap());
        assert_eq!(join_file_name("Front desk/2"), "Front desk-2.bazusjoin");
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
