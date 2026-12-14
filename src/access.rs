use crate::state::Action;
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

#[derive(Clone, Copy, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Operator,
    Moderator,
    Viewer,
}

#[derive(Deserialize)]
pub struct Account {
    role: Role,
    password: String,
}
pub type Team = HashMap<String, Account>;

pub fn team(password: String, extra: &str) -> Result<Team, &'static str> {
    let mut users: Team = serde_json::from_str(extra).map_err(|_| "Invalid SIXADMIN_TEAM JSON")?;
    if users.contains_key("operator") || users.contains_key("system") {
        return Err("Reserved account name");
    }
    users.insert(
        "operator".into(),
        Account {
            role: Role::Operator,
            password,
        },
    );
    for (name, user) in &users {
        if name.is_empty()
            || name.len() > 32
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"_-".contains(&c))
        {
            return Err("Use 1–32 letters, digits, underscores or hyphens per username");
        }
        if user.password.trim().len() < 12 {
            return Err("Every password must be at least 12 characters");
        }
    }
    Ok(users)
}
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Login {
    Legacy(String),
    Named { username: String, password: String },
}
impl Login {
    pub fn verify(self, users: &Team) -> Option<Session> {
        let (name, password) = match self {
            Self::Legacy(p) => ("operator".to_string(), p),
            Self::Named { username, password } => (username, password),
        };
        let user = users.get(&name)?;
        if !bool::from(user.password.as_bytes().ct_eq(password.as_bytes())) {
            return None;
        }
        Some(Session {
            name,
            role: user.role,
            expires: Instant::now() + Duration::from_secs(8 * 3600),
            cookie: format!("sixadmin={:032x}", rand::random::<u128>()),
        })
    }
}
#[derive(Clone)]
pub struct Session {
    pub name: String,
    pub role: Role,
    pub cookie: String,
    expires: Instant,
}
impl Session {
    pub fn valid(&self) -> bool {
        Instant::now() < self.expires
    }
    pub fn view(&self, data: String) -> String {
        let Ok(mut s) = serde_json::from_str::<serde_json::Value>(&data) else {
            return String::new();
        };
        s["username"] = self.name.clone().into();
        s["role"] = serde_json::json!(self.role);
        if self.role != Role::Operator {
            s["backup_time"] = serde_json::Value::Null;
            s["backup_next"] = serde_json::Value::Null;
            s["backup_keep"] = 0.into();
            s["backups"] = serde_json::json!([]);
            s["audit"] = serde_json::json!([]);
            s["history"] = serde_json::json!([]);
            s["address"] = "".into();
            if let Some(logs) = s["logs"].as_array_mut() {
                logs.retain(|row| {
                    self.role == Role::Moderator
                        && row[1].as_str().is_some_and(|s| {
                            s.get(9..)
                                .is_some_and(|body| body.starts_with("[moderation] "))
                        })
                });
            }
        }
        if self.role == Role::Viewer {
            s["online"] = serde_json::json!(s["players"].as_array().map_or(0, Vec::len));
            s["players"] = serde_json::json!([]);
        }
        s.to_string()
    }
}
impl Role {
    pub fn permits(self, a: &Action) -> bool {
        match self {
            Self::Operator => true,
            Self::Viewer => false,
            Self::Moderator => {
                a.kind == "command"
                    && matches!(
                        a.value.split_whitespace().next(),
                        Some("kick" | "ban" | "unban" | "bans" | "announce")
                    )
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn permissions() {
        let mut a = Action {
            kind: "command".into(),
            value: "kick #1".into(),
            key: String::new(),
        };
        assert!(Role::Moderator.permits(&a));
        assert!(!Role::Viewer.permits(&a));
        for op in [
            "restart bug",
            "whitelist off",
            "admin",
            "stop chat",
            "say hello",
        ] {
            a.value = op.into();
            assert!(!Role::Moderator.permits(&a))
        }
        a.kind = "schedule".into();
        assert!(!Role::Moderator.permits(&a));
    }
    #[test]
    fn redact() {
        let users = team(
            "temporary-test".into(),
            r#"{"test":{"role":"viewer","password":"temporary-test"}}"#,
        )
        .unwrap();
        let s = Login::Named {
            username: "test".into(),
            password: "temporary-test".into(),
        }
        .verify(&users)
        .unwrap();
        let v=s.view(r#"{"players":["secret"],"logs":[[1,"secret"]],"history":["secret"],"audit":["secret"],"address":"secret"}"#.into());
        assert!(!v.contains("secret"));
        assert!(v.contains("\"online\":1"))
    }
}
