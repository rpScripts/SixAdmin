use crate::state::{Action, Snapshot};
use rusqlite::{Connection, OptionalExtension, params};

pub fn next(time: &str, now: u64) -> Result<u64, String> {
    let times: Vec<_> = time.split(',').collect();
    if times.len() > 12
        || times.iter().collect::<std::collections::HashSet<_>>().len() != times.len()
    {
        return Err("Use up to twelve distinct daily times.".into());
    }
    times
        .into_iter()
        .map(|t| single(t, now))
        .collect::<Result<Vec<_>, _>>()?
        .into_iter()
        .min()
        .ok_or("Missing time".into())
}
pub fn single(time: &str, now: u64) -> Result<u64, String> {
    let invalid = "Enter a daily time as HH:MM UTC.";
    let (h, m) = time.split_once(':').ok_or(invalid)?;
    if h.len() != 2 || m.len() != 2 || !h.bytes().chain(m.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(invalid.into());
    }
    let h = h.parse::<u64>().map_err(|_| invalid)?;
    let m = m.parse::<u64>().map_err(|_| invalid)?;
    if h >= 24 || m >= 60 {
        return Err(invalid.into());
    }
    let today = now / 86400 * 86400 + h * 3600 + m * 60;
    Ok(if today <= now { today + 86400 } else { today })
}

pub fn describe(a: &Action) -> String {
    match a.kind.as_str() {
        "report" => format!("Report #{}", a.key),
        "autostart" | "plan" | "check_update" | "settings_restart" | "world_save"
        | "admin_revoke" | "admin_fluxer" => a.kind.clone(),
        "auto_update" => format!("Automatic SixM updates {}", a.value),
        "cleanup" => format!("Inactive profile cleanup {}", a.value),
        "account_add" | "account_revoke" => format!("{} {}", a.kind, a.key),
        "discord_invite" => "Discord role invitation".into(),
        "permissions" => format!("Permissions for {}", a.key),
        "reach" => format!("Visibility {}", a.value),
        "world" | "settings" | "rollback" | "community" | "companion" | "update"
        | "cancel_update" | "watchdog" => a.kind.clone(),
        "admin_add" | "admin_remove" | "warn" | "message" => {
            format!("{} {}", a.kind, a.key.split(':').next().unwrap_or(""))
        }
        "appearance" => "Dashboard appearance".into(),
        "backup_schedule" if a.value.is_empty() => "Disable daily backup".into(),
        "backup_schedule" => "Configure daily backup".into(),
        "backup" => "Create snapshot".into(),
        "verify" | "restore" => {
            format!("{} {}", a.kind, a.value.chars().take(8).collect::<String>())
        }
        "command" => {
            let mut parts = a.value.split_whitespace();
            let verb = parts.next().unwrap_or_default();
            match verb {
                "kick" | "ban" | "start" | "stop" | "restart" | "ensure" | "unban" => {
                    format!("{} {}", verb, parts.next().unwrap_or_default())
                }
                "whitelist" => a
                    .value
                    .split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" "),
                "announce" | "say" | "check" | "rules" | "admin" | "world" | "help" | "who"
                | "players" | "resources" | "bans" | "refresh" => verb.into(),
                _ => "unsupported command".into(),
            }
        }
        "note" => "Edit player note".into(),
        "restart" => format!("Restart in {}s", a.value),
        "schedule" if a.value.is_empty() => "Disable daily restart".into(),
        "schedule" => format!("Daily restart at {} UTC", a.value),
        "start" => "Start server".into(),
        "stop" => "Stop server".into(),
        "cancel" => "Cancel restart".into(),
        _ => "Unknown action".into(),
    }
}

pub fn init(db: &Connection, s: &mut Snapshot, now: u64) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS operations (id INTEGER PRIMARY KEY, at INTEGER, actor TEXT, action TEXT, outcome TEXT);
 CREATE TABLE IF NOT EXISTS daily (id INTEGER PRIMARY KEY CHECK(id=1), time TEXT NOT NULL);")?;
    s.daily = db
        .query_row("SELECT time FROM daily WHERE id=1", [], |r| r.get(0))
        .optional()?;
    s.next = s.daily.as_deref().and_then(|v| next(v, now).ok());
    refresh(db, s)
}
pub fn record(
    db: &Connection,
    s: &mut Snapshot,
    at: u64,
    actor: &str,
    action: &str,
    outcome: &str,
) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO operations(at,actor,action,outcome) VALUES(?,?,?,?)",
        params![at as i64, actor, action, outcome],
    )?;
    refresh(db, s)
}
fn refresh(db: &Connection, s: &mut Snapshot) -> rusqlite::Result<()> {
    s.audit = db
        .prepare("SELECT id,at,actor,action,outcome FROM operations ORDER BY id DESC LIMIT 100")?
        .query_map([], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })?
        .collect::<Result<_, _>>()?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rollover() {
        assert_eq!(next("00:00,01:00", 0).unwrap(), 3600);
        assert!(next("01:00,01:00", 0).is_err());
        assert_eq!(next("00:00", 86399).unwrap(), 86400);
        assert_eq!(next("08:00", 28800).unwrap(), 115200);
        assert_eq!(next("08:00", 28799).unwrap(), 28800);
        for t in ["24:00", "00:60", "3:15", "+1:00", "12:00:00"] {
            assert!(next(t, 0).is_err())
        }
    }
    #[test]
    fn persistence() {
        let db = Connection::open_in_memory().unwrap();
        let mut s = Snapshot::default();
        init(&db, &mut s, 0).unwrap();
        db.execute("INSERT INTO daily VALUES(1,'01:00')", [])
            .unwrap();
        record(&db, &mut s, 42, "staff", "announce", "Sent").unwrap();
        let mut loaded = Snapshot::default();
        init(&db, &mut loaded, 1).unwrap();
        assert_eq!(loaded.next, Some(3600));
        assert_eq!(loaded.audit, s.audit)
    }
}
