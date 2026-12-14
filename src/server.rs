use crate::operations;
use crate::{Job, state::*};
use rusqlite::{Connection, params};
use std::{
    io,
    path::PathBuf,
    process::Stdio,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use sysinfo::{Pid, ProcessesToUpdate, System};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWriteExt, BufReader},
    process::{Child, Command},
    sync::{mpsc, watch},
};

pub struct Manager {
    exe: PathBuf,
    db: Connection,
    s: Snapshot,
    child: Option<Child>,
    sys: System,
    lines: mpsc::Receiver<String>,
    started: Instant,
    stop_at: Option<Instant>,
    relaunch: bool,
    backup_on_exit: bool,
    backup_countdown: bool,
    failures: u8,
    retry: Option<Instant>,
    last_sample: u64,
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn pipe(stream: impl AsyncRead + Unpin + Send + 'static, tx: mpsc::Sender<String>) {
    tokio::spawn(async move {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            if tx.send(line).await.is_err() {
                break;
            }
        }
    });
}
impl Manager {
    pub fn new(exe: PathBuf) -> Result<Self, Box<dyn std::error::Error>> {
        let db = Connection::open(exe.parent().unwrap().join("sixadmin.sqlite3"))?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS profiles (key TEXT PRIMARY KEY, name TEXT NOT NULL, seconds INTEGER NOT NULL, last INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '')")?;
        let mut m = Self {
            exe,
            db,
            s: Snapshot {
                status: "Stopped",
                ..Default::default()
            },
            child: None,
            sys: System::new(),
            lines: mpsc::channel(1).1,
            started: Instant::now(),
            stop_at: None,
            relaunch: false,
            backup_on_exit: false,
            backup_countdown: false,
            failures: 0,
            retry: None,
            last_sample: 0,
        };
        operations::init(&m.db, &mut m.s, now())?;
        crate::preferences::init(&m.db, &mut m.s, now())?;
        m.settings();
        m.s.backups = crate::backup::list(m.exe.parent().unwrap())?;
        m.history()?;
        Ok(m)
    }
    fn settings(&mut self) {
        let file = self.exe.parent().unwrap().join("server.toml");
        let cfg = std::fs::read_to_string(file)
            .unwrap_or_default()
            .parse::<toml::Table>()
            .unwrap_or_default();
        self.s.name = cfg
            .get("list")
            .and_then(|v| v.get("name"))
            .and_then(|v| v.as_str())
            .unwrap_or("SixM Server")
            .into();
        self.s.slots = cfg.get("max_players").and_then(|v| v.as_integer());
    }
    fn history(&mut self) -> rusqlite::Result<()> {
        self.s.history = self
            .db
            .prepare(
                "SELECT key,name,seconds,last,note FROM profiles ORDER BY last DESC LIMIT 200",
            )?
            .query_map([], |r| {
                Ok(Profile {
                    key: r.get(0)?,
                    name: r.get(1)?,
                    seconds: r.get(2)?,
                    last: r.get(3)?,
                    note: r.get(4)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(())
    }
    fn sample(&mut self, t: u64) -> rusqlite::Result<()> {
        let elapsed = t.saturating_sub(self.last_sample).min(2);
        self.last_sample = t;
        self.s
            .activity
            .push_back((t, self.s.players.len(), self.s.cpu, self.s.memory / 1048576));
        while self.s.activity.front().is_some_and(|(at, ..)| at + 300 < t) {
            self.s.activity.pop_front();
        }
        if self.s.players.is_empty() {
            return Ok(());
        }
        let tx = self.db.transaction()?;
        for p in &self.s.players {
            tx.execute("INSERT INTO profiles(key,name,seconds,last) VALUES(?,?,?,?) ON CONFLICT(key) DO UPDATE SET name=excluded.name,seconds=seconds+excluded.seconds,last=excluded.last",params![p.key,p.name,elapsed as i64,t as i64])?;
        }
        tx.commit()?;
        self.history()
    }
    fn start(&mut self) -> io::Result<()> {
        crate::backup::ready(self.exe.parent().unwrap())?;
        self.settings();
        self.retry = None;
        let mut cmd = Command::new(&self.exe);
        cmd.current_dir(self.exe.parent().unwrap())
            .env_remove("SIXADMIN_PASSWORD")
            .env_remove("SIXADMIN_TEAM")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        #[cfg(unix)]
        cmd.process_group(0);
        #[cfg(windows)]
        {
            // Shells can pass an inherited ignore-Ctrl+C flag to this process.
            // Clear it before starting SixM so its own handler receives the event.
            use windows_sys::Win32::System::{
                Console::SetConsoleCtrlHandler, Threading::CREATE_NEW_CONSOLE,
            };
            if unsafe { SetConsoleCtrlHandler(None, 0) } == 0 {
                return Err(io::Error::last_os_error());
            }
            cmd.creation_flags(CREATE_NEW_CONSOLE);
        }
        let mut child = cmd.spawn()?;
        let (tx, rx) = mpsc::channel(512);
        pipe(child.stdout.take().unwrap(), tx.clone());
        pipe(child.stderr.take().unwrap(), tx);
        self.lines = rx;
        self.started = Instant::now();
        self.child = Some(child);
        self.s.status = "Starting";
        self.s.log("Starting SixM…");
        Ok(())
    }
    fn stop(&mut self, restart: bool) -> io::Result<()> {
        let pid = self
            .child
            .as_ref()
            .and_then(Child::id)
            .ok_or_else(|| io::Error::other("No process"))?;
        signal(pid)?;
        // Unblock the console reader as well. SixM only exits on a stop signal.
        if let Some(child) = self.child.as_mut() {
            drop(child.stdin.take());
        }
        self.relaunch = restart;
        self.stop_at = Some(Instant::now());
        self.s.restart = None;
        self.backup_countdown = false;
        self.s.status = "Stopping";
        self.s.log("Waiting for SixM to shut down…");
        Ok(())
    }
    async fn write(&mut self, line: &str) -> io::Result<()> {
        let input = self
            .child
            .as_mut()
            .and_then(|c| c.stdin.as_mut())
            .ok_or_else(|| io::Error::other("No console"))?;
        tokio::time::timeout(
            Duration::from_secs(2),
            input.write_all(format!("{line}\n").as_bytes()),
        )
        .await??;
        Ok(())
    }
    fn record(&mut self, actor: &str, action: &str, outcome: &str) {
        if let Err(e) = operations::record(&self.db, &mut self.s, now(), actor, action, outcome) {
            self.s.log(&format!("Audit write failed: {e}"))
        }
    }
    async fn action(&mut self, a: Action) -> Result<(), String> {
        let running = self.s.status == "Running";
        match a.kind.as_str() {
            "backup" | "verify" | "restore" => {
                if self.child.is_some() || self.retry.is_some() {
                    return Err("Stop SixM before working with backups.".into());
                }
                let root = self.exe.parent().unwrap().to_owned();
                let result = tokio::task::spawn_blocking(move || {
                    crate::backup::run(&root, &a.kind, &a.value)
                })
                .await
                .map_err(|e| e.to_string())?;
                self.s.backups = match result {
                    Ok(items) => items,
                    Err(e) => {
                        if let Ok(items) = crate::backup::list(self.exe.parent().unwrap()) {
                            self.s.backups = items
                        }
                        return Err(e.to_string());
                    }
                };
                self.settings();
            }

            "appearance" | "backup_schedule" => {
                let cancel = a.kind == "backup_schedule" && self.backup_countdown;
                crate::preferences::save(&self.db, &mut self.s, &a.kind, &a.value, now())?;
                if cancel {
                    self.backup_countdown = false;
                    self.s.restart = None;
                    let _ = self.write("say Backup restart cancelled").await;
                }
            }
            "schedule" => {
                if self.s.backup_time.as_deref() == Some(&a.value) {
                    return Err("Use a different time from the daily backup.".into());
                }
                let time = (!a.value.is_empty()).then_some(a.value);
                let next = time
                    .as_ref()
                    .map(|t| operations::next(t, now()))
                    .transpose()?;
                if let Some(t) = &time {
                    self.db
                        .execute("INSERT OR REPLACE INTO daily VALUES(1,?)", [t])
                } else {
                    self.db.execute("DELETE FROM daily", [])
                }
                .map_err(|e| e.to_string())?;
                if self.s.restart == self.s.next && self.s.restart.is_some() {
                    self.s.restart = None;
                    let _ = self.write("say Server restart cancelled").await;
                }
                self.s.daily = time;
                self.s.next = next;
            }

            "start" if self.child.is_none() => {
                self.failures = 0;
                self.start().map_err(|e| e.to_string())?
            }
            "stop" if self.retry.is_some() => {
                self.retry = None;
                self.s.status = "Stopped";
            }
            "stop" if self.stop_at.is_none() => self.stop(false).map_err(|e| e.to_string())?,
            "restart" if running && self.s.restart.is_none() => {
                let delay = a
                    .value
                    .parse::<u64>()
                    .ok()
                    .filter(|n| *n <= 86400)
                    .ok_or("Invalid delay")?;
                if delay == 0 {
                    self.stop(true).map_err(|e| e.to_string())?
                } else {
                    self.write(&format!("say Server restart in {delay} seconds"))
                        .await
                        .map_err(|e| e.to_string())?;
                    self.s.restart = Some(now() + delay)
                }
            }
            "cancel" if self.s.restart.is_some() => {
                if self.backup_countdown {
                    self.s.backup_next = self.s.backup_next.map(|at| at + 86400);
                    self.backup_countdown = false;
                    self.record("system", "Daily backup", "Cancelled");
                }
                if self.s.restart == self.s.next {
                    self.s.next = self.s.next.map(|at| at + 86400)
                }
                self.s.restart = None;
                self.write("say Server restart cancelled")
                    .await
                    .map_err(|e| e.to_string())?;
            }
            "note" if a.value.chars().count() <= 500 => {
                if self
                    .db
                    .execute(
                        "UPDATE profiles SET note=? WHERE key=?",
                        params![a.value, a.key],
                    )
                    .map_err(|e| e.to_string())?
                    != 1
                {
                    return Err("Unknown profile".into());
                }
                self.history().map_err(|e| e.to_string())?;
            }
            "command" if running => {
                let line = a.value.trim();
                if line == "players" || line == "resources" {
                    let result = if line == "players" {
                        self.s
                            .players
                            .iter()
                            .map(|p| format!("#{} {}", p.id, p.name))
                            .collect::<Vec<_>>()
                    } else {
                        self.s
                            .resources
                            .iter()
                            .map(|r| {
                                format!(
                                    "{} {}",
                                    r.name,
                                    if r.running { "running" } else { "stopped" }
                                )
                            })
                            .collect()
                    };
                    self.s.log(&format!("> {line}"));
                    self.s
                        .log(&format!("{} {line}: {}", result.len(), result.join(", ")));
                    return Ok(());
                }
                if !self.s.validate(line) {
                    return Err("Unsupported command or stale target. Use help to check server commands and see the panel allowlist in the README.".into());
                }
                if let ["kick" | "ban", id, ..] | ["whitelist", "add", id] =
                    line.split_whitespace().collect::<Vec<_>>().as_slice()
                    && !self
                        .s
                        .players
                        .iter()
                        .any(|p| format!("#{}", p.id) == *id && p.key == a.key)
                {
                    return Err("Select the current player from Players.".into());
                }
                self.write(line).await.map_err(|e| e.to_string())?;
                self.s.log(&format!("> {line}"));
                if matches!(
                    line.split_whitespace().next(),
                    Some("stop" | "start" | "restart" | "ensure" | "refresh")
                ) {
                    self.write("resources --json")
                        .await
                        .map_err(|e| e.to_string())?
                }
            }
            _ => return Err("Action unavailable in current state".into()),
        }
        Ok(())
    }
    fn exited(&mut self, success: bool) {
        while let Ok(line) = self.lines.try_recv() {
            self.s.ingest(&line)
        }
        self.child = None;
        let expected = self.stop_at.take().is_some();
        self.s.status = "Stopped";
        self.s.cpu = 0.;
        self.s.memory = 0;
        self.s.uptime = 0;
        self.s.activity.clear();
        self.s.native_players = false;
        self.s.native_resources = false;
        self.s.address.clear();
        self.s.players.clear();
        self.s.resources.clear();
        self.s.pending = None;
        self.s.restart = None;
        self.backup_countdown = false;
        self.s.log("SixM exited.");
        self.record(
            "system",
            "Server exit",
            if expected {
                "Requested"
            } else if success {
                "Exited"
            } else {
                "Crash"
            },
        );
        if self.relaunch {
            self.relaunch = false;
            self.retry = Some(Instant::now())
        } else if !expected && !success {
            self.failures += 1;
            if self.failures <= 3 {
                self.retry = Some(Instant::now() + Duration::from_secs(5));
                self.s.log("Unexpected exit. Retrying in 5s.")
            } else {
                self.s.status = "Failed";
                self.s.log("Recovery paused after three retries.")
            }
        }
        if self.retry.is_some() {
            self.s.status = "Restarting"
        }
    }
    async fn automatic(&mut self) {
        let dir = self.exe.parent().unwrap().to_owned();
        let keep = self.s.backup_keep;
        let result = tokio::task::spawn_blocking(move || crate::backup::automatic(&dir, keep))
            .await
            .map_err(io::Error::other)
            .and_then(|v| v);
        match result {
            Ok(items) => {
                self.s.backups = items;
                self.record("system", "Daily backup", "Verified");
                self.s.log("Daily backup verified.");
            }
            Err(e) => {
                self.s.log(&format!("Daily backup failed: {e}"));
                if let Ok(items) = crate::backup::list(self.exe.parent().unwrap()) {
                    self.s.backups = items
                }
                self.record("system", "Daily backup", "Failed");
            }
        }
    }
    async fn backup_tick(&mut self, t: u64) -> io::Result<()> {
        let Some(at) = self.s.backup_next else {
            return Ok(());
        };
        if t >= at {
            self.s.backup_next = self
                .s
                .backup_time
                .as_deref()
                .and_then(|v| operations::next(v, t).ok());
            if self.backup_countdown {
                self.backup_countdown = false;
                self.s.restart = None;
                if let Err(e) = self.stop(true) {
                    self.record("system", "Daily backup", "Failed");
                    return Err(e);
                }
                self.backup_on_exit = true;
            } else if self.child.is_none() && self.retry.is_none() && self.s.status == "Stopped" {
                self.automatic().await;
            } else {
                self.record("system", "Daily backup", "Skipped");
            }
        } else if at - t <= 60 && self.s.status == "Running" && self.s.restart.is_none() {
            self.write(&format!(
                "say Server restarting for backup in {} seconds",
                at - t
            ))
            .await?;
            self.backup_countdown = true;
            self.s.restart = Some(at);
            self.record("system", "Backup countdown", "Started");
        }
        Ok(())
    }
    async fn tick(&mut self) -> io::Result<()> {
        if self.retry.is_some_and(|at| Instant::now() >= at) {
            self.s.status = "Stopped";
            self.start()?
        }
        let t = now();
        self.backup_tick(t).await?;
        if let Some(at) = self.s.next {
            if at <= t {
                self.s.next = self
                    .s
                    .daily
                    .as_ref()
                    .and_then(|time| operations::next(time, t).ok());
                if self.s.restart != Some(at) {
                    self.record("system", "Daily restart", "Skipped")
                }
            } else if at - t <= 60 && self.s.status == "Running" && self.s.restart.is_none() {
                self.write(&format!("say Server restart in {} seconds", at - t))
                    .await?;
                self.s.restart = Some(at);
                self.record("system", "Daily countdown", "Started");
            }
        }
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };
        if let Some(exit) = child.try_wait()? {
            self.exited(exit.success());
            if std::mem::take(&mut self.backup_on_exit) {
                if exit.success() {
                    self.automatic().await
                } else {
                    self.record("system", "Daily backup: unclean exit", "Skipped")
                }
            }
            return Ok(());
        }
        if let Some(at) = self.stop_at {
            if at.elapsed().as_secs() > 20 {
                self.s.log("Shutdown timed out. Forcing exit.");
                child.kill().await?
            }
            return Ok(());
        }
        let pid = Pid::from_u32(child.id().unwrap());
        self.sys
            .refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        if let Some(p) = self.sys.process(pid) {
            self.s.cpu = p.cpu_usage();
            self.s.memory = p.memory()
        }
        self.s.uptime = self.started.elapsed().as_secs();
        if self.s.uptime > 60 {
            self.failures = 0
        }
        if self.s.status == "Running" {
            if !self.backup_countdown && self.s.restart.is_some_and(|at| at <= now()) {
                self.stop(true)?;
                self.record("system", "Timed restart", "Started");
                return Ok(());
            }
            if self.s.uptime.is_multiple_of(2) || self.s.players.is_empty() {
                self.write("players --json").await?
            }
            if self.s.uptime.is_multiple_of(10) || self.s.resources.is_empty() {
                self.write("resources --json").await?
            }
            if now() >= self.last_sample + 2 {
                self.sample(now()).map_err(io::Error::other)?
            }
        }
        Ok(())
    }
    pub async fn run(mut self, mut rx: mpsc::Receiver<Job>, updates: watch::Sender<String>) {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let shutdown = crate::shutdown();
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                _ = &mut shutdown => break,
                Some(line) = self.lines.recv() => {
                    self.s.ingest(&line);
                    continue;
                }
                Some((session, action, reply)) = rx.recv() => {
                    let summary = operations::describe(&action);
                    let result = self.action(action).await;
                    match &result {
                        Ok(()) => self.record(&session.name, &summary, "Accepted"),
                        Err(_) => self.record(&session.name, "Action rejected", "Rejected"),
                    }
                    let _ = reply.send(result);
                }
                _ = interval.tick() => {
                    if let Err(e) = self.tick().await { self.s.log(&e.to_string()) }
                }
            }
            updates.send_replace(serde_json::to_string(&self.s).unwrap());
        }
        if self.child.is_some() {
            if self.stop_at.is_none() {
                let _ = self.stop(false);
            }
            if let Some(child) = &mut self.child {
                let _ = tokio::time::timeout(Duration::from_secs(20), child.wait()).await;
            }
        }
    }
}
#[cfg(unix)]
fn signal(pid: u32) -> io::Result<()> {
    // Only signal the unreaped child owned by this manager.
    if unsafe { libc::kill(pid as i32, libc::SIGTERM) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}
#[cfg(windows)]
fn signal(pid: u32) -> io::Result<()> {
    let status = std::process::Command::new(std::env::current_exe()?)
        .env_remove("SIXADMIN_PASSWORD")
        .env_remove("SIXADMIN_TEAM")
        .arg(format!("--interrupt={pid}"))
        .status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other("Could not send Ctrl+C"))
    }
}
#[cfg(windows)]
pub fn interrupt(pid: u32) -> io::Result<()> {
    use windows_sys::Win32::System::Console::*;
    // Use a short-lived helper so the supervisor keeps its own console.
    unsafe {
        FreeConsole();
        if AttachConsole(pid) == 0
            || SetConsoleCtrlHandler(None, 1) == 0
            || GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0) == 0
        {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(())
}
