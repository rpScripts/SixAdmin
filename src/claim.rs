use crate::{App, Code, Extension, Json, Session, State, access::Role};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

#[derive(Deserialize)]
pub struct Input {
    code: String,
    confirm: Option<String>,
    story: bool,
}
#[derive(Deserialize)]
struct Challenge {
    account: String,
    expires: u64,
    username: String,
}

fn identity(root: &Path, story: bool) -> Option<Ed25519KeyPair> {
    let config = fs::read_to_string(root.join("server.toml"))
        .ok()?
        .parse::<toml::Table>()
        .ok()?;
    if config
        .get("key")
        .is_some_and(|v| v.as_str() != Some("sixm-server.key"))
    {
        return None;
    }
    let path = root.join(if story {
        "sixm-server.story.key"
    } else {
        "sixm-server.key"
    });
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 4096 {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if meta.permissions().mode() & 0o077 != 0 {
            return None;
        }
    }
    Ed25519KeyPair::from_pkcs8(&fs::read(path).ok()?).ok()
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        write!(out, "{b:02x}").unwrap();
    }
    out
}

fn proof(key: &Ed25519KeyPair, code: &str, challenge: &Challenge) -> String {
    let message = format!(
        "sixm.cc/server-claim/v1\n{}\n{}\n{}\n{}",
        hex(key.public_key().as_ref()),
        code,
        challenge.account,
        challenge.expires
    );
    hex(key.sign(message.as_bytes()).as_ref())
}

async fn send(body: Value) -> Result<reqwest::Response, Code> {
    let result = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
        .map_err(|_| Code::BAD_GATEWAY)?
        .post("https://sixm.cc/api/account/claims/panel")
        .json(&body)
        .send()
        .await
        .map_err(|_| Code::BAD_GATEWAY)?;
    if !result.status().is_success() {
        return Err(result.status());
    }
    Ok(result)
}

pub async fn handle(
    State(app): State<App>,
    Extension(session): Extension<Session>,
    Json(input): Json<Input>,
) -> Result<Json<Value>, Code> {
    if session.name != "operator" || session.role != Role::Operator {
        return Err(Code::FORBIDDEN);
    }
    let code = input.code.trim();
    if code.len() != 32 || !code.bytes().all(|c| c.is_ascii_hexdigit()) {
        return Err(Code::BAD_REQUEST);
    }
    let key = identity(app.db.parent().unwrap(), input.story).ok_or(Code::UNPROCESSABLE_ENTITY)?;
    let public = hex(key.public_key().as_ref());
    let challenge: Challenge = send(json!({"code":code,"key":public}))
        .await?
        .json()
        .await
        .map_err(|_| Code::BAD_GATEWAY)?;
    if challenge.account.is_empty()
        || !challenge
            .account
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        return Err(Code::BAD_GATEWAY);
    }
    let Some(account) = input.confirm else {
        return Ok(Json(
            json!({"account":challenge.account,"username":challenge.username}),
        ));
    };
    if account != challenge.account {
        return Err(Code::CONFLICT);
    }
    send(json!({"code":code,"key":public,"signature":proof(&key,code,&challenge)})).await?;
    Ok(Json(json!({"verified":true})))
}

#[test]
fn signed_claim_matches_worker_format() {
    let doc = Ed25519KeyPair::generate_pkcs8(&ring::rand::SystemRandom::new()).unwrap();
    let key = Ed25519KeyPair::from_pkcs8(doc.as_ref()).unwrap();
    let msg = format!(
        "sixm.cc/server-claim/v1\n{}\nabc\nuser\n123",
        hex(key.public_key().as_ref())
    );
    assert_eq!(
        proof(
            &key,
            "abc",
            &Challenge {
                account: "user".into(),
                expires: 123,
                username: "Test".into()
            }
        ),
        hex(key.sign(msg.as_bytes()).as_ref())
    );
}
