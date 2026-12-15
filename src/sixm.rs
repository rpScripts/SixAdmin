use crate::{
    App, Code, HeaderMap, IntoResponse, Json, Response, Session, State, authenticated, establish,
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::time::{Duration, Instant};

pub struct Flow {
    cookie: String,
    state: String,
    verifier: String,
    expires: Instant,
}
fn random() -> String {
    format!(
        "{:032x}{:032x}",
        rand::random::<u128>(),
        rand::random::<u128>()
    )
}
pub async fn enabled(State(app): State<App>) -> Json<bool> {
    Json(
        app.users
            .lock()
            .unwrap()
            .values()
            .any(|a| a.sixm_id.is_some()),
    )
}
pub async fn start(State(app): State<App>) -> Response {
    if !enabled(State(app.clone())).await.0 {
        return Code::FORBIDDEN.into_response();
    }
    let flow = Flow {
        cookie: format!("sixm_flow={}", random()),
        state: random(),
        verifier: random(),
        expires: Instant::now() + Duration::from_secs(300),
    };
    let challenge: String = Sha256::digest(flow.verifier.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let url = format!("https://sixm.cc/#sixadmin={}.{}", flow.state, challenge);
    let cookie = format!(
        "{}; Path=/login/sixm; Max-Age=300; HttpOnly; SameSite=Strict",
        flow.cookie
    );
    let mut flows = app.flows.lock().unwrap();
    flows.retain(|f| f.expires > Instant::now());
    if flows.len() >= 64 {
        return Code::TOO_MANY_REQUESTS.into_response();
    }
    flows.push(flow);
    ([("set-cookie", cookie)], Json(url)).into_response()
}
#[derive(Deserialize)]
pub struct Callback {
    state: String,
    code: String,
}
#[derive(Deserialize)]
struct Identity {
    sub: String,
}
fn consume(flows: &mut Vec<Flow>, headers: &HeaderMap, state: &str) -> Option<Flow> {
    let index = flows.iter().position(|f| {
        f.expires > Instant::now() && f.state == state && authenticated(headers, &f.cookie)
    })?;
    Some(flows.swap_remove(index))
}
async fn exchange(code: String, verifier: String) -> Result<Identity, reqwest::Error> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()?
        .post("https://sixm.cc/api/account/sixadmin/exchange")
        .json(&serde_json::json!({"code":code,"verifier":verifier}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await
}
pub async fn finish(
    State(app): State<App>,
    headers: HeaderMap,
    Json(cb): Json<Callback>,
) -> Response {
    let Some(flow) = consume(&mut app.flows.lock().unwrap(), &headers, &cb.state) else {
        return Code::UNAUTHORIZED.into_response();
    };
    let Ok(identity) = exchange(cb.code, flow.verifier).await else {
        return Code::UNAUTHORIZED.into_response();
    };
    let users = app.users.lock().unwrap();
    let Some((name, user)) = users
        .iter()
        .find(|(_, a)| a.sixm_id.as_ref() == Some(&identity.sub))
    else {
        return Code::FORBIDDEN.into_response();
    };
    establish(&app, Session::new(name.clone(), user.role))
}

#[test]
fn one_browser_one_use() {
    let mut flows = vec![Flow {
        state: "s".into(),
        cookie: "sixm_flow=test".into(),
        verifier: random(),
        expires: Instant::now() + Duration::from_secs(60),
    }];
    let mut h = HeaderMap::new();
    assert!(consume(&mut flows, &h, "s").is_none());
    h.insert("cookie", "sixm_flow=test".parse().unwrap());
    assert!(consume(&mut flows, &h, "wrong").is_none());
    assert!(consume(&mut flows, &h, "s").is_some());
    assert!(consume(&mut flows, &h, "s").is_none());
}
#[test]
fn explicit_unique_team_mapping() {
    let entry =
        serde_json::json!({"role":"viewer","password":"fixture-password","sixm_id":random()});
    let users = serde_json::json!({"a":entry,"b":entry});
    assert!(crate::access::team(random(), &users.to_string()).is_err());
    assert!(crate::access::temporary("a", &entry.to_string()).is_err());
}
