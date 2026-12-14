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
    path::PathBuf,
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
    address: String,
    password: Arc<String>,
    cookie: Arc<Mutex<String>>,
    last_login: Arc<Mutex<Option<Instant>>>,
    events: watch::Receiver<String>,
    tx: mpsc::Sender<Job>,
}
type Job = (state::Action, oneshot::Sender<Result<(), String>>);
async fn guard(State(app): State<App>, req: Request, next: Next) -> Response {
    let h = req.headers();
    if h.get("host").and_then(|x| x.to_str().ok()) != Some(&app.address)
        || h.get("origin")
            .is_some_and(|x| x != format!("http://{}", app.address).as_str())
        || (req.method() == "POST" && !h.contains_key("x-sixadmin"))
    {
        return Code::FORBIDDEN.into_response();
    }
    if req.uri().path().starts_with("/api/") && !authenticated(h, &app.cookie.lock().unwrap()) {
        return Code::UNAUTHORIZED.into_response();
    }
    let mut r = next.run(req).await;
    r.headers_mut()
        .insert("cache-control", "no-store".parse().unwrap());
    r.headers_mut().insert(
        "content-security-policy",
        "default-src 'self'; frame-ancestors 'none'; base-uri 'none'; object-src 'none'"
            .parse()
            .unwrap(),
    );
    r
}
fn new_cookie() -> String {
    format!("sixadmin={:032x}", rand::random::<u128>())
}
fn authenticated(h: &HeaderMap, cookie: &str) -> bool {
    h.get("cookie")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| {
            s.split(';')
                .any(|v| bool::from(cookie.as_bytes().ct_eq(v.trim().as_bytes())))
        })
}
async fn login(State(a): State<App>, Json(p): Json<String>) -> Response {
    let mut last = a.last_login.lock().unwrap();
    if last.is_some_and(|when| when.elapsed() < Duration::from_secs(1)) {
        return Code::TOO_MANY_REQUESTS.into_response();
    }
    *last = Some(Instant::now());
    if !bool::from(a.password.as_bytes().ct_eq(p.as_bytes())) {
        return Code::UNAUTHORIZED.into_response();
    }
    (
        [(
            "set-cookie",
            format!(
                "{}; Path=/api; HttpOnly; SameSite=Strict",
                a.cookie.lock().unwrap()
            ),
        )],
        "ok",
    )
        .into_response()
}
async fn action(State(a): State<App>, Json(cmd): Json<state::Action>) -> Response {
    let (send, recv) = oneshot::channel();
    if a.tx.try_send((cmd, send)).is_err() {
        return Code::SERVICE_UNAVAILABLE.into_response();
    }
    match recv.await {
        Ok(Ok(())) => Code::NO_CONTENT.into_response(),
        Ok(Err(message)) => (Code::BAD_REQUEST, message).into_response(),
        Err(_) => Code::SERVICE_UNAVAILABLE.into_response(),
    }
}
async fn events_handler(State(a): State<App>) -> impl IntoResponse {
    let session = a.cookie.lock().unwrap().clone();
    Sse::new(
        WatchStream::new(a.events)
            .take_while(move |_| *a.cookie.lock().unwrap() == session)
            .map(|s| Ok::<_, Infallible>(Event::default().data(s))),
    )
    .keep_alive(KeepAlive::default())
}
async fn asset(uri: axum::http::Uri) -> Response {
    let path = match uri.path() {
        "/" => "index.html",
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
    let exe = PathBuf::from(
        std::env::args_os()
            .nth(1)
            .ok_or("Usage: sixadmin <path to sixm-server>")?,
    )
    .canonicalize()?;
    if !exe.is_file() || !exe.parent().unwrap().join("server.toml").is_file() {
        return Err(
            "Expected a server executable beside server.toml. Run sixm-server init first.".into(),
        );
    }
    let password = std::env::var("SIXADMIN_PASSWORD").unwrap_or_default();
    if password.trim().len() < 12 {
        return Err("Set SIXADMIN_PASSWORD to at least 12 characters.".into());
    }
    let address = "127.0.0.1:34120".to_string();
    let socket = tokio::net::TcpListener::bind(&address).await?;
    let (tx, rx) = mpsc::channel(16);
    let (updates, events) = watch::channel(String::new());
    let app = App {
        address: address.clone(),
        password: Arc::new(password),
        cookie: Arc::new(Mutex::new(new_cookie())),
        last_login: Default::default(),
        events,
        tx,
    };
    let router = Router::new()
        .route("/login", post(login))
        .route(
            "/api/logout",
            post(|State(a): State<App>| async move {
                *a.cookie.lock().unwrap() = new_cookie();
                (
                    [(
                        "set-cookie",
                        "sixadmin=; Path=/api; Max-Age=0; HttpOnly; SameSite=Strict",
                    )],
                    "ok",
                )
            }),
        )
        .route("/api/events", get(events_handler))
        .route("/api/action", post(action))
        .fallback(asset)
        .layer(middleware::from_fn_with_state(app.clone(), guard))
        .with_state(app);
    let manager = server::Manager::new(exe)?;
    println!("SixAdmin • http://{address}");
    tokio::select! {
        result=axum::serve(socket,router).into_future()=>result?,
        _=manager.run(rx,updates)=>{}
    }
    Ok(())
}
