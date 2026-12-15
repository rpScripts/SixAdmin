use crate::{App, state::Snapshot};
use axum::{Json, extract::State, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub struct Community {
    #[serde(default)]
    links: Vec<(String, String)>,
    enabled: bool,
    brand: String,
    tagline: String,
    website: String,
    discord: String,
    logo: String,
    address: String,
    invite: bool,
    names: bool,
}
impl Community {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let c: Self = serde_json::from_str(raw).map_err(|_| "Invalid community settings")?;
        let upload = c
            .logo
            .strip_prefix("data:image/png;base64,")
            .is_some_and(|s| {
                s.starts_with("iVBORw0KGgo")
                    && s.len() <= 65536
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
            });
        if c.links.len() > 12
            || c.links
                .iter()
                .any(|(l, u)| l.trim().is_empty() || l.len() > 64 || u.is_empty())
            || c.brand.len() > 100
            || c.tagline.len() > 300
            || [&c.website, &c.discord]
                .into_iter()
                .chain((!upload).then_some(&c.logo))
                .chain(c.links.iter().map(|(_, u)| u))
                .any(|url| {
                    !url.is_empty()
                        && (!url.starts_with("https://")
                            || url.len() > 500
                            || url
                                .parse::<axum::http::Uri>()
                                .ok()
                                .and_then(|u| u.host().map(String::from))
                                .is_none())
                })
            || c.address.len() > 260
            || !c
                .address
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b".-:[]".contains(&b))
        {
            return Err("Check lengths, HTTPS links and join address.".into());
        }
        Ok(c)
    }
}
pub fn code(fp: &str) -> Option<String> {
    if fp.len() != 64 || !fp.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let head = u64::from_str_radix(&fp[..16], 16).ok()?;
    let mut result = String::from("sixm");
    for i in 0..12 {
        if i % 4 == 0 {
            result.push('-')
        }
        result.push(
            b"0123456789abcdefghjkmnpqrstvwxyz"[((head >> (59 - 5 * i)) & 31) as usize] as char,
        )
    }
    Some(result)
}
pub fn publish(s: &Snapshot) -> Option<Value> {
    let c = &s.community;
    if !c.enabled {
        return None;
    }
    let live = s.status == "Running";
    let share = c.invite
        && s.invite.is_some()
        && s.settings
            .as_ref()
            .is_some_and(|v| matches!(v.who.as_str(), "friends" | "everyone"));
    Some(json!({
           "build":s.build,"links":c.links,
    "durations":s.players.iter().filter(|_|c.names&&live).map(|p|s.durations.get(&p.id).copied().unwrap_or_default()).collect::<Vec<_>>(),
    "brand":c.brand, "tagline":c.tagline, "website":c.website, "discord":c.discord,
           "logo":c.logo, "address":c.address, "name":s.name,
           "description":s.settings.as_ref().map(|v|&v.description),
           "online":s.players.len(), "status":s.status, "slots":s.slots, "uptime":s.uptime,
           "invite":if share&&live{s.invite.as_deref()}else{None},
           "fingerprint":if live&&(share||!c.address.is_empty()){s.fingerprint.as_deref()}else{None},
           "players":s.players.iter().filter(|_|c.names&&live).map(|p|&p.name).collect::<Vec<_>>()
       }))
}
pub async fn status(State(app): State<App>) -> Result<Json<Value>, StatusCode> {
    app.public
        .borrow()
        .clone()
        .map(Json)
        .ok_or(StatusCode::NOT_FOUND)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_links() {
        let mut c = Community::default();
        c.links.push(("Docs".into(), "javascript:alert(1)".into()));
        assert!(Community::parse(&serde_json::to_string(&c).unwrap()).is_err());
        c.links = vec![("Docs".into(), "https://example.org".into()); 12];
        assert!(Community::parse(&serde_json::to_string(&c).unwrap()).is_ok());
        c.links.push(c.links[0].clone());
        assert!(Community::parse(&serde_json::to_string(&c).unwrap()).is_err());
    }
    #[test]
    fn private_by_default() {
        let mut s = Snapshot {
            status: "Running",
            address: "internal".into(),
            invite: Some("secret".into()),
            fingerprint: Some("hidden".into()),
            ..Default::default()
        };
        s.players.push(crate::state::Player {
            id: 1,
            key: "12345678".into(),
            name: "staff".into(),
        });
        assert!(publish(&s).is_none());
        s.community.enabled = true;
        let v = publish(&s).unwrap();
        assert!(v["invite"].is_null() && v["fingerprint"].is_null());
        assert_eq!(v["online"], 1);
        assert_eq!(v["players"], json!([]));
        assert_eq!(v["address"], "");
        s.community.names = true;
        assert_eq!(publish(&s).unwrap()["players"], json!(["staff"]));
    }
}
