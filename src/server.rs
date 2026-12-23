use crate::extensions as ext;
use crate::{Job, state::*};
use crate::{access, archive, operations, settings};
use rusqlite::OptionalExtension;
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
    build_task: Option<tokio::task::JoinHandle<Option<u64>>>,
    check_task: Option<tokio::task::JoinHandle<Option<(u64, bool)>>>,
    joined: std::collections::HashMap<(u32, String), u64>,
    staged: Option<settings::Settings>,
    last_run: Option<u64>,
    users: std::sync::Arc<std::sync::Mutex<access::Team>>,
    sessions: std::sync::Arc<std::sync::Mutex<Vec<access::Session>>>,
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
    daily_countdown: bool,
    backup_countdown: bool,
    failures: u8,
    retry: Option<Instant>,
    last_sample: u64,
    recorder: archive::Recorder,
    cleanup_day: Option<u64>,
    warning: Option<(u64, u64)>,
    reload: Option<Instant>,
    update_at: Option<Instant>,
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
    pub fn new(exe: PathBuf, app: &crate::App) -> Result<Self, Box<dyn std::error::Error>> {
        let db = Connection::open(&app.db)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS profiles (key TEXT PRIMARY KEY, name TEXT NOT NULL, seconds INTEGER NOT NULL, last INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '')")?;
        let mut m = Self {
            build_task: Some(tokio::spawn(ext::build(exe.clone()))),
            check_task: None,
            joined: Default::default(),
            staged: None,
            last_run: None,
            users: app.users.clone(),
            sessions: app.sessions.clone(),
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
            daily_countdown: false,
            backup_countdown: false,
            failures: 0,
            retry: None,
            last_sample: 0,
            recorder: Default::default(),
            cleanup_day: None,
            warning: None,
            reload: None,
            update_at: None,
        };
        operations::init(&m.db, &mut m.s, now())?;
        crate::preferences::init(&m.db, &mut m.s, now())?;
        archive::init(&m.db)?;
        crate::field::init(&m.db, &mut m.s)?;
        let pref = |name: &str| {
            m.db.query_row("SELECT value FROM preferences WHERE name=?", [name], |r| {
                r.get::<_, String>(0)
            })
            .optional()
        };
        m.s.community = pref("community")?
            .and_then(|v| crate::community::Community::parse(&v).ok())
            .unwrap_or_default();
        m.s.plan = pref("plan")?
            .and_then(|v| ext::Plan::parse(&v).ok())
            .unwrap_or_default();
        m.last_run = pref("update_day")?.and_then(|s| s.parse().ok());
        m.s.cleanup = pref("cleanup")?.as_deref() == Some("on");
        m.s.auto_update = pref("auto_update")?.as_deref() == Some("on");
        m.s.watchdog = pref("watchdog")?.as_deref() == Some("on");
        for (name, account) in app.users.lock().unwrap().iter() {
            m.s.team.insert(name.clone(), account.role);
            if let Some(raw) = pref(&format!("grants:{name}"))? {
                m.s.grants.insert(name.clone(), serde_json::from_str(&raw)?);
            }
        }
        m.settings();
        m.s.backups = crate::backup::list(m.exe.parent().unwrap())?;
        m.history()?;
        Ok(m)
    }
    fn settings(&mut self) {
        let root = self.exe.parent().unwrap();
        self.s.inventory = ext::inventory(root);
        self.s.admins = ext::admins(root);
        self.s.settings = settings::read(root);
        self.s.name = self
            .s
            .settings
            .as_ref()
            .map(|c| c.name.clone())
            .unwrap_or_else(|| "SixM Server".into());
        self.s.slots = self.s.settings.as_ref().map(|c| c.slots);
        self.s.unconfirmed = settings::pending(root);
        self.s.companion = root.join("resources/sixadmin/resource.toml").is_file();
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
        self.recorder.sample(&self.db, &self.s, t)?;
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
            .env("SIXM_RESTART", "exit")
            .env_remove("SIXM_UPDATE_DIR")
            .env_remove("SIXADMIN_DISCORD_TOKEN")
            .env_remove("SIXADMIN_WEBHOOK")
            .env_remove("SIXADMIN_BRIDGE_PASSWORD")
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
        self.s.heartbeat = Some(self.started);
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
        self.staged = None;
        self.s.queued = false;
        self.relaunch = restart;
        self.stop_at = Some(Instant::now());
        self.s.restart = None;
        self.daily_countdown = false;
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
    fn pref(&self, key: &str, value: &str) -> Result<(), String> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO preferences VALUES(?,?)",
                [key, value],
            )
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn allowed(&self, user: &access::Session, a: &Action) -> bool {
        user.valid()
            && self
                .sessions
                .lock()
                .unwrap()
                .iter()
                .any(|session| session.cookie == user.cookie)
            && (user.role.permits(a)
                || (user.role == access::Role::Moderator
                    && access::scope(a).is_some_and(|scope| {
                        self.s
                            .grants
                            .get(&user.name)
                            .is_some_and(|list| list.iter().any(|v| v == scope))
                    })))
    }
    fn companion(&self) -> bool {
        self.s
            .resources
            .iter()
            .any(|r| r.name == "sixadmin" && r.running)
    }
    async fn begin_update(&mut self) -> io::Result<()> {
        self.write("restart").await?;
        self.s.updating = true;
        self.s.log("SixM update: restart requested");
        self.update_at = Some(Instant::now());
        Ok(())
    }
    fn ingest(&mut self, line: &str) {
        if let Some(event) = crate::companion::parse(line) {
            if let Err(e) = crate::field::receive(&self.db, &mut self.s, event, now()) {
                self.s.log(&format!("Companion event failed: {e}"))
            }
        } else {
            self.s.ingest(line)
        }
    }
    async fn action(&mut self, a: Action, actor: &str, operator: bool) -> Result<(), String> {
        let running = self.s.status == "Running";
        let root = self.exe.parent().unwrap().to_owned();
        let offline = self.child.is_none() && self.retry.is_none();
        if running
            && self.s.unconfirmed
            && !matches!(
                a.kind.as_str(),
                "stop" | "note" | "appearance" | "permissions" | "community"
            )
        {
            return Err("Waiting for the first valid player list.".into());
        }
        if self.s.updating && !matches!(a.kind.as_str(), "stop" | "cancel_update") {
            return Err("An update is in progress.".into());
        }
        match a.kind.as_str() {
            "settings_restart"
                if running
                    && self.s.restart.is_none()
                    && [self.s.next, self.s.backup_next]
                        .into_iter()
                        .flatten()
                        .all(|v| v > now() + 120) =>
            {
                let c = serde_json::from_str(&a.value).map_err(|_| "Invalid settings")?;
                settings::edit(
                    &std::fs::read_to_string(root.join("server.toml"))
                        .map_err(|e| e.to_string())?,
                    &c,
                )?;
                self.write("say Server restart in 30 seconds")
                    .await
                    .map_err(|e| e.to_string())?;
                self.staged = Some(c);
                self.s.queued = true;
                self.s.restart = Some(now() + 30);
            }
            "autostart" if matches!(a.value.as_str(), "on" | "off") && (offline || running) => {
                let enabled = a.value == "on";
                ext::toggle(&root, &a.key, enabled)?;
                self.s.inventory = ext::inventory(&root);
                if running {
                    let verb = if enabled { "start" } else { "stop" };
                    if !self.s.resources.iter().any(|r| r.name == a.key) {
                        self.write("refresh").await.map_err(|e| e.to_string())?;
                    }
                    self.write(&format!("{verb} {}", a.key))
                        .await
                        .map_err(|e| e.to_string())?;
                    self.write("resources --json")
                        .await
                        .map_err(|e| e.to_string())?;
                }
            }
            "admin_revoke"
                if running && self.s.admins.contains(&a.key) && ext::admin_key(&a.key) =>
            {
                self.write(&format!("admin remove {}", a.key))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            "admin_fluxer" if running && a.key.starts_with("fluxer:") && ext::admin_key(&a.key) => {
                self.write(&format!("admin add {}", a.key))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            "check_update" if self.check_task.is_none() && now() >= self.s.release.checked + 15 => {
                self.check_release()
            }
            "plan" => {
                let plan = ext::Plan::parse(&a.value)?;
                self.pref("plan", &a.value)?;
                self.s.plan = plan;
            }
            "settings" if offline => {
                let c = serde_json::from_str(&a.value).map_err(|_| "Invalid settings")?;
                let result = settings::save(&root, c);
                self.settings();
                result?;
            }
            "rollback" if offline && self.s.unconfirmed => {
                settings::finish(&root, true).map_err(|e| e.to_string())?;
                self.settings();
            }
            "restore" if self.s.unconfirmed => return Err("Resolve pending settings first.".into()),
            "companion" if offline => {
                crate::companion::install(&root).map_err(|e| e.to_string())?;
                self.settings();
            }
            "world" | "world_save" if running => {
                let world: settings::World =
                    serde_json::from_str(&a.value).map_err(|_| "Invalid world settings")?;
                let commands = world.commands()?;
                if a.kind == "world_save" {
                    settings::persist(&root, &world, &a.key)?;
                    self.settings();
                }
                for line in commands {
                    self.write(&line).await.map_err(|e| e.to_string())?
                }
                self.write("world").await.map_err(|e| e.to_string())?;
            }
            "reach" if running && settings::reach(&a.value) => {
                self.write(&format!("who {}", a.value))
                    .await
                    .map_err(|e| e.to_string())?;
                self.s.invite = None;
                self.reload = Some(Instant::now());
            }
            "account_add" => {
                let account = access::temporary(&a.key, &a.value)?;
                let mut users = self.users.lock().unwrap();
                if users.contains_key(&a.key) || self.s.temporary.len() >= 32 {
                    return Err("Name in use or temporary account limit reached.".into());
                }
                self.s.team.insert(a.key.clone(), account.role);
                self.s.temporary.insert(a.key.clone());
                users.insert(a.key, account);
            }
            "account_revoke" if self.s.temporary.remove(&a.key) => {
                let mut users = self.users.lock().unwrap();
                users.remove(&a.key);
                self.sessions.lock().unwrap().retain(|s| s.name != a.key);
                self.s.team.remove(&a.key);
                self.s.grants.remove(&a.key);
            }
            "discord_invite" if running => {
                let path = root.join("sixadmin-members.json");
                if path.is_symlink()
                    || a.value.is_empty()
                    || !a.value.bytes().all(|ch| ch.is_ascii_digit())
                {
                    return Err("Invalid member".into());
                }
                let bindings: std::collections::HashMap<String, String> =
                    std::fs::read_to_string(path)
                        .ok()
                        .and_then(|raw| serde_json::from_str(&raw).ok())
                        .ok_or("Member mapping unavailable")?;
                let key = bindings
                    .get(&a.value)
                    .filter(|key| key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()))
                    .ok_or("Member not linked")?;
                self.write(&format!("whitelist add {key} Discord"))
                    .await
                    .map_err(|e| e.to_string())?;
            }
            "permissions" if self.s.team.get(&a.key) == Some(&access::Role::Moderator) => {
                let list: Vec<String> =
                    serde_json::from_str(&a.value).map_err(|_| "Invalid permissions")?;
                if list.len() > access::SCOPES.len()
                    || !list.iter().all(|v| access::SCOPES.contains(&v.as_str()))
                {
                    return Err("Unknown permission".into());
                }
                if !self.s.temporary.contains(&a.key) {
                    self.pref(&format!("grants:{}", a.key), &a.value)?;
                }
                self.s.grants.insert(a.key, list);
            }
            "community" => {
                let c = crate::community::Community::parse(&a.value)?;
                self.pref("community", &a.value)?;
                self.s.community = c;
            }
            "cleanup" if matches!(a.value.as_str(), "on" | "off") => {
                self.pref("cleanup", &a.value)?;
                self.s.cleanup = a.value == "on";
            }
            "auto_update" if matches!(a.value.as_str(), "on" | "off") => {
                self.pref("auto_update", &a.value)?;
                self.s.auto_update = a.value == "on";
            }
            "watchdog" if matches!(a.value.as_str(), "on" | "off") => {
                self.pref("watchdog", &a.value)?;
                self.s.watchdog = a.value == "on";
            }
            "update"
                if running
                    && self.s.restart.is_none()
                    && [self.s.next, self.s.backup_next]
                        .into_iter()
                        .flatten()
                        .all(|t| t > now() + 120) =>
            {
                self.begin_update().await.map_err(|e| e.to_string())?;
            }
            "cancel_update"
                if self.s.updating && !self.s.resources.iter().any(|r| r.name == "cancel") =>
            {
                self.write("restart cancel")
                    .await
                    .map_err(|e| e.to_string())?;
                self.s.updating = false;
                self.s.log("SixM update: cancellation requested");
                self.update_at = None;
            }
            "admin_add" | "admin_remove" | "warn" | "message" if running => {
                let (id, key) = a.key.split_once(':').ok_or("Select a player")?;
                let p = self
                    .s
                    .players
                    .iter()
                    .find(|p| p.id.to_string() == id && p.key == key)
                    .ok_or("Stale target")?;
                if a.kind.starts_with("admin_") {
                    let cmd = if a.kind == "admin_add" {
                        "add"
                    } else {
                        "remove"
                    };
                    self.write(&format!("admin {cmd} #{id}"))
                        .await
                        .map_err(|e| e.to_string())?;
                    self.write("admin").await.map_err(|e| e.to_string())?;
                } else {
                    let message = a.value.trim();
                    if !self.companion() {
                        return Err("Start the SixAdmin companion first.".into());
                    }
                    if message.is_empty()
                        || message.chars().count() > 140
                        || message.chars().any(char::is_control)
                    {
                        return Err("Use a single line of up to 140 characters.".into());
                    }
                    let name = p.name.clone();
                    self.write(&format!("sa_notice {id} {key} {} {message}", a.kind))
                        .await
                        .map_err(|e| e.to_string())?;
                    if a.kind == "warn" {
                        archive::log(
                            &self.db,
                            now(),
                            "warn",
                            key,
                            &format!("{name} · {actor} · {message}"),
                        )
                        .map_err(|e| e.to_string())?
                    }
                }
            }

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
                if a.value
                    .split(',')
                    .any(|v| self.s.backup_time.as_deref() == Some(v))
                {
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
                if self.daily_countdown {
                    self.daily_countdown = false;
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
                self.staged = None;
                self.s.queued = false;
                if self.backup_countdown {
                    self.s.backup_next = self.s.backup_next.map(|at| at + 86400);
                    self.backup_countdown = false;
                    self.record("system", "Daily backup", "Cancelled");
                }
                if self.daily_countdown {
                    self.daily_countdown = false;
                    self.s.next = self
                        .s
                        .daily
                        .as_deref()
                        .and_then(|d| operations::next(d, self.s.next.unwrap()).ok())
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
            "report" => {
                return crate::field::update(
                    &self.db,
                    &mut self.s,
                    a.key.parse().map_err(|_| "Invalid report")?,
                    &a.value,
                    actor,
                    operator,
                    now(),
                );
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
                if let Some(kind @ ("kick" | "ban")) = line.split_whitespace().next()
                    && let Err(e) =
                        archive::log(&self.db, now(), kind, &a.key, &format!("{actor} · {line}"))
                {
                    self.s.log(&format!("Timeline unavailable: {e}"));
                }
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
    fn exited(&mut self, success: bool, upgrade: bool) {
        self.s.updating = false;
        self.update_at = None;
        self.staged = None;
        self.s.queued = false;
        self.joined.clear();
        self.s.durations.clear();
        if upgrade {
            self.build_task = Some(tokio::spawn(ext::build(self.exe.clone())));
        }
        let early = self.s.unconfirmed;
        while let Ok(line) = self.lines.try_recv() {
            self.ingest(&line)
        }
        self.s.fingerprint = None;
        self.s.invite = None;
        self.s.polled = false;
        self.s.roster_at = None;
        self.child = None;
        let expected = self.stop_at.take().is_some();
        if early && !expected && !upgrade {
            match settings::finish(self.exe.parent().unwrap(), true) {
                Ok(()) => {
                    self.settings();
                    self.record("system", "Rollback settings", "Restored");
                    self.relaunch = true;
                }
                Err(e) => {
                    self.s.log(&e.to_string());
                    self.failures = 3;
                }
            }
        }
        if upgrade && !expected && self.failures < 3 {
            self.relaunch = true;
            self.failures = self.failures.saturating_add(1);
        }
        self.s.status = "Stopped";
        self.s.cpu = 0.;
        self.s.memory = 0;
        self.s.uptime = 0;
        self.s.activity.clear();
        self.s.native_players = false;
        self.s.native_resources = false;
        self.s.address.clear();
        self.s.players.clear();
        let _ = self.recorder.sample(&self.db, &self.s, now());
        self.s.resources.clear();
        self.s.pending = None;
        self.s.restart = None;
        self.daily_countdown = false;
        self.backup_countdown = false;
        self.s.log("SixM exited.");
        self.record(
            "system",
            "Server exit",
            if upgrade {
                "Update restart"
            } else if expected {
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
            self.failures = self.failures.saturating_add(1);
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
    fn check_release(&mut self) {
        self.s.release.checking = true;
        self.check_task = Some(tokio::spawn(ext::check()));
        self.s.log("SixM update: checking release manifest");
    }
    async fn maintenance(&mut self, t: u64) -> io::Result<()> {
        if t.is_multiple_of(2) {
            self.s.admins = ext::admins(self.exe.parent().unwrap());
        }
        if t.is_multiple_of(30) {
            self.s.inventory = ext::inventory(self.exe.parent().unwrap());
        }
        if self.build_task.as_ref().is_some_and(|j| j.is_finished()) {
            self.s.build = self.build_task.take().unwrap().await.ok().flatten();
            if let Some(n) = self.s.build {
                self.s.log(&format!("SixM update: installed build {n}"))
            }
        }
        if self.check_task.as_ref().is_some_and(|j| j.is_finished()) {
            let result = self.check_task.take().unwrap().await.ok().flatten();
            self.s.release = ext::Release {
                checked: t,
                error: result.is_none(),
                latest: result.map(|v| v.0),
                package: result.is_some_and(|v| v.1),
                checking: false,
            };
            self.s.log(&result.map_or_else(
                || "SixM update: manifest unavailable".to_string(),
                |(n, _)| format!("SixM update: published build {n}"),
            ));
        }
        let due = self.s.plan.due(t) && self.last_run != Some(t / 86400);
        let age = t.saturating_sub(self.s.release.checked);
        if self.check_task.is_none() && ((self.s.plan.notify && age >= 3600) || (due && age >= 300))
        {
            self.check_release();
        }
        if std::env::var_os("SIXM_SERVER_UPDATE").is_none()
            && due
            && age < 300
            && self.s.release.package
            && self
                .s
                .build
                .zip(self.s.release.latest)
                .is_some_and(|(a, b)| b > a)
            && self.s.status == "Running"
            && !self.s.unconfirmed
            && !self.s.updating
            && self.s.restart.is_none()
            && (!self.s.plan.empty
                || (self.s.polled
                    && self.s.players.is_empty()
                    && self.s.roster_at.is_some_and(|i| i.elapsed().as_secs() < 4)))
            && [self.s.next, self.s.backup_next]
                .into_iter()
                .flatten()
                .all(|v| v > t + 120)
        {
            self.pref("update_day", &(t / 86400).to_string())
                .map_err(io::Error::other)?;
            self.last_run = Some(t / 86400);
            self.begin_update().await?;
            self.record("system", "Weekly SixM update", "Requested");
        }
        Ok(())
    }
    async fn tick(&mut self) -> io::Result<()> {
        if self.retry.is_some_and(|at| Instant::now() >= at) {
            self.s.status = "Stopped";
            self.start()?
        }
        let t = now();
        self.maintenance(t).await?;
        if self.s.cleanup
            && self.s.status == "Stopped"
            && self.child.is_none()
            && self.retry.is_none()
            && self.cleanup_day != Some(t / 86400)
        {
            self.cleanup_day = Some(t / 86400);
            match archive::prune(&self.db, self.exe.parent().unwrap(), t) {
                Ok(n) => {
                    self.history().map_err(io::Error::other)?;
                    self.record("system", "Inactive profiles", &format!("{n} removed"));
                }
                Err(e) => {
                    self.record("system", "Inactive profiles", "Failed");
                    self.s.log(&e);
                }
            }
        }
        if self.reload.is_some_and(|i| i.elapsed().as_secs() >= 1) {
            self.settings();
            self.reload = None
        }
        if t.is_multiple_of(5) || self.s.host.total == 0 {
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            let disks = sysinfo::Disks::new_with_refreshed_list();
            let disk = disks
                .list()
                .iter()
                .filter(|d| {
                    self.exe.starts_with(d.mount_point())
                        || (cfg!(windows)
                            && d.mount_point()
                                .canonicalize()
                                .is_ok_and(|p| self.exe.starts_with(p)))
                })
                .max_by_key(|d| d.mount_point().as_os_str().len())
                .map(|d| (d.available_space(), d.total_space()));
            self.s.host = Host {
                cpu: self.sys.global_cpu_usage(),
                ram: self.sys.used_memory(),
                total: self.sys.total_memory(),
                disk,
                load: System::load_average().one,
            };
        }
        if self.update_at.is_some_and(|i| i.elapsed().as_secs() > 180) {
            self.s.updating = false;
            self.update_at = None;
            self.record("system", "SixM update", "Timed out");
            self.s
                .log("Update did not exit within 180 seconds. Check SixM.");
        }
        if !self.s.updating {
            self.backup_tick(t).await?;
            if self.s.status == "Running"
                && !self.backup_countdown
                && let Some(at) = self.s.restart.or(self.s.next)
            {
                let left = at.saturating_sub(t);
                let stage = [1800, 900, 600, 300, 240, 180, 120, 60, 30, 10, 5]
                    .into_iter()
                    .rev()
                    .find(|v| left <= *v);
                if let Some(v) = stage
                    && left > 0
                    && self.warning != Some((at, v))
                {
                    self.warning = Some((at, v));
                    if (left == v || left + 1 == v)
                        && !(v == 60 && self.s.restart.is_none())
                        && !(self.s.queued && v == 30)
                    {
                        self.write(&format!("say Server restart in {left} seconds"))
                            .await?;
                    }
                    if self.companion() {
                        self.write(&format!("sa_restart {left}")).await?
                    }
                }
            }

            if let Some(at) = self.s.next {
                if at <= t {
                    self.s.next = self
                        .s
                        .daily
                        .as_ref()
                        .and_then(|time| operations::next(time, t).ok());
                    if !std::mem::take(&mut self.daily_countdown) {
                        self.record("system", "Daily restart", "Skipped")
                    } else if self.s.auto_update {
                        self.record("system", "Automatic SixM update", "Skipped");
                    }
                } else if at - t <= 60 && self.s.status == "Running" && self.s.restart.is_none() {
                    self.write(&format!("say Server restart in {} seconds", at - t))
                        .await?;
                    self.s.restart = Some(at);
                    self.daily_countdown = true;
                    self.record("system", "Daily countdown", "Started");
                }
                // Only a countdown started by the scheduler may invoke the updater.
                // SixM needs its own 30-second countdown to fetch a signed build.
                if self.daily_countdown
                    && self.s.auto_update
                    && (29..=30).contains(&at.saturating_sub(t))
                {
                    let next = self
                        .s
                        .daily
                        .as_deref()
                        .and_then(|v| operations::next(v, at).ok());
                    if !self.s.unconfirmed
                        && [next, self.s.backup_next]
                            .into_iter()
                            .flatten()
                            .all(|v| v > t + 120)
                    {
                        self.daily_countdown = false;
                        self.s.restart = None;
                        self.s.next = next;
                        if let Err(e) = self.begin_update().await {
                            self.record("system", "Automatic SixM update", "Failed");
                            return Err(e);
                        }
                        self.record("system", "Automatic SixM update", "Requested");
                    }
                }
            }
        }
        let Some(child) = self.child.as_mut() else {
            return Ok(());
        };
        if let Some(exit) = child.try_wait()? {
            self.exited(exit.success(), exit.code() == Some(75));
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
        if self.s.status == "Running" && self.s.unconfirmed && self.s.polled {
            match settings::finish(self.exe.parent().unwrap(), false) {
                Ok(()) => self.s.unconfirmed = false,
                Err(e) => self.s.log(&format!("Pending configuration marker: {e}")),
            }
        }
        let pid = Pid::from_u32(child.id().unwrap());
        self.sys
            .refresh_processes(ProcessesToUpdate::Some(&[pid]), true);
        if let Some(p) = self.sys.process(pid) {
            self.s.cpu = p.cpu_usage();
            self.s.memory = p.memory()
        }
        self.s.uptime = self.started.elapsed().as_secs();
        let silence = self.s.heartbeat.map_or(0, |t| t.elapsed().as_secs());
        if ((self.s.watchdog && silence >= 90)
            || (self.s.unconfirmed && !self.s.polled && self.s.uptime >= 90))
            && !self.s.updating
        {
            if self.s.unconfirmed {
                self.s.log("Startup timed out. Stopping before rollback.");
                self.child.as_mut().unwrap().kill().await?;
                return Ok(());
            }
            self.failures = self.failures.saturating_add(1);
            self.record("system", "Console unresponsive", "Timeout");
            self.stop(self.failures <= 3)?;
            return Ok(());
        }
        if self.s.uptime > 60 && silence < 10 {
            self.failures = 0
        }
        if self.s.status == "Running" {
            if !self.backup_countdown && self.s.restart.is_some_and(|at| at <= t) {
                if let Some(c) = self.staged.take() {
                    self.s.queued = false;
                    if let Err(e) = settings::save(self.exe.parent().unwrap(), c) {
                        self.s.restart = None;
                        self.s.log(&e);
                        self.record("system", "Settings restart", "Cancelled");
                        self.write("say Settings restart cancelled").await?;
                        return Ok(());
                    }
                    if let Err(e) = self.stop(true) {
                        self.s.restart = None;
                        settings::finish(self.exe.parent().unwrap(), true)?;
                        return Err(e);
                    }
                } else {
                    self.stop(true)?;
                }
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
    pub async fn run(
        mut self,
        mut rx: mpsc::Receiver<Job>,
        updates: watch::Sender<String>,
        publish: watch::Sender<Option<serde_json::Value>>,
    ) {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let shutdown = crate::shutdown();
        tokio::pin!(shutdown);
        loop {
            tokio::select! {
                _ = &mut shutdown => break,
                Some(line) = self.lines.recv() => {
                    self.ingest(&line);
                    continue;
                }
                Some((session, action, reply)) = rx.recv() => {
                    let summary = operations::describe(&action);
                    let result = if self.allowed(&session,&action){self.action(action,&session.name,session.role==access::Role::Operator).await}else{Err("Permission denied".into())};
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
            if let Err(e) = self.recorder.flush(&self.db, &self.s, now()) {
                self.s.log(&format!("Log archive unavailable: {e}"))
            }
            let at = now();
            self.joined
                .retain(|(id, k), _| self.s.players.iter().any(|p| p.id == *id && p.key == *k));
            self.s.durations = self
                .s
                .players
                .iter()
                .map(|p| {
                    (
                        p.id,
                        at.saturating_sub(*self.joined.entry((p.id, p.key.clone())).or_insert(at)),
                    )
                })
                .collect();
            crate::field::expire(&mut self.s, at);
            publish.send_replace(crate::community::publish(&self.s));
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
