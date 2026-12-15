use crate::{archive, companion::Event, state::Snapshot};
use rusqlite::{Connection, params};
use serde::Serialize;

#[derive(Serialize)]
pub struct Position {
    id: u32,
    key: String,
    x: f64,
    y: f64,
    z: f64,
    zone: u32,
    #[serde(skip)]
    at: u64,
}

#[derive(Serialize)]
pub struct Report {
    id: i64,
    at: i64,
    key: String,
    name: String,
    text: String,
    owner: String,
    closed: bool,
    events: Vec<(i64, String, String)>,
}
pub fn init(db: &Connection, s: &mut Snapshot) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS reports(id INTEGER PRIMARY KEY, at INTEGER NOT NULL, subject TEXT NOT NULL, name TEXT NOT NULL, body TEXT NOT NULL, owner TEXT DEFAULT '', closed INTEGER DEFAULT 0);
    CREATE INDEX IF NOT EXISTS queue ON reports(closed,id);
    CREATE TABLE IF NOT EXISTS report_events(id INTEGER PRIMARY KEY, report INTEGER NOT NULL, at INTEGER NOT NULL, actor TEXT NOT NULL, body TEXT NOT NULL);
    CREATE INDEX IF NOT EXISTS report_history ON report_events(report,id);")?;
    refresh(db, s)
}
fn refresh(db: &Connection, s: &mut Snapshot) -> rusqlite::Result<()> {
    let mut history = db.prepare(
        "SELECT at,actor,body FROM report_events WHERE report=? ORDER BY id DESC LIMIT 25",
    )?;
    let mut list = db.prepare(
        "SELECT id,at,subject,name,body,owner,closed FROM reports WHERE id IN
        (SELECT id FROM reports WHERE closed=0 ORDER BY id LIMIT 100)
        OR id IN (SELECT id FROM reports WHERE closed=1 ORDER BY id DESC LIMIT 50)
        ORDER BY closed, CASE WHEN closed THEN -id ELSE id END",
    )?;
    s.reports = list
        .query_map([], |r| {
            let id: i64 = r.get(0)?;
            let mut events = history
                .query_map([id], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
                .collect::<Result<Vec<_>, _>>()?;
            events.reverse();
            Ok(Report {
                id,
                at: r.get(1)?,
                key: r.get(2)?,
                name: r.get(3)?,
                text: r.get(4)?,
                owner: r.get(5)?,
                closed: r.get(6)?,
                events,
            })
        })?
        .collect::<Result<_, _>>()?;
    Ok(())
}
pub fn expire(s: &mut Snapshot, t: u64) {
    s.positions.retain(|v| {
        t.saturating_sub(v.at) < 6 && s.players.iter().any(|p| p.id == v.id && p.key == v.key)
    });
}
pub fn receive(db: &Connection, s: &mut Snapshot, event: Event, t: u64) -> rusqlite::Result<()> {
    if let Event::Report {
        text, key, name, ..
    } = &event
    {
        let tx = db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO reports(at,subject,name,body) VALUES(?,?,?,?)",
            params![t as i64, key, name, text],
        )?;
        archive::log(
            &tx,
            t,
            "report",
            key,
            &format!("#{} · {text}", tx.last_insert_rowid()),
        )?;
        tx.commit()?;
        return refresh(db, s);
    }
    let (id, key) = match &event {
        Event::Invalid => return Ok(()),
        Event::Position { id, key, .. }
        | Event::Report { id, key, .. }
        | Event::Death { id, key, .. }
        | Event::Respawn { id, key } => (*id, key),
    };
    let Some(player) = s.players.iter().find(|p| p.id == id && p.key == *key) else {
        return Ok(());
    };
    match event {
        Event::Position {
            id,
            key,
            x,
            y,
            z,
            zone,
        } => {
            s.positions.retain(|v| v.id != id);
            s.positions.push(Position {
                id,
                key,
                x,
                y,
                z,
                zone,
                at: t,
            });
        }
        Event::Report { .. } => unreachable!(),
        Event::Death { killer, .. } => archive::log(
            db,
            t,
            "death",
            key,
            &killer.map_or_else(
                || player.name.clone(),
                |k| format!("{} · killer #{k}", player.name),
            ),
        )?,
        Event::Respawn { .. } => archive::log(db, t, "respawn", key, &player.name)?,
        Event::Invalid => {}
    }
    Ok(())
}
pub fn update(
    db: &Connection,
    s: &mut Snapshot,
    id: i64,
    action: &str,
    actor: &str,
    operator: bool,
    t: u64,
) -> Result<(), String> {
    let r = s
        .reports
        .iter()
        .find(|r| r.id == id)
        .ok_or("Unknown report")?;
    let mut owner = r.owner.as_str();
    let mut closed = r.closed;
    let manage = operator || owner == actor;
    match action {
        "claim" if !closed && owner.is_empty() => owner = actor,
        "release" if !closed && manage && !owner.is_empty() => owner = "",
        "close" if !closed && manage => closed = true,
        "reopen" if closed => {
            closed = false;
            owner = "";
        }
        _ if !closed
            && action.strip_prefix("note ").is_some_and(|n| {
                !n.trim().is_empty() && n.chars().count() <= 240 && !n.chars().any(char::is_control)
            }) => {}
        _ => return Err("Check report assignment, status or note length.".into()),
    }
    let save = || -> rusqlite::Result<()> {
        let tx = db.unchecked_transaction()?;
        tx.execute(
            "UPDATE reports SET owner=?,closed=? WHERE id=?",
            params![owner, closed, id],
        )?;
        tx.execute(
            "INSERT INTO report_events(report,at,actor,body) VALUES(?,?,?,?)",
            params![id, t as i64, actor, action],
        )?;
        tx.commit()
    };
    save()
        .and_then(|_| refresh(db, s))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Player;

    #[test]
    fn report_survives_restart_and_checks_ownership() {
        let db = Connection::open_in_memory().unwrap();
        archive::init(&db).unwrap();
        let mut s = Snapshot::default();
        init(&db, &mut s).unwrap();
        receive(
            &db,
            &mut s,
            Event::Report {
                id: 1,
                key: "abcdef12".into(),
                name: "River".into(),
                text: "Help".into(),
            },
            1,
        )
        .unwrap();
        update(&db, &mut s, 1, "claim", "staff", false, 2).unwrap();
        assert!(update(&db, &mut s, 1, "close", "other", false, 3).is_err());
        assert!(update(&db, &mut s, 1, "note a\nb", "staff", false, 3).is_err());
        update(&db, &mut s, 1, "close", "operator", true, 4).unwrap();
        let mut fresh = Snapshot::default();
        init(&db, &mut fresh).unwrap();
        assert!(fresh.reports[0].closed);
        assert_eq!(fresh.reports[0].events.len(), 2);
        update(&db, &mut fresh, 1, "reopen", "staff", false, 5).unwrap();
        assert!(fresh.reports[0].owner.is_empty());
    }

    #[test]
    fn positions_expire_and_do_not_follow_reused_ids() {
        let db = Connection::open_in_memory().unwrap();
        let mut s = Snapshot::default();
        s.players.push(Player {
            id: 1,
            name: "River".into(),
            key: "abcdef12".into(),
        });
        let position = || Event::Position {
            id: 1,
            key: "abcdef12".into(),
            x: 1.,
            y: 2.,
            z: 3.,
            zone: 4,
        };
        receive(&db, &mut s, position(), 20).unwrap();
        expire(&mut s, 25);
        assert_eq!(s.positions.len(), 1);
        expire(&mut s, 26);
        assert!(s.positions.is_empty());
        receive(&db, &mut s, position(), 27).unwrap();
        s.players[0].key = "abcdef34".into();
        expire(&mut s, 28);
        receive(&db, &mut s, position(), 28).unwrap();
        assert!(s.positions.is_empty());
    }
}
