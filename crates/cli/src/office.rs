// ═══════════════════════════════════════════════════════════════════════
//  bazus · cli / office
//  Setting up the server. Everything that changes who may do what is here,
//  at a terminal on the server itself, and nothing of it on the web page.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{net::SocketAddr, path::PathBuf};

use anyhow::{bail, ensure, Context, Result};
use bazus_office::{create_certificates, join_file_name, join_for, serve, Ledger, Options};
use clap::{Args, Subcommand};

use crate::say;

#[derive(Args)]
pub struct Place {
    /// Where the office keeps its certificates and database
    #[arg(long, default_value = "office-data")]
    folder: PathBuf,
}

#[derive(Subcommand)]
pub enum OfficeCommand {
    /// Prepare a new office. Run this once
    Init {
        /// Names or addresses the PCs will use for this server
        #[arg(required = true)]
        names: Vec<String>,
        #[command(flatten)]
        place: Place,
    },
    /// Let somebody sign in, or give them a new password
    AddPerson {
        name: String,
        #[command(flatten)]
        place: Place,
    },
    /// Stop somebody from signing in. Restart the server to end open sessions
    RemovePerson {
        name: String,
        #[command(flatten)]
        place: Place,
    },
    /// Make a join file for a PC
    AddPc {
        name: String,
        /// The address of this server, like https://bazus.local:8443
        #[arg(long)]
        server: String,
        #[command(flatten)]
        place: Place,
    },
    /// Forget a PC and refuse its reports
    RemovePc {
        name: String,
        #[command(flatten)]
        place: Place,
    },
    /// Show who signed in and what was changed
    Audit {
        #[arg(long, default_value_t = 50)]
        newest: u32,
        #[command(flatten)]
        place: Place,
    },
    /// Start the server
    Serve {
        #[arg(long, default_value = "0.0.0.0:8443")]
        listen: SocketAddr,
        /// The built interface
        #[arg(long, default_value = "office-pages")]
        pages: PathBuf,
        #[command(flatten)]
        place: Place,
    },
}

impl Place {
    fn ledger(&self) -> Result<Ledger> {
        ensure!(
            self.folder.join("authority.pem").exists(),
            "There is no office here yet. Run: bazus office init"
        );
        Ledger::open(&self.folder.join("office.db"))
    }
}

pub fn run(command: OfficeCommand) -> Result<()> {
    match command {
        OfficeCommand::Init { names, place } => {
            create_certificates(&place.folder, &names)?;
            println!("The office is ready in {}.", place.folder.display());
            println!("Keep that folder private: server.key in it is what PCs trust.");
            println!("Next: bazus office add-person YOUR-NAME");
        }
        OfficeCommand::AddPerson { name, place } => {
            let ledger = place.ledger()?;
            // Typed, not passed as an argument. Arguments are visible to every
            // program on the machine, and end up in the shell's history.
            let password = rpassword::prompt_password(format!("New password for {name}: "))?;
            if rpassword::prompt_password("Once more: ")? != password {
                bail!("The two did not match. Nothing was changed.");
            }
            ledger.set_person(&name, &password)?;
            println!("{name} can sign in.");
        }
        OfficeCommand::RemovePerson { name, place } => {
            place.ledger()?.remove_person(&name)?;
            println!("{name} can no longer sign in. Restart the server to end open sessions.");
        }
        OfficeCommand::AddPc { name, server, place } => {
            let join = join_for(&place.folder, &name, &server)?;
            let file = PathBuf::from(join_file_name(&name));
            std::fs::write(&file, serde_json::to_string_pretty(&join)?)
                .with_context(|| format!("cannot write {}", file.display()))?;
            println!("Wrote {}. On that PC, run: bazus join \"{}\"", file.display(), file.display());
            println!("It contains a secret. Delete it afterwards.");
        }
        OfficeCommand::RemovePc { name, place } => {
            place.ledger()?.remove_pc(&name)?;
            println!("{name} is gone, and its token no longer works.");
        }
        OfficeCommand::Audit { newest, place } => {
            for (at, who, what) in place.ledger()?.audit(newest)? {
                println!("{}  {}  {}", say::time(at), say::safe(&who), say::safe(&what));
            }
        }
        OfficeCommand::Serve { listen, pages, place } => {
            serve(Options { folder: place.folder, pages, listen })?;
        }
    }
    Ok(())
}
