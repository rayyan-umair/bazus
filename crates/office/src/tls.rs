// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / tls
//  A small certificate authority for one office.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! A server inside an office has no public name, so no public authority will
//! vouch for it. The usual way out is to tell every client to skip the check,
//! which turns encryption into decoration.
//!
//! Instead, setup creates an authority that exists only for this server. Its
//! certificate travels inside the join file of each PC. From then on, a PC
//! talks to this server and to nothing that merely pretends to be it.

use std::{fs, path::Path};

use anyhow::{ensure, Context, Result};
use rcgen::{
    BasicConstraints, CertificateParams, DnType, ExtendedKeyUsagePurpose, IsCa, Issuer, KeyPair,
    KeyUsagePurpose,
};

pub const AUTHORITY: &str = "authority.pem";
pub const CERTIFICATE: &str = "server.pem";
pub const KEY: &str = "server.key";

/// `names` are the names or addresses that PCs will use for the server.
pub fn create(folder: &Path, names: &[String]) -> Result<()> {
    ensure!(!names.is_empty(), "Give at least one name or address for this server.");
    ensure!(
        !folder.join(KEY).exists(),
        "Certificates already exist in {}. Deleting them disconnects every PC.",
        folder.display()
    );

    let mut authority = CertificateParams::default();
    authority.distinguished_name.push(DnType::CommonName, "Bazus Office authority");
    authority.is_ca = IsCa::Ca(BasicConstraints::Constrained(0));
    authority.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
    let authority_key = KeyPair::generate()?;
    let authority_certificate = authority.self_signed(&authority_key)?;

    let mut server = CertificateParams::new(names.to_vec())?;
    server.distinguished_name.push(DnType::CommonName, names[0].as_str());
    server.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    let server_key = KeyPair::generate()?;
    let certificate = server.signed_by(&server_key, &Issuer::from_params(&authority, &authority_key))?;

    fs::create_dir_all(folder)?;
    fs::write(folder.join(AUTHORITY), authority_certificate.pem())?;
    fs::write(folder.join(CERTIFICATE), certificate.pem())?;
    write_secret(&folder.join(KEY), &server_key.serialize_pem())
    // The authority's own key is dropped right here. Nobody, including this
    // server, can ever issue another certificate that the PCs would accept.
}

fn write_secret(path: &Path, text: &str) -> Result<()> {
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    // On Windows the file inherits the folder's permissions, which the setup
    // guide explains how to check.
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path).with_context(|| format!("cannot write {}", path.display()))?;
    std::io::Write::write_all(&mut file, text.as_bytes())?;
    Ok(())
}
