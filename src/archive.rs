use crate::{App, Session, access::Role, state::Snapshot};
use axum::{
    Extension, Json,
    extract::{Query, State},
    http::StatusCode,
};
use rusqlite::{Connection, OpenFlags, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub fn init(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS journal(id INTEGER PRIMARY KEY, at INTEGER, kind TEXT, subject TEXT, text TEXT);
 CREATE INDEX IF NOT EXISTS subject_history ON journal(subject,id);
 CREATE TABLE IF NOT EXISTS metrics(at INTEGER PRIMARY KEY, players INTEGER,cpu REAL, mb INTEGER);
 CREATE TABLE IF NOT EXISTS visits(id INTEGER PRIMARY KEY, subject TEXT,name TEXT,started INTEGER,last INTEGER);
 CREATE INDEX IF NOT EXISTS visits_key ON visits(subject,id);")
}
pub fn log(db: &Connection, t: u64, kind: &str, key: &str, text: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO journal(at,kind,subject,text) VALUES(?,?,?,?)",
        params![t as i64, kind, key, text],
    )?;
    Ok(())
}
#[derive(Default)]
pub struct Recorder {
    seq: u64,
    minute: u64,
    online: BTreeMap<(u32, String), i64>,
}
impl Recorder {
    pub fn flush(&mut self, db: &Connection, s: &Snapshot, t: u64) -> rusqlite::Result<()> {
        if self.seq == s.seq {
            return Ok(());
        }
        let tx = db.unchecked_transaction()?;
        for (_, line) in s.logs.iter().filter(|(id, _)| *id > self.seq) {
            let kind = if line.starts_with("> ") {
                "command"
            } else if line.contains("[chat]") {
                "chat"
            } else {
                "console"
            };
            log(&tx, t, kind, "", line)?;
        }
        tx.commit()?;
        self.seq = s.seq;
        Ok(())
    }
    pub fn sample(&mut self, db: &Connection, s: &Snapshot, t: u64) -> rusqlite::Result<()> {
        let tx = db.unchecked_transaction()?;
        let mut current = BTreeMap::new();
        for p in &s.players {
            let k = (p.id, p.key.clone());
            let id = if let Some(id) = self.online.get(&k) {
                tx.execute("UPDATE visits SET last=? WHERE id=?", params![t as i64, id])?;
                *id
            } else {
                log(&tx, t, "join", &p.key, &p.name)?;
                tx.execute(
                    "INSERT INTO visits(subject,name,started,last) VALUES(?,?,?,?)",
                    params![p.key, p.name, t as i64, t as i64],
                )?;
                tx.last_insert_rowid()
            };
            current.insert(k, id);
        }
        for k in self.online.keys().filter(|k| !current.contains_key(*k)) {
            log(&tx, t, "leave", &k.1, &format!("#{}", k.0))?;
        }
        let minute = t / 60;
        if self.minute != minute {
            tx.execute(
                "INSERT OR REPLACE INTO metrics VALUES(?,?,?,?)",
                params![
                    minute as i64 * 60,
                    s.players.len() as i64,
                    s.cpu,
                    s.memory as i64 / 1048576
                ],
            )?;
            tx.execute(
                "DELETE FROM metrics WHERE at < ?",
                [t.saturating_sub(30 * 86400) as i64],
            )?;
            tx.execute("DELETE FROM journal WHERE id <= (SELECT max(id)-50000 FROM journal) AND kind IN ('console','command','chat')",[])?;
        }
        tx.commit()?;
        self.online = current;
        self.minute = minute;
        Ok(())
    }
}
#[derive(Deserialize)]
pub struct Search {
    kind: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    key: String,
    #[serde(default)]
    offset: u32,
}
fn query(db: &Connection, a: Search) -> rusqlite::Result<Value> {
    let rows = match a.kind.as_str() {
        "24h" | "7d" | "30d" => {
            let days = match a.kind.as_str() {
                "24h" => 1,
                "7d" => 7,
                _ => 30,
            };
            let mut statement = db.prepare(
                "SELECT max(at),max(players),round(avg(cpu),1),max(mb)
                 FROM metrics WHERE at>=unixepoch()-? GROUP BY at/? ORDER BY 1",
            )?;
            statement
                .query_map(params![86400 * days, 300 * days], |r| {
                    let t: i64 = r.get(0)?;
                    let players: i64 = r.get(1)?;
                    let cpu: f64 = r.get(2)?;
                    let memory: i64 = r.get(3)?;
                    Ok(json!([t, players, cpu, memory]))
                })?
                .collect::<Result<Vec<_>, _>>()?
        }
        "profiles" => {
            let mut statement=db.prepare(
                "SELECT key,name,last,seconds,note FROM profiles WHERE instr(lower(name||key),lower(?))
                 ORDER BY last DESC,key LIMIT 100 OFFSET ?",
            )?;
            statement
                .query_map(params![a.q, a.offset], |r| {
                    let profile = crate::state::Profile {
                        key: r.get(0)?,
                        name: r.get(1)?,
                        last: r.get(2)?,
                        seconds: r.get(3)?,
                        note: r.get(4)?,
                    };
                    Ok(json!(profile))
                })?
                .collect::<Result<Vec<_>, _>>()?
        }
        "sessions" => {
            let mut statement = db.prepare(
                "SELECT id,started,name,subject,last FROM visits WHERE subject=?
                 ORDER BY id DESC LIMIT 100 OFFSET ?",
            )?;
            statement
                .query_map(params![a.key, a.offset], |r| {
                    let last: i64 = r.get(4)?;
                    entry(r, json!(last))
                })?
                .collect::<Result<Vec<_>, _>>()?
        }
        _ => {
            let mut statement = db.prepare(
                "SELECT id,at,kind,subject,text FROM journal WHERE (?1='' OR kind=?1 OR (?1='timeline' AND subject<>'' AND kind IN ('join','leave','warn','ban','kick','report','death','respawn')))
                 AND (?2='' OR subject=?2) AND instr(lower(text),lower(?3))
                 ORDER BY id DESC LIMIT 100 OFFSET ?4",
            )?;
            statement
                .query_map(params![a.kind, a.key, a.q, a.offset], |r| {
                    let text: String = r.get(4)?;
                    entry(r, json!(text))
                })?
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok(json!(rows))
}
pub async fn read(
    State(app): State<App>,
    Extension(session): Extension<Session>,
    Query(a): Query<Search>,
) -> Result<Json<Value>, StatusCode> {
    if session.role != Role::Operator {
        return Err(StatusCode::FORBIDDEN);
    }
    if a.q.len() > 200 || a.key.len() > 32 {
        return Err(StatusCode::BAD_REQUEST);
    }
    tokio::task::spawn_blocking(move || {
        let db = Connection::open_with_flags(app.db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        query(&db, a)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map(Json)
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

fn entry(r: &rusqlite::Row<'_>, value: Value) -> rusqlite::Result<Value> {
    let id: i64 = r.get(0)?;
    let at: i64 = r.get(1)?;
    let label: String = r.get(2)?;
    let key: String = r.get(3)?;
    Ok(json!([id, at, label, key, value]))
}

/// Only runs offline. Keep annotated and warned profiles, plus a separate rollback copy.
pub fn prune(db: &Connection, root: &std::path::Path, t: u64) -> Result<usize, String> {
    let cutoff = t.saturating_sub(180 * 86400) as i64;
    let eligible = "SELECT key FROM profiles WHERE last<? AND note='' AND NOT EXISTS
    (SELECT 1 FROM journal WHERE subject=profiles.key AND kind='warn')";
    let exists = db
        .query_row(&format!("SELECT EXISTS({eligible})"), [cutoff], |r| {
            r.get::<_, bool>(0)
        })
        .map_err(|e| e.to_string())?;
    if !exists {
        return Ok(0);
    }
    let backup = root.join(format!(
        ".sixadmin-before-cleanup-{}.sqlite3",
        rand::random::<u64>()
    ));
    let path = backup.to_str().ok_or("Unsupported database path")?;
    db.execute("VACUUM INTO ?", [path])
        .map_err(|e| e.to_string())?;
    let safety = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    if safety
        .query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        != "ok"
    {
        return Err("Database backup failed verification".into());
    }
    let clean = || -> rusqlite::Result<usize> {
        let tx = db.unchecked_transaction()?;
        tx.execute(
            &format!("DELETE FROM visits WHERE subject IN ({eligible})"),
            [cutoff],
        )?;
        tx.execute(
            &format!("DELETE FROM journal WHERE subject IN ({eligible})"),
            [cutoff],
        )?;
        let n = tx.execute(
            &format!("DELETE FROM profiles WHERE key IN ({eligible})"),
            [cutoff],
        )?;
        tx.commit()?;
        Ok(n)
    };
    clean().map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cleanup_preserves_warnings_and_notes() {
        let root = std::env::temp_dir().join(format!("prune-{}", rand::random::<u64>()));
        std::fs::create_dir(&root).unwrap();
        let db = Connection::open_in_memory().unwrap();
        init(&db).unwrap();
        db.execute_batch(
            "CREATE TABLE profiles(key TEXT PRIMARY KEY,last INTEGER,note TEXT);
 INSERT INTO profiles VALUES('a',1,''),('b',1,'review'),('c',1,''),('d',20000000,'');",
        )
        .unwrap();
        log(&db, 1, "warn", "a", "record").unwrap();
        assert_eq!(prune(&db, &root, 20000000).unwrap(), 1);
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        assert_eq!(prune(&db, &root, 20000000).unwrap(), 0);
        std::fs::remove_dir_all(root).unwrap()
    }
}
