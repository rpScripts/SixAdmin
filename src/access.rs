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
    Bridge,
    Viewer,
}

#[derive(Deserialize)]
pub struct Account {
    pub role: Role,
    password: String,
    pub sixm_id: Option<String>,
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
            sixm_id: None,
        },
    );
    let mut ids = std::collections::HashSet::new();
    for (name, user) in &users {
        if let Some(id) = &user.sixm_id
            && (user.role == Role::Bridge
                || !(32..=128).contains(&id.len())
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_".contains(&c))
                || !ids.insert(id))
        {
            return Err("Invalid or duplicate SixM ID");
        }
        validate(name, user)?;
    }
    Ok(users)
}
fn validate(name: &str, user: &Account) -> Result<(), &'static str> {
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
    Ok(())
}

pub fn temporary(name: &str, raw: &str) -> Result<Account, String> {
    let account: Account = serde_json::from_str(raw).map_err(|_| "Invalid account settings")?;
    if account.sixm_id.is_some()
        || !matches!(account.role, Role::Moderator | Role::Viewer)
        || matches!(name, "operator" | "system" | "bridge")
    {
        return Err("Use a non-reserved name and a moderator or viewer role.".into());
    }
    validate(name, &account)?;
    Ok(account)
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
        Some(Session::new(name, user.role))
    }
}
impl Session {
    pub fn new(name: String, role: Role) -> Self {
        Self {
            name,
            role,
            expires: Instant::now() + Duration::from_secs(8 * 3600),
            cookie: format!("sixadmin={:032x}", rand::random::<u128>()),
        }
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
        s["scopes"] = s["grants"][&self.name].clone();
        if self.role == Role::Bridge {
            return serde_json::json!({"role":"bridge","name":s["name"],"status":s["status"],"players":s["players"],"restart":s["restart"],"slots":s["slots"]}).to_string();
        }
        if self.role != Role::Operator {
            for field in [
                "admins",
                "plan",
                "release",
                "update_log",
                "chat",
                "durations",
                "inventory",
                "community",
                "settings",
                "grants",
                "team",
                "temporary",
                "invite",
                "fingerprint",
                "host",
            ] {
                s.as_object_mut().unwrap().remove(field);
            }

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
            s.as_object_mut().unwrap().remove("reports");
            s.as_object_mut().unwrap().remove("positions");
            s["online"] = serde_json::json!(s["players"].as_array().map_or(0, Vec::len));
            s["players"] = serde_json::json!([]);
        }
        s.to_string()
    }
}
pub const SCOPES: [&str; 4] = ["restart", "resources", "world", "invite"];
pub fn scope(a: &Action) -> Option<&'static str> {
    match a.kind.as_str() {
        "restart" => Some("restart"),
        "world" => Some("world"),
        "command" => match a.value.split_whitespace().collect::<Vec<_>>().as_slice() {
            ["start" | "stop" | "restart" | "ensure", _] => Some("resources"),
            ["whitelist", "add", _] => Some("invite"),
            _ => None,
        },
        _ => None,
    }
}
impl Role {
    pub fn permits(self, a: &Action) -> bool {
        match self {
            Self::Operator => true,
            Self::Viewer => false,
            Self::Bridge => a.kind == "discord_invite" || scope(a) == Some("invite"),
            Self::Moderator => {
                matches!(a.kind.as_str(), "warn" | "message" | "report")
                    || a.kind == "command"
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
        a.kind = "auto_update".into();
        assert!(!Role::Moderator.permits(&a));
        assert!(scope(&a).is_none());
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

#[cfg(test)]
mod service_tests {
    use super::*;
    #[test]
    fn bridge_can_only_invite() {
        let mut action = Action {
            kind: "command".into(),
            key: "12345678".into(),
            value: "whitelist add #1".into(),
        };
        assert!(Role::Bridge.permits(&action));
        for line in [
            "whitelist on",
            "admin add #1",
            "kick #1",
            "whitelist remove 1",
            "whitelist add #1\nrestart",
        ] {
            action.value = line.into();
            assert!(!Role::Bridge.permits(&action))
        }
    }
}
