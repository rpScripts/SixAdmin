use crate::{operations::single as next, state::Snapshot};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Appearance {
    accent: String,
    font: String,
    size: u8,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            accent: "#02fdfe".into(),
            font: "system".into(),
            size: 14,
        }
    }
}
impl Appearance {
    fn parse(raw: &str) -> Result<Self, String> {
        let invalid = "Choose a bright hex accent, a supported font and a size from 13 to 17.";
        let a: Self = serde_json::from_str(raw).map_err(|_| invalid)?;
        let hex = a
            .accent
            .strip_prefix('#')
            .filter(|v| v.len() == 6 && v.bytes().all(|c| c.is_ascii_hexdigit()))
            .ok_or(invalid)?;
        let mut luminance = 0.;
        for (i, w) in [0.2126, 0.7152, 0.0722].into_iter().enumerate() {
            let v =
                u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).map_err(|_| invalid)? as f64 / 255.;
            luminance += w * if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
        }
        if luminance < 0.24
            || !matches!(a.font.as_str(), "inter" | "system" | "mono" | "serif")
            || !(13..=17).contains(&a.size)
        {
            return Err(invalid.into());
        }
        Ok(a)
    }
}
pub fn init(db: &Connection, s: &mut Snapshot, now: u64) -> rusqlite::Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS preferences (name TEXT PRIMARY KEY, value TEXT NOT NULL);",
    )?;
    let read = |name: &str| {
        db.query_row("SELECT value FROM preferences WHERE name=?", [name], |r| {
            r.get::<_, String>(0)
        })
        .optional()
    };
    s.appearance = read("appearance")?
        .and_then(|v| Appearance::parse(&v).ok())
        .unwrap_or_default();
    if let Some(raw) = read("backup_schedule")?
        && let Ok((time, keep)) = parse_schedule(&raw)
        && let Ok(at) = next(time, now)
    {
        s.backup_time = Some(time.into());
        s.backup_keep = keep;
        s.backup_next = Some(at);
    }
    Ok(())
}
fn parse_schedule(raw: &str) -> Result<(&str, usize), String> {
    let Some((time, keep)) = raw.split_once('/') else {
        return Err("Expected HH:MM/retention".into());
    };
    let keep = keep
        .parse::<usize>()
        .ok()
        .filter(|n| matches!(n, 0 | 7 | 14 | 30))
        .ok_or("Unsupported retention")?;
    Ok((time, keep))
}
pub fn save(
    db: &Connection,
    s: &mut Snapshot,
    name: &str,
    raw: &str,
    now: u64,
) -> Result<(), String> {
    let write = || {
        db.execute(
            "INSERT OR REPLACE INTO preferences VALUES (?,?)",
            [name, raw],
        )
        .map_err(|e| e.to_string())
    };
    match name {
        "appearance" => {
            let value = Appearance::parse(raw)?;
            write()?;
            s.appearance = value;
        }
        "backup_schedule" => {
            let (time, keep, at) = if raw.is_empty() {
                (None, 0, None)
            } else {
                let (time, keep) = parse_schedule(raw)?;
                if s.daily
                    .as_deref()
                    .is_some_and(|d| d.split(',').any(|v| v == time))
                {
                    return Err("Use a different time from the daily restart.".into());
                }
                (Some(time.into()), keep, Some(next(time, now)?))
            };
            write()?;
            s.backup_time = time;
            s.backup_keep = keep;
            s.backup_next = at;
        }
        _ => return Err("Unknown setting".into()),
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preferences_survive_restart() {
        let db = Connection::open_in_memory().unwrap();
        let mut s = Snapshot::default();
        init(&db, &mut s, 1).unwrap();
        assert_eq!(s.appearance.accent, "#02fdfe");
        assert_eq!(s.appearance.font, "system");
        for bad in ["12:00/1", "24:00/7", "12:00/99999"] {
            assert!(save(&db, &mut s, "backup_schedule", bad, 1).is_err())
        }
        save(&db, &mut s, "backup_schedule", "01:00/7", 1).unwrap();
        let style = r##"{"accent":"#72d3ff","font":"mono","size":15}"##;
        save(&db, &mut s, "appearance", style, 1).unwrap();
        for bad in [
            style.replace("mono", "url(x)"),
            style.replace("72d3ff", "000000"),
            style.replace("15", "99"),
        ] {
            assert!(save(&db, &mut s, "appearance", &bad, 1).is_err())
        }
        let mut loaded = Snapshot::default();
        init(&db, &mut loaded, 3600).unwrap();
        assert_eq!(loaded.backup_next, Some(90000));
        assert_eq!(loaded.backup_keep, 7);
        assert_eq!(loaded.appearance, s.appearance);
        save(&db, &mut s, "backup_schedule", "", 2).unwrap();
        let mut disabled = Snapshot::default();
        init(&db, &mut disabled, 5).unwrap();
        assert_eq!(disabled.backup_next, None);
    }
}
