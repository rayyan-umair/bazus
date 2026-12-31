// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / over the wire
//  A real server, a real certificate, and a few people at the door.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{net::TcpListener, path::Path, time::Duration};

use bazus_model::{ChangeKind, Event, Fact, Level, Record, DAY, HOUR};
use bazus_office::{create_certificates, report_once, serve, Join, Ledger, Options};
use bazus_store::Store;
use serde_json::{json, Value};
use ureq::{
    tls::{Certificate, RootCerts, TlsConfig},
    Agent,
};

const PASSWORD: &str = "one stray camel";

struct TestOffice {
    folder: tempfile::TempDir,
    server: String,
    authority: String,
    tokens: Vec<String>,
}

fn open_office(pcs: &[&str]) -> TestOffice {
    let folder = tempfile::tempdir().unwrap();
    create_certificates(folder.path(), &["localhost".into()]).unwrap();
    let ledger = Ledger::open(&folder.path().join("office.db")).unwrap();
    ledger.set_person("dana", PASSWORD).unwrap();
    let tokens = pcs.iter().map(|pc| ledger.add_pc(pc).unwrap()).collect();
    // Let the system pick a free port, then give it back for the server.
    let listen = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let options = Options { folder: folder.path().into(), pages: folder.path().join("no pages"), listen };
    std::thread::spawn(move || serve(options).unwrap());
    while std::net::TcpStream::connect(listen).is_err() {
        std::thread::sleep(Duration::from_millis(20));
    }
    TestOffice {
        server: format!("https://localhost:{}", listen.port()),
        authority: std::fs::read_to_string(folder.path().join("authority.pem")).unwrap(),
        tokens,
        folder,
    }
}

impl TestOffice {
    fn browser(&self) -> Agent {
        let root = Certificate::from_pem(self.authority.as_bytes()).unwrap();
        Agent::config_builder()
            .tls_config(TlsConfig::builder().root_certs(RootCerts::new_with_certs(&[root])).build())
            .http_status_as_error(false)
            .build()
            .into()
    }

    fn join(&self, pc: usize) -> Join {
        Join {
            server: self.server.clone(),
            token: self.tokens[pc].clone(),
            authority: self.authority.clone(),
        }
    }

    fn sign_in(&self, password: &str) -> (u16, Option<String>) {
        let reply = self
            .browser()
            .post(format!("{}/api/sign-in", self.server))
            .header("x-bazus", "1")
            .send_json(json!({ "name": "dana", "password": password }))
            .unwrap();
        let cookie = reply.headers().get("set-cookie").map(|c| c.to_str().unwrap().to_string());
        (reply.status().as_u16(), cookie)
    }

    fn get(&self, path: &str, cookie: Option<&str>) -> (u16, Value) {
        let mut request = self.browser().get(format!("{}{path}", self.server));
        if let Some(cookie) = cookie {
            request = request.header("cookie", cookie.split(';').next().unwrap());
        }
        let mut reply = request.call().unwrap();
        (reply.status().as_u16(), reply.body_mut().read_json().unwrap_or(Value::Null))
    }
}

/// A PC with a printer driver, and crashes if the driver is the bad one.
fn pc(driver: &str, broken: bool) -> Store {
    let mut store = Store::in_memory().unwrap();
    let hints = vec!["Printer".to_string()];
    let fact =
        Fact { kind: ChangeKind::Driver, subject: "Contoso Laser".into(), value: driver.into(), hints };
    store.replace_facts(&[fact]).unwrap();
    let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_millis() as i64;
    let crash = |n: i64| {
        Record::Event(Event {
            at: now - DAY + n * HOUR,
            source: "Service Control Manager".into(),
            code: 7034,
            channel: "System".into(),
            level: Level::Error,
            message: String::new(),
            fields: [("param1".to_string(), "Print Spooler".to_string())].into(),
        })
    };
    if broken {
        store.append(&[crash(0), crash(1), crash(2)]).unwrap();
    }
    store
}

#[test]
fn nothing_is_visible_without_signing_in() {
    let office = open_office(&["Reception"]);
    for path in ["/api/me", "/api/office", "/api/pc/Reception"] {
        assert_eq!(office.get(path, None).0, 401, "{path}");
        assert_eq!(office.get(path, Some("__Host-bazus=guess")).0, 401, "{path}");
    }
}

#[test]
fn the_office_finds_the_shared_driver() {
    let names = ["B1", "B2", "B3", "B4", "F1", "F2", "F3", "F4", "F5"];
    let office = open_office(&names);
    for (n, name) in names.iter().enumerate() {
        let broken = name.starts_with('B');
        report_once(&office.join(n), &pc(if broken { "3.3.1" } else { "3.2.0" }, broken)).unwrap();
    }
    let (status, cookie) = office.sign_in(PASSWORD);
    assert_eq!(status, 200);
    let cookie = cookie.unwrap();
    for part in ["Secure", "HttpOnly", "SameSite=Strict"] {
        assert!(cookie.contains(part), "{part}");
    }
    let (status, overview) = office.get("/api/office", Some(&cookie));
    assert_eq!(status, 200);
    assert_eq!(overview["pcs"].as_array().unwrap().len(), 9);
    let finding = &overview["findings"][0];
    assert_eq!(finding["confidence"], "likely");
    assert_eq!(finding["shared"]["fact"]["value"], "3.3.1");

    let (_, one) = office.get("/api/pc/B1", Some(&cookie));
    assert_eq!(one["findings"].as_array().unwrap().len(), 1);
    assert_eq!(office.get("/api/pc/Nobody", Some(&cookie)).0, 404);
}

#[test]
fn a_removed_person_is_out_at_once() {
    let office = open_office(&[]);
    let ledger = Ledger::open(&office.folder.path().join("office.db")).unwrap();
    let cookie = office.sign_in(PASSWORD).1.unwrap();
    assert_eq!(office.get("/api/office", Some(&cookie)).0, 200);

    // A new password closes the pages that were opened with the old one.
    ledger.set_person("dana", "another stray camel").unwrap();
    assert_eq!(office.get("/api/office", Some(&cookie)).0, 401);

    let cookie = office.sign_in("another stray camel").1.unwrap();
    assert_eq!(office.get("/api/me", Some(&cookie)).0, 200);
    ledger.remove_person("dana").unwrap();
    assert_eq!(office.get("/api/me", Some(&cookie)).0, 401);
}

#[test]
fn guessing_is_stopped() {
    let office = open_office(&[]);
    for _ in 0..5 {
        assert_eq!(office.sign_in("wrong password").0, 401);
    }
    // Even the right one has to wait now.
    assert_eq!(office.sign_in(PASSWORD).0, 429);
}

#[test]
fn other_websites_cannot_sign_anybody_in() {
    let office = open_office(&[]);
    let reply = office
        .browser()
        .post(format!("{}/api/sign-in", office.server))
        .send_json(json!({ "name": "dana", "password": PASSWORD }))
        .unwrap();
    assert_eq!(reply.status(), 403);
}

#[test]
fn a_pc_with_the_wrong_token_is_refused() {
    let office = open_office(&["Reception"]);
    let mut join = office.join(0);
    join.token = "not the token".into();
    assert!(report_once(&join, &pc("1", false)).is_err());
}

#[test]
fn a_pc_does_not_talk_to_an_impostor() {
    let office = open_office(&["Reception"]);
    let other = open_office(&["Reception"]);
    // The right address, but the certificate of a different authority.
    let join = Join { authority: other.authority.clone(), ..office.join(0) };
    assert!(report_once(&join, &pc("1", false)).is_err());
}

#[test]
fn certificates_are_never_overwritten() {
    let folder = tempfile::tempdir().unwrap();
    let names = ["localhost".to_string()];
    create_certificates(folder.path(), &names).unwrap();
    assert!(create_certificates(Path::new(folder.path()), &names).is_err());
}

/// What the setup window does on the PC that runs the office: create it, serve
/// it, and let the same PC report to itself through `localhost`.
#[test]
fn the_setup_window_path_works_end_to_end() {
    let folder = tempfile::tempdir().unwrap();
    let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let server =
        bazus_office::create_office(folder.path(), &["reception".into()], port, "dana", PASSWORD).unwrap();
    assert_eq!(server.address, format!("https://reception:{port}"));

    let listen = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let options = Options { folder: folder.path().into(), pages: folder.path().join("no pages"), listen };
    std::thread::spawn(move || serve(options).unwrap());
    while std::net::TcpStream::connect(listen).is_err() {
        std::thread::sleep(Duration::from_millis(20));
    }

    // "localhost" went into the certificate even though nobody typed it.
    let me =
        bazus_office::join_for(folder.path(), "Reception", &format!("https://localhost:{port}")).unwrap();
    let home = tempfile::tempdir().unwrap();
    let store = Store::open(&home.path().join("history.db")).unwrap();
    report_once(&me, &store).unwrap();

    let pcs = Ledger::open(&folder.path().join("office.db")).unwrap().everything().unwrap().0;
    assert!(pcs.iter().any(|pc| pc.name == "Reception" && pc.last_seen.is_some()));
}
