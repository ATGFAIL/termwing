//! Single-owner OAuth. The authorization code is bound to the exact client,
//! redirect, S256 challenge and resource. No upstream identity tokens exist.
use axum::{
    Form, Json, Router,
    extract::{DefaultBodyLimit, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use rusqlite::{Connection, OptionalExtension, params};
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use url::Url;

const CLAUDE: &str = "https://claude.ai/api/mcp/auth_callback";
const ACCESS: i64 = 1800;
const SESSION: i64 = 30 * 86400;
type Reply = Result<Response, Fault>;
pub struct Fault(&'static str);
const REQUEST: Fault = Fault("invalid_request");
const GRANT: Fault = Fault("invalid_grant");
const SERVER: Fault = Fault("server_error");

impl From<rusqlite::Error> for Fault {
    fn from(_: rusqlite::Error) -> Self {
        SERVER
    }
}
impl IntoResponse for Fault {
    fn into_response(self) -> Response {
        let status = if self.0 == "server_error" {
            StatusCode::INTERNAL_SERVER_ERROR
        } else {
            StatusCode::BAD_REQUEST
        };
        (status, Json(json!({"error":self.0}))).into_response()
    }
}
fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
fn nonce() -> String {
    B64.encode(rand::random::<[u8; 32]>())
}
fn hash(s: &str) -> String {
    B64.encode(Sha256::digest(s.as_bytes()))
}

pub fn open(path: &Path) -> rusqlite::Result<Connection> {
    let db = Connection::open(path)?;
    db.busy_timeout(Duration::from_secs(2))?;
    db.execute_batch("
    CREATE TABLE IF NOT EXISTS owner (id INTEGER PRIMARY KEY CHECK(id=1), proof TEXT, expiry INTEGER);
    CREATE TABLE IF NOT EXISTS flows (id TEXT PRIMARY KEY, client TEXT, redirect TEXT, challenge TEXT, state TEXT, expiry INTEGER, stage TEXT, scope TEXT);
    CREATE TABLE IF NOT EXISTS sessions (family TEXT PRIMARY KEY, client TEXT, access TEXT UNIQUE, exp INTEGER, refresh TEXT UNIQUE, expiry INTEGER, scope TEXT);
    CREATE TABLE IF NOT EXISTS used (token TEXT PRIMARY KEY, family TEXT, expiry INTEGER);
    ")?;
    Ok(db)
}
pub fn pair(db: &Connection) -> rusqlite::Result<String> {
    let secret = nonce();
    db.execute(
        "INSERT OR REPLACE INTO owner VALUES(1,?1,?2)",
        params![hash(&secret), now() + 300],
    )?;
    Ok(secret)
}
pub fn revoke(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("BEGIN IMMEDIATE; DELETE FROM sessions; DELETE FROM used; DELETE FROM owner; DELETE FROM flows; COMMIT;")
}

#[derive(Clone)]
pub struct Auth {
    web: Option<crate::site::Site>,
    db: Arc<Mutex<Connection>>,
    issuer: String,
    host: String,
    resource: String,
}
impl Auth {
    pub fn new(db: Connection, issuer: String) -> Result<Self, &'static str> {
        let parsed = Url::parse(&issuer).map_err(|_| "Invalid origin")?;
        if parsed.origin().ascii_serialization() != issuer
            || !(parsed.scheme() == "https"
                || (parsed.scheme() == "http" && parsed.host_str() == Some("127.0.0.1")))
        {
            return Err(
                "Use an HTTPS origin without a trailing slash, or http://127.0.0.1:PORT for development",
            );
        }
        let host = issuer.split_once("://").unwrap().1.to_owned();
        let resource = format!("{issuer}/mcp");
        Ok(Self {
            web: crate::site::Site::load()
                .map_err(|_| "Check the static assets in TERMWING_WEB_DIR")?,
            db: Arc::new(Mutex::new(db)),
            issuer,
            host,
            resource,
        })
    }
    fn check_resource(&self, resource: Option<&str>) -> Result<(), Fault> {
        if resource.is_some_and(|x| x != self.resource) {
            return Err(Fault("invalid_target"));
        }
        Ok(())
    }
    fn valid(&self, token: &str) -> bool {
        if token.len() != 43 {
            return false;
        }
        self.db
            .lock()
            .unwrap()
            .query_row(
                "SELECT 1 FROM sessions WHERE access=? AND exp>? AND expiry>?",
                params![hash(token), now(), now()],
                |r| r.get::<_, i32>(0),
            )
            .is_ok()
    }
    pub fn routes(self, mcp: Router) -> Router {
        let mcp = mcp.route_layer(middleware::from_fn_with_state(self.clone(), guard));
        Router::new()
            .route("/", get(home))
            .route("/connect", get(connect))
            .route("/ui/v0.2.0/{name}", get(asset))
            .route(
                "/health",
                get(|| async {
                    Json(json!({"name":"termwing","version":env!("CARGO_PKG_VERSION")}))
                }),
            )
            .route("/.well-known/oauth-protected-resource/mcp", get(resource))
            .route("/.well-known/oauth-protected-resource", get(resource))
            .route("/.well-known/oauth-authorization-server", get(metadata))
            .route("/register", post(register))
            .route("/authorize", get(authorize).post(confirm))
            .route("/token", post(token))
            .layer(DefaultBodyLimit::max(16384))
            .with_state(self.clone())
            .merge(mcp)
            .layer(middleware::from_fn_with_state(self, headers))
    }
}

async fn home(State(a): State<Auth>) -> Response {
    if let Some(web) = a.web {
        web.render(None)
    } else {
        Html("<!doctype html><html lang=th><meta charset=utf-8><title>Termwing</title><h1>Termwing</h1><a href=/connect>เชื่อมต่อกับ Claude</a></html>").into_response()
    }
}
async fn connect(State(a): State<Auth>) -> Response {
    Redirect::to(crate::site::connector_url(&a.issuer).as_str()).into_response()
}
async fn asset(
    State(a): State<Auth>,
    axum::extract::Path(name): axum::extract::Path<String>,
) -> Response {
    if let Some(web) = a.web {
        web.asset(&name)
    } else {
        StatusCode::NOT_FOUND.into_response()
    }
}
async fn headers(State(a): State<Auth>, req: Request, next: Next) -> Response {
    let host = req
        .headers()
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    if host != a.host {
        return StatusCode::MISDIRECTED_REQUEST.into_response();
    }
    if let Some(origin) = req.headers().get(header::ORIGIN) {
        if origin != a.issuer.as_str() && origin != "https://claude.ai" {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    let mut r = next.run(req).await;
    let h = r.headers_mut();
    h.entry(header::CACHE_CONTROL)
        .or_insert("no-store, no-transform".parse().unwrap());
    h.insert("referrer-policy", "strict-origin".parse().unwrap());
    h.insert("x-content-type-options", "nosniff".parse().unwrap());
    h.insert("content-security-policy","default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; img-src 'self' data:; style-src 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self' https://claude.ai".parse().unwrap());
    r
}

async fn guard(State(a): State<Auth>, req: Request, next: Next) -> Response {
    if req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| s.split_once(' '))
        .is_some_and(|(scheme, b)| scheme.eq_ignore_ascii_case("bearer") && a.valid(b))
    {
        return next.run(req).await;
    }
    let challenge = format!(
        "Bearer resource_metadata=\"{}/.well-known/oauth-protected-resource/mcp\", scope=\"mcp\"",
        a.issuer
    );
    (
        StatusCode::UNAUTHORIZED,
        [(header::WWW_AUTHENTICATE, challenge)],
        Json(json!({"error":"invalid_token"})),
    )
        .into_response()
}
async fn resource(State(a): State<Auth>) -> Response {
    Json(json!({"resource":a.resource,"authorization_servers":[a.issuer],"bearer_methods_supported":["header"],"scopes_supported":["mcp"]})).into_response()
}
async fn metadata(State(a): State<Auth>) -> Response {
    let url = &a.issuer;
    Json(json!({"issuer":url,"authorization_endpoint":format!("{url}/authorize"),
        "token_endpoint":format!("{url}/token"),"registration_endpoint":format!("{url}/register"),
        "response_types_supported":["code"],"grant_types_supported":["authorization_code","refresh_token"],
        "token_endpoint_auth_methods_supported":["none"],"code_challenge_methods_supported":["S256"],
        "scopes_supported":["mcp","offline_access"]})).into_response()
}
#[derive(Deserialize)]
struct Registration {
    redirect_uris: Vec<String>,
    token_endpoint_auth_method: Option<String>,
}
// This build supports one public client profile. Identical registrations are
// idempotent, so unauthenticated requests cannot grow the client database.
fn client_id(a: &Auth) -> String {
    format!("claude-{}", hash(&a.resource))
}
async fn register(State(a): State<Auth>, Json(r): Json<Registration>) -> Reply {
    if r.redirect_uris != [CLAUDE] {
        return Err(Fault("invalid_redirect_uri"));
    }
    if r.token_endpoint_auth_method
        .as_deref()
        .is_some_and(|x| x != "none")
    {
        return Err(Fault("invalid_client_metadata"));
    }
    Ok((StatusCode::CREATED,Json(json!({"client_id":client_id(&a),"redirect_uris":[CLAUDE],"token_endpoint_auth_method":"none","response_types":["code"],"grant_types":["authorization_code","refresh_token"]}))).into_response())
}
#[derive(Deserialize)]
struct Authorize {
    simple: Option<u8>,
    client_id: String,
    redirect_uri: String,
    response_type: String,
    code_challenge: String,
    code_challenge_method: String,
    state: String,
    resource: Option<String>,
    scope: Option<String>,
}
async fn authorize(State(a): State<Auth>, Query(q): Query<Authorize>) -> Reply {
    a.check_resource(q.resource.as_deref())?;
    if q.client_id != client_id(&a)
        || q.redirect_uri != CLAUDE
        || q.response_type != "code"
        || q.code_challenge_method != "S256"
        || q.state.is_empty()
        || q.state.len() > 2048
        || B64
            .decode(&q.code_challenge)
            .map_or(true, |b| b.len() != 32)
    {
        return Err(REQUEST);
    }
    let scope = q.scope.as_deref().unwrap_or("mcp");
    if !scope.split_ascii_whitespace().any(|s| s == "mcp")
        || !scope
            .split_ascii_whitespace()
            .all(|s| matches!(s, "offline_access" | "mcp"))
    {
        return Err(Fault("invalid_scope"));
    }
    let id = nonce();
    let db = a.db.lock().unwrap();
    db.execute("DELETE FROM flows WHERE expiry<=?", [now()])?;
    if db.query_row("SELECT COUNT(*) FROM flows", [], |r| r.get::<_, i64>(0))? >= 128 {
        return Ok(StatusCode::TOO_MANY_REQUESTS.into_response());
    }
    db.execute(
        "INSERT INTO flows VALUES(?,?,?,?,?,?,'pending',?)",
        params![
            hash(&id),
            q.client_id,
            q.redirect_uri,
            q.code_challenge,
            q.state,
            now() + 300,
            scope
        ],
    )?;
    if let Some(web) = a.web.filter(|_| q.simple != Some(1)) {
        return Ok(web.render(Some(&id)));
    }
    Ok(Html(include_str!("pair.html").replace("{FLOW}", &id)).into_response())
}
#[derive(Deserialize)]
struct Confirm {
    flow: String,
    pairing: String,
}
async fn confirm(State(a): State<Auth>, headers: HeaderMap, Form(f): Form<Confirm>) -> Reply {
    if headers.get(header::ORIGIN).and_then(|h| h.to_str().ok()) != Some(a.issuer.as_str()) {
        return Err(REQUEST);
    }
    let mut db = a.db.lock().unwrap();
    let tx = db.transaction()?;
    let flow = hash(&f.flow);
    let state: String = tx
        .query_row(
            "SELECT state FROM flows WHERE id=? AND stage='pending' AND expiry>?",
            params![flow, now()],
            |r| r.get(0),
        )
        .optional()?
        .ok_or(GRANT)?;
    if tx.execute(
        "DELETE FROM owner WHERE proof=? AND expiry>?",
        params![hash(f.pairing.trim()), now()],
    )? != 1
    {
        return Ok((
            StatusCode::FORBIDDEN,
            "Invalid or expired pairing code. Run termwing pair on the host and try again.",
        )
            .into_response());
    }
    let code = nonce();
    tx.execute(
        "UPDATE flows SET id=?,expiry=?,stage='code' WHERE id=?",
        params![hash(&code), now() + 60, flow],
    )?;
    tx.commit()?;
    let mut url = Url::parse(CLAUDE).unwrap();
    url.query_pairs_mut()
        .append_pair("code", &code)
        .append_pair("state", &state);
    Ok(Redirect::to(url.as_str()).into_response())
}
#[derive(Deserialize)]
struct Token {
    grant_type: String,
    client_id: String,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    resource: Option<String>,
    scope: Option<String>,
}
async fn token(State(a): State<Auth>, Form(q): Form<Token>) -> Reply {
    a.check_resource(q.resource.as_deref())?;
    if q.client_id != client_id(&a) {
        return Err(Fault("invalid_client"));
    }
    let mut db = a.db.lock().unwrap();
    let tx = db.transaction()?;
    let t = now();
    let (family, scope, expire) = match q.grant_type.as_str() {
        "authorization_code" => {
            let code = hash(&q.code.ok_or(REQUEST)?);
            let verifier = q.code_verifier.ok_or(REQUEST)?;
            if !(43..=128).contains(&verifier.len())
                || !verifier
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-._~".contains(&c))
            {
                return Err(GRANT);
            }
            let redirect = q.redirect_uri.ok_or(REQUEST)?;
            let scope:String=tx.query_row("SELECT scope FROM flows WHERE stage='code' AND id=? AND client=? AND redirect=? AND challenge=? AND expiry>?",
                params![code,q.client_id,redirect,hash(&verifier),t],|r|r.get(0)).optional()?.ok_or(GRANT)?;
            tx.execute("DELETE FROM flows WHERE id=?", [code])?;
            (nonce(), scope, t + SESSION)
        }
        "refresh_token" => {
            let refresh = hash(&q.refresh_token.ok_or(REQUEST)?);
            let existing=tx.query_row("SELECT family,scope,expiry FROM sessions WHERE refresh=? AND client=? AND expiry>?",params![refresh,q.client_id,t],
                |r|Ok((r.get::<_,String>(0)?,r.get::<_,String>(1)?,r.get::<_,i64>(2)?))).optional()?;
            let Some((family, scope, expiry)) = existing else {
                let n = tx.execute(
                    "DELETE FROM sessions WHERE family IN (SELECT family FROM used WHERE token=?)",
                    [refresh],
                )?;
                if n > 0 {
                    tx.commit()?
                }
                return Err(GRANT);
            };
            if q.scope.as_deref().is_some_and(|s| s != scope) {
                return Err(Fault("invalid_scope"));
            }
            tx.execute(
                "INSERT INTO used VALUES(?,?,?)",
                params![refresh, family, expiry],
            )?;
            (family, scope, expiry)
        }
        _ => return Err(Fault("unsupported_grant_type")),
    };
    let access = nonce();
    let refresh = nonce();
    let lifetime = ACCESS.min(expire - t);
    tx.execute("DELETE FROM used WHERE expiry<=?", [t])?;
    tx.execute("DELETE FROM sessions WHERE expiry<=?", [t])?;
    tx.execute(
        "INSERT OR REPLACE INTO sessions VALUES(?,?,?,?,?,?,?)",
        params![
            family,
            q.client_id,
            hash(&access),
            t + lifetime,
            hash(&refresh),
            expire,
            scope
        ],
    )?;
    tx.commit()?;
    Ok(Json(json!({"token_type":"Bearer","access_token":access,"refresh_token":refresh,"expires_in":lifetime,"scope":scope})).into_response())
}
