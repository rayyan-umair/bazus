// ═══════════════════════════════════════════════════════════════════════
//  bazus · office / server
//  Seven addresses, and a guard at each.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

use std::{
    net::SocketAddr,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard},
};

use anyhow::{ensure, Context, Result};
use axum::{
    extract::{ConnectInfo, FromRequestParts, Path, State},
    http::{
        header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_SECURITY_POLICY, COOKIE, SET_COOKIE},
        request::Parts,
        HeaderName, HeaderValue, StatusCode,
    },
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use axum_server::tls_rustls::RustlsConfig;
use bazus_engine::fleet::{compare, FleetFinding};
use bazus_model::Moment;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tower_http::{limit::RequestBodyLimitLayer, services::ServeDir, set_header::SetResponseHeaderLayer};

use crate::{
    guard::{check_password, Patience, Sessions},
    ledger::Ledger,
    tls, Pc, Report,
};

/// `__Host-` makes the browser insist on https and on this exact server.
const SESSION_COOKIE: &str = "__Host-bazus";
/// A report is a few hundred kilobytes at most.
const LARGEST_REPORT: usize = 4 * 1024 * 1024;

pub struct Options {
    pub folder: PathBuf,
    /// The built interface.
    pub pages: PathBuf,
    pub listen: SocketAddr,
}

struct Office {
    ledger: Mutex<Ledger>,
    sessions: Sessions,
    patience: Patience,
}

impl Office {
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        self.ledger.lock().unwrap_or_else(|e| e.into_inner())
    }
}

type Shared = State<Arc<Office>>;

// ── Problems ───────────────────────────────────────────────────────────

/// What the outside sees when something fails. Details go to the console.
enum Trouble {
    SignIn,
    Slower,
    Missing,
    Forged,
    Inside(anyhow::Error),
}

impl<E: Into<anyhow::Error>> From<E> for Trouble {
    fn from(error: E) -> Self {
        Trouble::Inside(error.into())
    }
}

impl IntoResponse for Trouble {
    fn into_response(self) -> Response {
        let (status, message) = match self {
            Trouble::SignIn => (StatusCode::UNAUTHORIZED, "Sign in first."),
            Trouble::Slower => (StatusCode::TOO_MANY_REQUESTS, "Too many tries. Wait five minutes."),
            Trouble::Missing => (StatusCode::NOT_FOUND, "There is no PC with that name."),
            Trouble::Forged => (StatusCode::FORBIDDEN, "That request did not come from the Bazus page."),
            Trouble::Inside(error) => {
                eprintln!("bazus office: {error:#}");
                (StatusCode::INTERNAL_SERVER_ERROR, "Something went wrong on the server.")
            }
        };
        (status, Json(json!({ "error": message }))).into_response()
    }
}

// ── Proof of who is asking ─────────────────────────────────────────────

/// A handler that takes a `Person` cannot run for anybody who is not signed
/// in. The check is part of the type, so it cannot be forgotten.
struct Person(String);

impl FromRequestParts<Arc<Office>> for Person {
    type Rejection = Trouble;

    async fn from_request_parts(parts: &mut Parts, office: &Arc<Office>) -> Result<Self, Trouble> {
        let session = session_token(parts).and_then(|t| office.sessions.find(&t)).ok_or(Trouble::SignIn)?;
        // Asked every time, so that removing somebody, or giving them a new
        // password, also closes the pages they still have open.
        let password = office.ledger().password_of(&session.person)?;
        (password.as_ref() == Some(&session.password))
            .then_some(Person(session.person))
            .ok_or(Trouble::SignIn)
    }
}

/// Another website can make a browser send a form here, but it cannot add a
/// header of its own. Asking for one keeps forged requests out.
struct FromOurPage;

impl<S: Sync> FromRequestParts<S> for FromOurPage {
    type Rejection = Trouble;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Trouble> {
        parts.headers.contains_key("x-bazus").then_some(FromOurPage).ok_or(Trouble::Forged)
    }
}

fn session_token(parts: &Parts) -> Option<String> {
    parts.headers.get_all(COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).find_map(
        |pair| {
            let (name, value) = pair.trim().split_once('=')?;
            (name == SESSION_COOKIE).then(|| value.to_string())
        },
    )
}

// ── Signing in and out ─────────────────────────────────────────────────

#[derive(Deserialize)]
struct SignIn {
    name: String,
    password: String,
}

async fn sign_in(
    State(office): Shared,
    ConnectInfo(from): ConnectInfo<SocketAddr>,
    _: FromOurPage,
    Json(form): Json<SignIn>,
) -> Result<Response, Trouble> {
    if !office.patience.try_once(from.ip()) {
        return Err(Trouble::Slower);
    }
    let stored = office.ledger().password_of(&form.name)?;
    let name = form.name.clone();
    // Checking a password is slow by design, so it must not hold up the thread
    // that everybody else is waiting for.
    let (right, stored) = tokio::task::spawn_blocking(move || {
        (check_password(&form.password, stored.as_deref()), stored.unwrap_or_default())
    })
    .await?;
    if !right {
        // Only names that exist are written down. People type passwords into
        // the name box, and those must not end up in a log.
        let known = office.ledger().password_of(&name)?.is_some();
        let who = if known { name.as_str() } else { "somebody unknown" };
        office.ledger().note(who, &format!("failed to sign in from {}", from.ip()))?;
        return Err(Trouble::SignIn);
    }
    office.patience.forgive(from.ip());
    office.ledger().note(&name, &format!("signed in from {}", from.ip()))?;
    let token = office.sessions.start(&name, &stored)?;
    let cookie =
        format!("{SESSION_COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=43200");
    Ok(([(SET_COOKIE, cookie)], Json(json!({ "name": name }))).into_response())
}

async fn sign_out(State(office): Shared, _: FromOurPage, parts: Parts) -> Response {
    if let Some(token) = session_token(&parts) {
        office.sessions.end(&token);
    }
    let gone = format!("{SESSION_COOKIE}=; Path=/; Secure; HttpOnly; SameSite=Strict; Max-Age=0");
    ([(SET_COOKIE, gone)], Json(json!({}))).into_response()
}

async fn who_am_i(Person(name): Person) -> Json<serde_json::Value> {
    Json(json!({ "name": name }))
}

// ── Looking ────────────────────────────────────────────────────────────

#[derive(Serialize)]
struct Overview {
    pcs: Vec<Pc>,
    findings: Vec<FleetFinding>,
}

async fn overview(State(office): Shared, _: Person) -> Result<Json<Overview>, Trouble> {
    let (pcs, machines) = office.ledger().everything()?;
    let findings = tokio::task::spawn_blocking(move || compare(&machines)).await?;
    Ok(Json(Overview { pcs, findings }))
}

#[derive(Serialize)]
struct OnePc {
    name: String,
    last_seen: Option<Moment>,
    #[serde(flatten)]
    report: Report,
}

async fn one_pc(State(office): Shared, _: Person, Path(name): Path<String>) -> Result<Json<OnePc>, Trouble> {
    let (last_seen, report) = office.ledger().report_of(&name)?.ok_or(Trouble::Missing)?;
    Ok(Json(OnePc { name, last_seen, report }))
}

// ── Reporting ──────────────────────────────────────────────────────────

async fn report(
    State(office): Shared,
    parts: Parts,
    Json(report): Json<Report>,
) -> Result<StatusCode, Trouble> {
    let header = parts.headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok());
    let token = header.and_then(|v| v.strip_prefix("Bearer ")).ok_or(Trouble::SignIn)?;
    let known = office.ledger().receive(token, &report)?;
    known.then_some(StatusCode::NO_CONTENT).ok_or(Trouble::SignIn)
}

// ── Putting it together ────────────────────────────────────────────────

pub fn router(ledger: Ledger, pages: PathBuf) -> Router {
    let office = Arc::new(Office {
        ledger: Mutex::new(ledger),
        sessions: Sessions::default(),
        patience: Patience::default(),
    });
    let always = |name: &'static str, value: &'static str| {
        SetResponseHeaderLayer::overriding(HeaderName::from_static(name), HeaderValue::from_static(value))
    };
    let api = Router::new()
        .route("/sign-in", post(sign_in))
        .route("/sign-out", post(sign_out))
        .route("/me", get(who_am_i))
        .route("/office", get(overview))
        .route("/pc/{name}", get(one_pc))
        .route("/report", post(report))
        .layer(SetResponseHeaderLayer::overriding(CACHE_CONTROL, HeaderValue::from_static("no-store")))
        .with_state(office);
    Router::new()
        .nest("/api", api)
        .fallback_service(ServeDir::new(pages))
        .layer(RequestBodyLimitLayer::new(LARGEST_REPORT))
        .layer(SetResponseHeaderLayer::overriding(
            CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
                 font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
            ),
        ))
        .layer(always("x-content-type-options", "nosniff"))
        .layer(always("referrer-policy", "no-referrer"))
        .layer(always("strict-transport-security", "max-age=31536000"))
}

/// Runs until the process is stopped.
pub fn serve(options: Options) -> Result<()> {
    let ledger = Ledger::open(&options.folder.join("office.db"))?;
    ensure!(ledger.has_people()?, "Nobody can sign in yet. Run: bazus office add-person NAME");
    if !options.pages.join("index.html").exists() {
        eprintln!(
            "bazus office: no interface in {}. PCs can report, but the page is empty.",
            options.pages.display()
        );
    }
    // Both libraries that could do the encryption are linked in by others, so
    // the choice has to be made out loud.
    // `ring` needs nothing but a C compiler, which keeps building Bazus on
    // Windows easy. Its one drawback is no post-quantum key exchange yet.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let app = router(ledger, options.pages).into_make_service_with_connect_info::<SocketAddr>();
    tokio::runtime::Runtime::new()?.block_on(async {
        let (certificate, key) = (options.folder.join(tls::CERTIFICATE), options.folder.join(tls::KEY));
        let tls = RustlsConfig::from_pem_file(certificate, key)
            .await
            .context("the certificates cannot be read. Run: bazus office init")?;
        println!("Bazus Office is listening on https://{}", options.listen);
        axum_server::bind_rustls(options.listen, tls).serve(app).await?;
        Ok(())
    })
}
