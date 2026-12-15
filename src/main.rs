mod access;
mod archive;
mod backup;
mod claim;
mod community;
mod companion;
mod extensions;
mod field;
mod settings;
mod setup;
mod sixm;
use access::{Login, Session, Team};
use axum::Extension;
mod operations;
mod preferences;
mod server;
mod state;
use axum::{
    Json, Router,
    body::Body,
    extract::{Request, State},
    http::{HeaderMap, StatusCode as Code},
    middleware::{self, Next},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
    routing::{get, post},
};
use std::{
    convert::Infallible,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tokio::sync::{mpsc, oneshot, watch};
use tokio_stream::{StreamExt, wrappers::WatchStream};

#[derive(rust_embed::RustEmbed)]
#[folder = "dist/"]
struct Assets;
#[derive(Clone)]
struct App {
    public: watch::Receiver<Option<serde_json::Value>>,
    db: std::path::PathBuf,
    address: String,
    users: Arc<Mutex<Team>>,
    sessions: Arc<Mutex<Vec<Session>>>,
    flows: Arc<Mutex<Vec<sixm::Flow>>>,
    last_login: Arc<Mutex<Option<Instant>>>,
    events: watch::Receiver<String>,
    tx: mpsc::Sender<Job>,
}
type Job = (Session, state::Action, oneshot::Sender<Result<(), String>>);
async fn guard(State(app): State<App>, mut req: Request, next: Next) -> Response {
    let h = req.headers();
    if h.get("host").and_then(|x| x.to_str().ok()) != Some(&app.address)
        || h.get("origin")
            .is_some_and(|x| x != format!("http://{}", app.address).as_str())
        || (req.method() == "POST" && !h.contains_key("x-sixadmin"))
    {
        return Code::FORBIDDEN.into_response();
    }
    if req.uri().path().starts_with("/api/") && req.uri().path() != "/api/status" {
        let session = app
            .sessions
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.valid() && authenticated(h, &s.cookie))
            .cloned();
        let Some(session) = session else {
            return Code::UNAUTHORIZED.into_response();
        };
        req.extensions_mut().insert(session);
    }
    let mut r = next.run(req).await;
    r.headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    r.headers_mut().insert(
        "content-security-policy",
        "default-src 'self'; img-src 'self' https: data:; frame-ancestors 'none'; base-uri 'none'; object-src 'none'"
            .parse()
            .unwrap(),
    );
    r
}
fn authenticated(h: &HeaderMap, cookie: &str) -> bool {
    h.get("cookie")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| {
            s.split(';')
                .any(|v| bool::from(cookie.as_bytes().ct_eq(v.trim().as_bytes())))
        })
}
async fn login(State(a): State<App>, Json(p): Json<Login>) -> Response {
    let mut last = a.last_login.lock().unwrap();
    if last.is_some_and(|when| when.elapsed() < Duration::from_secs(1)) {
        return Code::TOO_MANY_REQUESTS.into_response();
    }
    *last = Some(Instant::now());
    let users = a.users.lock().unwrap();
    let Some(session) = p.verify(&users) else {
        return Code::UNAUTHORIZED.into_response();
    };
    establish(&a, session)
}
fn establish(a: &App, session: Session) -> Response {
    let mut sessions = a.sessions.lock().unwrap();
    sessions.retain(Session::valid);
    if sessions.len() >= 64 {
        sessions.remove(0);
    }
    sessions.push(session.clone());
    (
        [(
            "set-cookie",
            format!("{}; Path=/api; HttpOnly; SameSite=Strict", session.cookie),
        )],
        "ok",
    )
        .into_response()
}
async fn action(
    State(a): State<App>,
    Extension(session): Extension<Session>,
    Json(cmd): Json<state::Action>,
) -> Response {
    if !session.role.permits(&cmd) && access::scope(&cmd).is_none() {
        return (Code::FORBIDDEN, "This role cannot perform that action.").into_response();
    }
    let (send, recv) = oneshot::channel();
    if a.tx.try_send((session, cmd, send)).is_err() {
        return Code::SERVICE_UNAVAILABLE.into_response();
    }
    match recv.await {
        Ok(Ok(())) => Code::NO_CONTENT.into_response(),
        Ok(Err(message)) if message == "Permission denied" => {
            (Code::FORBIDDEN, message).into_response()
        }
        Ok(Err(message)) => (Code::BAD_REQUEST, message).into_response(),
        Err(_) => Code::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn events_handler(
    State(a): State<App>,
    Extension(session): Extension<Session>,
) -> impl IntoResponse {
    let cookie = session.cookie.clone();
    Sse::new(
        WatchStream::new(a.events)
            .take_while(move |_| {
                a.sessions
                    .lock()
                    .unwrap()
                    .iter()
                    .any(|s| s.cookie == cookie && s.valid())
            })
            .map(move |s| Ok::<_, Infallible>(Event::default().data(session.view(s)))),
    )
    // The supervisor awaits offline backups without publishing new snapshots.
    .keep_alive(KeepAlive::new().interval(Duration::from_secs(2)))
}
async fn asset(uri: axum::http::Uri) -> Response {
    let path = match uri.path() {
        "/" | "/status" => "index.html",
        v => v.trim_start_matches('/'),
    };
    let Some(file) = Assets::get(path) else {
        return Code::NOT_FOUND.into_response();
    };
    let mime = match path.rsplit('.').next() {
        Some("js") => "text/javascript",
        Some("css") => "text/css",
        Some("svg") => "image/svg+xml",
        Some("woff2") => "font/woff2",
        _ => "text/html",
    };
    ([("content-type", mime)], Body::from(file.data.into_owned())).into_response()
}
async fn shutdown() {
    #[cfg(unix)]
    {
        let mut term =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).unwrap();
        tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
    }
    #[cfg(windows)]
    let _ = tokio::signal::ctrl_c().await;
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    if let Some(pid) = std::env::args()
        .nth(1)
        .and_then(|a| a.strip_prefix("--interrupt=")?.parse::<u32>().ok())
    {
        return Ok(server::interrupt(pid)?);
    }
    let Some((exe, interactive)) = setup::launch()? else {
        return Ok(());
    };
    let exe = exe.canonicalize()?;
    if !exe.is_file() || !exe.parent().unwrap().join("server.toml").is_file() {
        return Err(
            "Expected a server executable beside server.toml. Run sixm-server init first.".into(),
        );
    }
    let password = match std::env::var("SIXADMIN_PASSWORD") {
        Ok(value) => value,
        Err(_) if interactive => setup::password()?,
        Err(_) => String::new(),
    };
    if password.trim().len() < 12 {
        return Err("Set SIXADMIN_PASSWORD to at least 12 characters.".into());
    }
    let address = "127.0.0.1:34120".to_string();
    let bind = if std::env::var("SIXADMIN_CONTAINER").as_deref() == Ok("1") {
        "0.0.0.0:34120"
    } else {
        &address
    };
    let socket = tokio::net::TcpListener::bind(bind).await?;
    let (publish, public) = watch::channel(None);
    let (tx, rx) = mpsc::channel(16);
    let (updates, events) = watch::channel(String::new());
    let app = App {
        public,
        db: exe.parent().unwrap().join("sixadmin.sqlite3"),
        address: address.clone(),
        users: Arc::new(Mutex::new(access::team(
            password,
            &std::env::var("SIXADMIN_TEAM")
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "{}".into()),
        )?)),
        sessions: Default::default(),
        flows: Default::default(),
        last_login: Default::default(),
        events,
        tx,
    };
    let manager = server::Manager::new(exe, &app)?;
    let router = Router::new()
        .route(
            "/health",
            get(|| async {
                Json(serde_json::json!({"ok":true,"version":env!("CARGO_PKG_VERSION")}))
            }),
        )
        .route("/api/status", get(community::status))
        .route("/api/archive", get(archive::read))
        .route("/login", post(login))
        .route("/login/sixm", get(sixm::enabled).post(sixm::start))
        .route("/login/sixm/finish", post(sixm::finish))
        .route(
            "/api/logout",
            post(
                |State(a): State<App>, Extension(session): Extension<Session>| async move {
                    a.sessions
                        .lock()
                        .unwrap()
                        .retain(|s| s.cookie != session.cookie);
                    (
                        [(
                            "set-cookie",
                            "sixadmin=; Path=/api; Max-Age=0; HttpOnly; SameSite=Strict",
                        )],
                        "ok",
                    )
                },
            ),
        )
        .route("/api/events", get(events_handler))
        .route("/api/claim", post(claim::handle))
        .route("/api/action", post(action))
        .fallback(asset)
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app);

    println!("SixAdmin • http://{address}");
    if interactive && std::env::var_os("SIXADMIN_NO_BROWSER").is_none() {
        setup::browser();
    }
    tokio::select! {
        result=axum::serve(socket,router).into_future()=>result?,
        _=manager.run(rx,updates,publish)=>{}
    }
    Ok(())
}

#[tokio::test]
async fn idle_backup_stream_keeps_readers_connected() {
    // A snapshot can outlast the live client's five-second socket timeout.
    let (_updates, events) = watch::channel("{}".to_owned());
    let users = access::team("test fixture".into(), "{}").unwrap();
    let session = Login::Legacy("test fixture".into()).verify(&users).unwrap();
    let app = App {
        public: watch::channel(None).1,
        db: Default::default(),
        address: String::new(),
        users: Arc::new(Mutex::new(users)),
        sessions: Arc::new(Mutex::new(vec![session.clone()])),
        flows: Default::default(),
        last_login: Default::default(),
        events,
        tx: mpsc::channel(1).0,
    };
    let mut stream = events_handler(State(app), Extension(session))
        .await
        .into_response()
        .into_body()
        .into_data_stream();
    let first = stream.next().await.unwrap().unwrap();
    assert!(first.starts_with(b"data: "));
    let heartbeat = tokio::time::timeout(Duration::from_secs(5), stream.next())
        .await
        .expect("reader timed out waiting for an SSE comment")
        .unwrap()
        .unwrap();
    assert!(heartbeat.starts_with(b":"));
}
