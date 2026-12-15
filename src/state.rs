use regex::Regex;
use serde::{Deserialize, Serialize};
use std::{collections::VecDeque, sync::LazyLock};
#[derive(Deserialize)]
pub struct Action {
    pub kind: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub key: String,
}
#[derive(Default, Serialize)]
pub struct Snapshot {
    pub positions: Vec<crate::field::Position>,
    pub reports: Vec<crate::field::Report>,
    pub build: Option<u64>,
    pub release: crate::extensions::Release,
    pub plan: crate::extensions::Plan,
    pub inventory: std::collections::BTreeMap<String, Option<bool>>,
    pub admins: Vec<String>,
    pub durations: std::collections::BTreeMap<u32, u64>,
    pub chat: VecDeque<(u64, String)>,
    pub update_log: VecDeque<(u64, String)>,
    pub queued: bool,
    pub settings: Option<crate::settings::Settings>,
    pub unconfirmed: bool,
    pub community: crate::community::Community,
    pub temporary: std::collections::BTreeSet<String>,
    pub team: std::collections::BTreeMap<String, crate::access::Role>,
    pub grants: std::collections::BTreeMap<String, Vec<String>>,
    pub host: Host,
    pub fingerprint: Option<String>,
    pub invite: Option<String>,
    pub auto_update: bool,
    pub watchdog: bool,
    pub cleanup: bool,
    pub updating: bool,
    pub companion: bool,
    #[serde(skip)]
    pub polled: bool,
    #[serde(skip)]
    pub roster_at: Option<std::time::Instant>,
    #[serde(skip)]
    pub heartbeat: Option<std::time::Instant>,
    pub appearance: crate::preferences::Appearance,
    pub backup_time: Option<String>,
    pub backup_next: Option<u64>,
    pub backup_keep: usize,
    pub backups: Vec<crate::backup::Backup>,
    pub native_players: bool,
    pub native_resources: bool,
    pub status: &'static str,
    pub name: String,
    pub slots: Option<i64>,
    pub address: String,
    pub cpu: f32,
    pub memory: u64,
    pub uptime: u64,
    pub logs: VecDeque<(u64, String)>,
    pub players: Vec<Player>,
    pub resources: Vec<Resource>,
    pub activity: VecDeque<(u64, usize, f32, u64)>,
    pub daily: Option<String>,
    pub next: Option<u64>,
    pub audit: Vec<(i64, i64, String, String, String)>,
    pub history: Vec<Profile>,
    pub restart: Option<u64>,
    #[serde(skip)]
    pub pending: Option<(usize, Vec<Resource>)>,
    #[serde(skip)]
    pub seq: u64,
}
#[derive(Default, Serialize)]
pub struct Host {
    pub cpu: f32,
    pub ram: u64,
    pub total: u64,
    pub load: f64,
    pub disk: Option<(u64, u64)>,
}
#[derive(Serialize, Debug)]
pub struct Profile {
    pub key: String,
    pub name: String,
    pub seconds: i64,
    pub last: i64,
    pub note: String,
}
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Player {
    pub id: u32,
    pub name: String,
    pub key: String,
}
#[derive(Serialize, Deserialize, Debug)]
pub struct Resource {
    pub name: String,
    pub version: String,
    pub running: bool,
    pub kib: Option<u64>,
}
static ROSTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+) players: ?(.*)$").unwrap());
static PLAYER: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#(\d+) (.+) \(([a-fA-F0-9]{8})\)$").unwrap());
static RESOURCE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^  ([\w.-]+)(?: ([^:]*))?: (running|stopped)(?:, sent to players)?,? ?(?:(\d+) KiB)?",
    )
    .unwrap()
});
static STAMP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d\d:\d\d:\d\d ").unwrap());
static PRIVATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[0-9a-f]{32,}|sixm://\S+|sixm-[a-z0-9]{4}-[a-z0-9]{4}-[a-z0-9]{4}").unwrap()
});

fn roster(line: &str) -> Option<Vec<Player>> {
    let cap = ROSTER.captures(line)?;
    let count: usize = cap[1].parse().ok()?;
    let mut list = Vec::new();
    if !cap[2].is_empty() {
        for part in cap[2].split("), #") {
            let clean = format!("#{})", part.trim_start_matches('#').trim_end_matches(')'));
            let p = PLAYER.captures(&clean)?;
            list.push(Player {
                id: p[1].parse().ok()?,
                name: p[2].into(),
                key: p[3].into(),
            });
        }
    }
    (list.len() == count).then_some(list)
}
impl Snapshot {
    pub fn log(&mut self, line: &str) {
        self.seq += 1;
        if self.logs.len() >= 200 {
            self.logs.pop_front();
        }
        self.logs.push_back((
            self.seq,
            PRIVATE
                .replace_all(line, "[redacted]")
                .chars()
                .take(640)
                .collect(),
        ));
        let row = self.logs.back().unwrap();
        let body = STAMP.replace(&row.1, "");
        if body.starts_with("[chat]") {
            self.chat.push_back(row.clone());
            if self.chat.len() > 200 {
                self.chat.pop_front();
            }
        }
        if self.updating || body.starts_with("[update]") || body.starts_with("SixM update") {
            self.update_log.push_back(row.clone());
            if self.update_log.len() > 100 {
                self.update_log.pop_front();
            }
        }
    }
    pub fn ingest(&mut self, line: &str) {
        let body = STAMP.replace(line, "");
        if let Some((addr, _)) = body
            .strip_prefix("sixm-server on ")
            .and_then(|s| s.split_once(" (UDP/QUIC)"))
        {
            self.address = addr.into();
            if let Some((_, fp)) = body.split_once("certificate sha256 ")
                && crate::community::code(fp).is_some()
            {
                self.fingerprint = Some(fp.into());
                self.invite = None
            }
            self.heartbeat = Some(std::time::Instant::now());
            if self.status == "Starting" {
                self.status = "Running"
            }
        }
        if let Some(reach) = body.strip_prefix("who can join: ") {
            self.invite = if (reach.starts_with("friends ") || reach.starts_with("everyone"))
                && !reach.contains("at your `public` address")
            {
                self.fingerprint.as_deref().and_then(crate::community::code)
            } else {
                None
            }
        }
        if body.starts_with('{')
            && let Ok(json) = serde_json::from_str::<serde_json::Value>(&body)
            && json.get("sixm_status").is_some()
        {
            if json["sixm_status"] != 1 {
                self.log("Unknown status version");
                return;
            }
            if let Some(rows) = json.get("players") {
                if let Ok(players) = serde_json::from_value::<Vec<Player>>(rows.clone())
                    && players
                        .iter()
                        .all(|p| p.key.len() == 8 && p.key.bytes().all(|b| b.is_ascii_hexdigit()))
                {
                    self.heartbeat = Some(std::time::Instant::now());
                    self.roster_at = self.heartbeat;
                    self.polled = true;
                    self.players = players;
                    self.native_players = true;
                } else {
                    self.roster_at = None;
                    self.players.clear();
                    self.native_players = false;
                    self.log("Invalid player status");
                }
            }
            if let Some(rows) = json.get("resources") {
                if let Ok(resources) = serde_json::from_value::<Vec<Resource>>(rows.clone()) {
                    self.heartbeat = Some(std::time::Instant::now());
                    self.resources = resources;
                    self.pending = None;
                    self.native_resources = true;
                } else {
                    self.resources.clear();
                    self.native_resources = false;
                    self.log("Invalid resource status");
                }
            }
            return;
        }
        // Invalidate a departed target before the next polling response arrives.
        if STAMP.is_match(line)
            && let Some((id, rest)) = body.strip_prefix('#').and_then(|v| v.split_once(' '))
            && let Ok(id) = id.parse::<u32>()
            && let Some((name, _)) = rest.rsplit_once(" out: ")
        {
            self.players.retain(|p| p.id != id || p.name != name);
        }
        if ROSTER.is_match(&body) {
            self.native_players = false;
            if let Some(players) = roster(&body) {
                self.heartbeat = Some(std::time::Instant::now());
                self.roster_at = self.heartbeat;
                self.polled = true;
                self.players = players;
            } else {
                self.roster_at = None;
                self.players.clear();
                self.log("Could not read the SixM roster.")
            }
            return;
        }
        if let Some(n) = body
            .split_once(" resources in ")
            .and_then(|(v, _)| v.parse::<usize>().ok())
        {
            self.native_resources = false;
            self.heartbeat = Some(std::time::Instant::now());
            self.pending = Some((n, vec![]));
            if n == 0 {
                self.resources.clear();
                self.pending = None
            }
            return;
        }
        if let Some((n, rows)) = &mut self.pending
            && let Some(c) = RESOURCE.captures(line)
        {
            rows.push(Resource {
                name: c[1].into(),
                version: c.get(2).map_or("", |x| x.as_str()).into(),
                running: &c[3] == "running",
                kib: c.get(4).and_then(|v| v.as_str().parse().ok()),
            });
            if rows.len() == *n {
                self.resources = std::mem::take(rows);
                self.pending = None
            }
            return;
        }
        self.log(line);
    }
    pub fn validate(&self, line: &str) -> bool {
        if line.chars().any(char::is_control) || line.len() > 512 {
            return false;
        }
        let parts: Vec<_> = line.split_whitespace().collect();
        let number = |s: &str| s.parse::<u32>().is_ok_and(|n| n > 0);
        let online = |s: &str| {
            s.strip_prefix('#')
                .is_some_and(|id| self.players.iter().any(|p| p.id.to_string() == id))
        };
        match parts.as_slice() {
            [
                "help" | "rules" | "world" | "who" | "check" | "refresh" | "admin" | "bans"
                | "whitelist",
            ] => true,
            ["start" | "stop" | "restart" | "ensure", name] => {
                self.resources.iter().any(|r| r.name == *name)
                    && !matches!(*name, "now" | "cancel")
                    && !name
                        .trim_end_matches('m')
                        .chars()
                        .all(|c| c.is_ascii_digit())
            }
            ["kick" | "ban", id, reason @ ..] => {
                online(id) && reason.join(" ").chars().count() <= 160
            }
            ["announce" | "say", _, ..] => line
                .split_once(' ')
                .is_some_and(|(_, v)| v.chars().count() <= 160),
            ["unban" | "bans", id] => number(id),
            ["whitelist", "on" | "off" | "refused"] => true,
            ["whitelist", n] | ["whitelist", "remove", n] => number(n),
            ["whitelist", "add", id] => online(id),
            _ => false,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_and_legacy_status() {
        let mut s = Snapshot::default();
        s.ingest(
            r#"12:00:00 {"sixm_status":1,"players":[{"id":7,"key":"abcdef01","name":"a), #2 b"}]}"#,
        );
        assert!(s.native_players);
        assert_eq!(s.players[0].name, "a), #2 b");
        s.ingest(r#"12:00:00 {"sixm_status":1,"resources":[{"name":"chat","version":"","running":false,"kib":null}]}"#);
        assert!(s.native_resources);
        assert!(!s.resources[0].running);
        s.ingest("12:00:01 0 players: ");
        assert!(!s.native_players);
        assert!(s.players.is_empty());
    }
    #[test]
    fn invites_follow_reach() {
        let mut s = Snapshot::default();
        s.ingest(&format!(
            "12:00:00 sixm-server on localhost (UDP/QUIC); certificate sha256 {}",
            "0".repeat(64)
        ));
        assert!(!s.polled && s.invite.is_none());
        s.ingest("12:00:01 who can join: friends (private: not on the public server list)");
        assert_eq!(s.invite.as_deref(), Some("sixm-0000-0000-0000"));
        s.ingest("12:00:02 who can join: everyone, at your `public` address.");
        assert!(s.invite.is_none());
        s.ingest("12:00:03 0 players: ");
        assert!(s.polled);
    }
    #[test]
    fn disconnect_invalidates_target() {
        let mut s = Snapshot::default();
        s.ingest("12:00:00 1 players: #1 Nova (abcd1234)");
        s.ingest("12:00:01 #1 Other out: closed");
        assert!(s.validate("kick #1"));
        s.ingest("12:00:02 #1 Nova out: closed");
        assert!(!s.validate("whitelist add #1"));
    }
    #[test]
    fn parse_players() {
        let p = roster("2 players: #1 Nova, II (12ab34cd), #9 Max (abcdef01)").unwrap();
        assert_eq!(p[0].name, "Nova, II");
        assert_eq!(p[1].id, 9);
        assert!(roster("0 players: ").unwrap().is_empty());
        assert!(roster("2 players: #1 fake (ffffffff)").is_none());
    }
    #[test]
    fn resources() {
        let mut s = Snapshot::default();
        s.ingest("12:30:45 2 resources in resources");
        s.ingest("  waypoint : running, sent to players, 733 KiB (test)");
        assert!(s.resources.is_empty());
        s.ingest("  chat: stopped");
        assert_eq!(s.resources[0].kib, Some(733));
        assert!(!s.resources[1].running);
        assert!(s.validate("start chat"));
        assert!(!s.validate("restart now"));
    }
    #[test]
    fn commands() {
        let mut s = Snapshot::default();
        s.ingest("12:00:00 1 players: #1 Nova (abcd1234)");
        for line in [
            "restart",
            "db restore x",
            "announce hi\nwho everyone",
            "ban #9",
            "who everyone",
            "admin add #1",
            "stop unknown",
        ] {
            assert!(!s.validate(line))
        }
        assert!(s.validate("kick #1 test"));
        assert!(s.validate("whitelist add #1"));
    }
}
