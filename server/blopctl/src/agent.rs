//! Root agent for the admin web panel (ADR-0020 pt 1): `blopctl agent` runs as root (blop-agent.service) and answers
//! on a Unix socket that only root and the app user may open. The panel (blop-panel, app user) asks for one operation
//! per connection: one JSON line in, one JSON line out. Only the operations below exist; arguments are checked here,
//! not trusted from the panel. Long operations (restart with a countdown, backups) run as jobs the panel polls.

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::config::{Config, check_pack_id};
use crate::paths::{APP_UID, Paths};
use crate::{audit, backup, docker, doctor, drasl, fsx, game, report, service};

/// Largest request line (a console command, a password).
const MAX_REQUEST: usize = 16 * 1024;
/// How long the panel waits for an answer (jobs answer at once).
const CLIENT_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Debug, Serialize, Deserialize)]
pub struct Request {
    pub op: String,
    #[serde(default)]
    pub args: Value,
    /// Who asked in the panel and from where — for the audit log.
    #[serde(default)]
    pub actor: String,
    #[serde(default)]
    pub ip: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Response {
    ok: bool,
    #[serde(default)]
    data: Value,
    #[serde(default)]
    error: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Job {
    pub op: String,
    /// running | done | failed
    pub state: String,
    pub message: String,
    pub started: i64,
}

type Jobs = Arc<Mutex<HashMap<u64, Job>>>;

// ---------------------------------------------------------------------------------------------------------------
// Client (in the panel)

/// One operation; the error text is the agent's (Polish, for the admin).
pub fn call(paths: &Paths, req: &Request) -> Result<Value> {
    let mut s = UnixStream::connect(paths.agent_socket())
        .context("agent blopctl nie odpowiada (systemctl status blop-agent)")?;
    s.set_read_timeout(Some(CLIENT_TIMEOUT))?;
    let mut line = serde_json::to_vec(req)?;
    line.push(b'\n');
    s.write_all(&line)?;
    let mut out = String::new();
    BufReader::new(&s)
        .read_line(&mut out)
        .context("brak odpowiedzi agenta")?;
    let r: Response = serde_json::from_str(&out).context("odpowiedź agenta")?;
    if r.ok {
        Ok(r.data)
    } else {
        bail!("{}", r.error)
    }
}

// ---------------------------------------------------------------------------------------------------------------
// Server (root)

pub fn serve(paths: &Paths) -> Result<()> {
    let sock = paths.agent_socket();
    let dir = sock.parent().context("socket path")?;
    fsx::ensure_dir(dir, 0o750, None)?;
    if fsx::is_root() {
        // root:app-group, so the panel can reach the socket inside.
        std::os::unix::fs::chown(dir, Some(0), Some(APP_UID))?;
    }
    let _ = std::fs::remove_file(&sock);
    let listener = UnixListener::bind(&sock).with_context(|| format!("{}", sock.display()))?;
    std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o660))?;
    if fsx::is_root() {
        std::os::unix::fs::chown(&sock, Some(0), Some(APP_UID))?;
    }
    eprintln!("blop-agent: {}", sock.display());
    // F-66: players' name changes queued by the hub.
    {
        let paths = paths.clone();
        std::thread::spawn(move || {
            loop {
                if let Ok(cfg) = Config::load(&paths) {
                    crate::rename::process_queue(&cfg, &paths);
                }
                std::thread::sleep(std::time::Duration::from_secs(2));
            }
        });
    }
    let jobs: Jobs = Arc::default();
    for conn in listener.incoming() {
        let Ok(conn) = conn else { continue };
        if !peer_allowed(&conn, paths) {
            continue;
        }
        let paths = paths.clone();
        let jobs = jobs.clone();
        std::thread::spawn(move || {
            let _ = handle(conn, &paths, &jobs);
        });
    }
    Ok(())
}

/// Only root and the app user (the panel). The socket's mode says the same; this is the second lock.
fn peer_allowed(s: &UnixStream, paths: &Paths) -> bool {
    if paths.sandbox {
        return true;
    }
    let mut cred = libc::ucred {
        pid: 0,
        uid: u32::MAX,
        gid: 0,
    };
    let mut len = std::mem::size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: valid fd, out-pointer to a ucred of the size we pass.
    let rc = unsafe {
        libc::getsockopt(
            std::os::fd::AsRawFd::as_raw_fd(s),
            libc::SOL_SOCKET,
            libc::SO_PEERCRED,
            (&mut cred as *mut libc::ucred).cast(),
            &mut len,
        )
    };
    rc == 0 && (cred.uid == 0 || cred.uid == APP_UID)
}

fn handle(conn: UnixStream, paths: &Paths, jobs: &Jobs) -> Result<()> {
    conn.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    BufReader::new((&conn).take_limited()).read_line(&mut line)?;
    let resp = match serde_json::from_str::<Request>(&line) {
        Ok(req) => match Config::load(paths).and_then(|cfg| dispatch(&cfg, paths, jobs, &req)) {
            Ok(data) => Response {
                ok: true,
                data,
                error: String::new(),
            },
            Err(e) => Response {
                ok: false,
                data: Value::Null,
                error: format!("{e:#}"),
            },
        },
        Err(_) => Response {
            ok: false,
            data: Value::Null,
            error: "nieprawidłowe zapytanie".into(),
        },
    };
    let mut out = serde_json::to_vec(&resp)?;
    out.push(b'\n');
    (&conn).write_all(&out)?;
    Ok(())
}

trait TakeLimited: Sized {
    fn take_limited(self) -> std::io::Take<Self>;
}
impl<R: std::io::Read> TakeLimited for R {
    fn take_limited(self) -> std::io::Take<Self> {
        std::io::Read::take(self, MAX_REQUEST as u64)
    }
}

fn arg<'a>(req: &'a Request, key: &str) -> Result<&'a str> {
    req.args
        .get(key)
        .and_then(Value::as_str)
        .with_context(|| format!("brak argumentu {key}"))
}

fn game_arg<'a>(cfg: &Config, req: &'a Request) -> Result<&'a str> {
    let pack = arg(req, "pack")?;
    check_pack_id(pack)?;
    cfg.game(pack)?;
    Ok(pack)
}

fn audit(paths: &Paths, req: &Request, kind: &str, text: &str, ok: bool) {
    audit::record(paths, "panel", &req.actor, &req.ip, kind, text, ok);
}

fn dispatch(cfg: &Config, paths: &Paths, jobs: &Jobs, req: &Request) -> Result<Value> {
    match req.op.as_str() {
        "status" => status(cfg, paths),
        "doctor" => {
            let s: Vec<_> = doctor::sections(cfg, paths, false)
                .into_iter()
                .map(|(title, r)| json!({ "title": title, "findings": r.0 }))
                .collect();
            Ok(json!(s))
        }
        "service.restart" => {
            let name = arg(req, "name")?;
            if !["caddy", "drasl", "hub"].contains(&name) {
                bail!("nieznana usługa {name}");
            }
            let r = docker::restart(paths, &[name]);
            audit(
                paths,
                req,
                "server",
                &format!("Restart usługi {name}"),
                r.is_ok(),
            );
            r?;
            Ok(Value::Null)
        }
        "backup.list" => Ok(json!(
            backup::list(paths)
                .into_iter()
                .map(|(f, when, size)| json!({
                    "name": f.file_name().map(|n| n.to_string_lossy().into_owned()),
                    "at": ms(when),
                    "size": size,
                }))
                .collect::<Vec<_>>()
        )),
        "backup.create" => {
            let (c, p) = (cfg.clone(), paths.clone());
            job(jobs, paths, req, "server", "Kopia zapasowa", move || {
                let f = backup::create(&c, &p, true)?;
                Ok(format!(
                    "{}",
                    f.file_name().unwrap_or_default().to_string_lossy()
                ))
            })
        }
        "games" => Ok(json!(
            cfg.games
                .iter()
                .map(|g| game_json(paths, g))
                .collect::<Vec<_>>()
        )),
        "game.start" | "game.stop" | "game.restart" => {
            let pack = game_arg(cfg, req)?.to_string();
            let countdown = req
                .args
                .get("countdown")
                .and_then(Value::as_bool)
                .unwrap_or(true);
            let (c, p, op) = (cfg.clone(), paths.clone(), req.op.clone());
            let what = match op.as_str() {
                "game.start" => format!("Start serwera gry {pack}"),
                "game.stop" => format!("Zatrzymanie serwera gry {pack}"),
                _ => format!("Restart serwera gry {pack}"),
            };
            job(jobs, paths, req, "game", &what, move || {
                game_power(&c, &p, &pack, &op, countdown)
            })
        }
        "game.command" => {
            let pack = game_arg(cfg, req)?;
            let cmd = arg(req, "command")?.trim().trim_start_matches('/');
            if cmd.is_empty() || cmd.len() > 256 || cmd.contains(['\n', '\r']) {
                bail!("komenda w jednej linii, do 256 znaków");
            }
            let r = game::rcon(paths, pack, cmd);
            audit(
                paths,
                req,
                "game",
                &format!("Konsola {pack}: {cmd}"),
                r.is_ok(),
            );
            Ok(json!(r?.trim_end()))
        }
        "game.logs" => {
            let pack = game_arg(cfg, req)?;
            let lines = req
                .args
                .get("lines")
                .and_then(Value::as_u64)
                .unwrap_or(200)
                .clamp(1, 1000);
            let out = fsx::output_any(docker::compose(paths).args([
                "logs",
                "--no-color",
                "--no-log-prefix",
                "--timestamps",
                "--tail",
                &lines.to_string(),
                &game::service(pack),
            ]))
            .unwrap_or_default();
            Ok(json!(out))
        }
        "game.backup" => {
            let pack = game_arg(cfg, req)?.to_string();
            let (c, p) = (cfg.clone(), paths.clone());
            job(
                jobs,
                paths,
                req,
                "game",
                &format!("Kopia świata {pack}"),
                move || {
                    Ok(match game::backup_world(&c, &p, &pack, true)? {
                        Some(f) => f
                            .file_name()
                            .unwrap_or_default()
                            .to_string_lossy()
                            .into_owned(),
                        None => "świat jeszcze nie istnieje".into(),
                    })
                },
            )
        }
        "game.watch" => Ok(json!(service::trigger_game_watch(paths))),
        "users" => {
            let d = drasl::Drasl::admin(cfg, paths)?;
            Ok(json!(
                d.users()?
                    .into_iter()
                    .map(|u| json!({
                        "uuid": u.uuid,
                        "username": u.username,
                        "players": u.players.iter().map(|p| p.name.clone()).collect::<Vec<_>>(),
                        "playerId": u.players.first().map(|p| p.uuid.replace('-', "")),
                        "admin": u.is_admin,
                        "locked": u.is_locked,
                        "protected": u.username.eq_ignore_ascii_case(&cfg.admin),
                    }))
                    .collect::<Vec<_>>()
            ))
        }
        "user.ban" | "user.unban" | "user.delete" | "user.password" => user_op(cfg, paths, req),
        "user.rename" => {
            let (name, new) = (arg(req, "name")?, arg(req, "newName")?);
            let r = crate::rename::admin_rename(cfg, paths, name, new);
            let text = match &r {
                Ok((old, new)) => format!("Zmiana nicku {old} → {new}"),
                Err(e) => format!("Zmiana nicku {name} → {new}: {e:#}"),
            };
            audit(paths, req, "players", &text, r.is_ok());
            r.map(|(old, new)| json!({ "old": old, "new": new }))
        }
        "invites" => {
            let d = drasl::Drasl::admin(cfg, paths)?;
            Ok(json!(
                d.invites()?
                    .into_iter()
                    .map(|i| json!({ "code": i.code, "link": drasl::launcher_link(&i.code), "url": i.url, "createdAt": i.created_at }))
                    .collect::<Vec<_>>()
            ))
        }
        "invite.create" => {
            let d = drasl::Drasl::admin(cfg, paths)?;
            let n = req
                .args
                .get("count")
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .clamp(1, 10);
            let mut out = vec![];
            for _ in 0..n {
                let i = d.create_invite()?;
                out.push(
                    json!({ "code": i.code, "link": drasl::launcher_link(&i.code), "url": i.url }),
                );
            }
            let codes: Vec<_> = out.iter().filter_map(|i| i["code"].as_str()).collect();
            audit(
                paths,
                req,
                "players",
                &format!("Utworzono zaproszenie {}", codes.join(", ")),
                true,
            );
            Ok(json!(out))
        }
        "invite.revoke" => {
            let code = arg(req, "code")?;
            if code.is_empty()
                || code.len() > 64
                || !code
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            {
                bail!("nieprawidłowy kod zaproszenia");
            }
            let r = drasl::Drasl::admin(cfg, paths)?.delete_invite(code);
            audit(
                paths,
                req,
                "players",
                &format!("Cofnięto zaproszenie {code}"),
                r.is_ok(),
            );
            r?;
            Ok(Value::Null)
        }
        "hub" => hub(paths, req),
        "job" => {
            let id = req
                .args
                .get("id")
                .and_then(Value::as_u64)
                .context("brak id")?;
            let j = jobs
                .lock()
                .unwrap()
                .get(&id)
                .cloned()
                .context("nie ma takiego zadania")?;
            Ok(json!(j))
        }
        other => bail!("nieznana operacja {other}"),
    }
}

fn ms(t: std::time::SystemTime) -> i64 {
    t.duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Starts `f` in the background; the panel polls `job` with the returned id.
fn job(
    jobs: &Jobs,
    paths: &Paths,
    req: &Request,
    kind: &str,
    what: &str,
    f: impl FnOnce() -> Result<String> + Send + 'static,
) -> Result<Value> {
    let mut map = jobs.lock().unwrap();
    if map
        .values()
        .any(|j| j.state == "running" && j.op == req.op && j.message == what)
    {
        bail!("to już trwa: {what}");
    }
    // Forget finished jobs older than a day.
    let now = chrono::Utc::now().timestamp_millis();
    map.retain(|_, j| j.state == "running" || now - j.started < 86_400_000);
    let id = map.keys().max().copied().unwrap_or(0) + 1;
    map.insert(
        id,
        Job {
            op: req.op.clone(),
            state: "running".into(),
            message: what.into(),
            started: now,
        },
    );
    drop(map);
    let (jobs, paths) = (jobs.clone(), paths.clone());
    let (actor, ip, kind, what) = (
        req.actor.clone(),
        req.ip.clone(),
        kind.to_string(),
        what.to_string(),
    );
    std::thread::spawn(move || {
        let r = f();
        audit::record(&paths, "panel", &actor, &ip, &kind, &what, r.is_ok());
        let mut map = jobs.lock().unwrap();
        if let Some(j) = map.get_mut(&id) {
            match r {
                Ok(m) => {
                    j.state = "done".into();
                    j.message = if m.is_empty() {
                        what
                    } else {
                        format!("{what}: {m}")
                    };
                }
                Err(e) => {
                    j.state = "failed".into();
                    j.message = format!("{what}: {e:#}");
                }
            }
        }
    });
    Ok(json!({ "job": id }))
}

fn game_power(
    cfg: &Config,
    paths: &Paths,
    pack: &str,
    op: &str,
    countdown: bool,
) -> Result<String> {
    let svc = game::service(pack);
    let _lock = game::Lock::take(paths, true)?;
    match op {
        "game.stop" => {
            if countdown && game::is_running(paths, pack) {
                game::countdown(paths, pack, "wyłączenie serwera", true);
            }
            docker::stop(paths, &[&svc])?;
        }
        _ => {
            let mut st = game::State::load(paths, pack).unwrap_or_default();
            if st.runtime.is_none() {
                bail!("serwer {pack} nie jest jeszcze zainstalowany (blopctl game update {pack})");
            }
            if op == "game.restart" {
                if countdown && game::is_running(paths, pack) {
                    game::countdown(paths, pack, "restart", true);
                }
                fsx::run(docker::compose(paths).args(["up", "-d", "--force-recreate", &svc]))?;
            } else {
                fsx::run(docker::compose(paths).args(["up", "-d", &svc]))?;
            }
            game::wait_healthy(paths, pack, Duration::from_secs(600), true)?;
            if st.failed.take().is_some() {
                st.save(paths, pack)?;
            }
            game::reconcile(cfg, paths, cfg.game(pack)?);
        }
    }
    report::report(cfg, paths, pack, &report::snapshot(paths, pack), true);
    Ok(String::new())
}

fn game_json(paths: &Paths, g: &crate::config::GameServer) -> Value {
    let snap = report::snapshot(paths, &g.pack);
    let running = snap.state == "running";
    let uptime = game::container(paths, &g.pack)
        .filter(|_| running)
        .and_then(|_| started_at(paths, &g.pack));
    json!({
        "pack": g.pack,
        "port": g.port,
        "address": g.address,
        "memory": g.memory,
        "whitelist": g.whitelist,
        "state": snap.state,
        "version": snap.version,
        "players": snap.players,
        "maxPlayers": snap.max_players,
        "tps": snap.tps,
        "failed": snap.failed,
        "ram": if running { game::memory_usage(paths, &g.pack) } else { None },
        "startedAt": uptime,
    })
}

/// When the game container started (unix ms), from `docker inspect`.
fn started_at(paths: &Paths, pack: &str) -> Option<i64> {
    let id = fsx::output(docker::compose(paths).args(["ps", "-q", &game::service(pack)])).ok()?;
    let out = fsx::output(std::process::Command::new("docker").args([
        "inspect",
        "--format",
        "{{.State.StartedAt}}",
        id.trim(),
    ]))
    .ok()?;
    chrono::DateTime::parse_from_rfc3339(out.trim())
        .ok()
        .map(|t| t.timestamp_millis())
}

fn status(cfg: &Config, paths: &Paths) -> Result<Value> {
    let services: Vec<_> = if cfg.has_services() {
        docker::ps(paths)
            .unwrap_or_default()
            .into_iter()
            .filter(|c| !c.service.starts_with("game-"))
            .map(|c| json!({ "name": c.service, "state": c.state, "health": c.health }))
            .collect()
    } else {
        vec![]
    };
    let last_backup = backup::list(paths)
        .first()
        .map(|(f, when, size)| json!({ "name": f.file_name().map(|n| n.to_string_lossy().into_owned()), "at": ms(*when), "size": size }));
    let update: Option<Value> = std::fs::read_to_string(paths.update_cache())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    Ok(json!({
        "version": crate::render::VERSION,
        "domain": cfg.domain,
        "mode": cfg.network.mode,
        "roles": cfg.role,
        "services": services,
        "lastBackup": last_backup,
        "backupCount": backup::list(paths).len(),
        "backupDaily": cfg.backup.daily,
        "backupKeep": cfg.backup.keep,
        "backupRemote": !cfg.backup.remote.is_empty(),
        "update": update,
        "disk": disk(paths.lib().as_path()),
    }))
}

/// Total and free bytes of the filesystem holding `p`.
pub fn disk(p: &Path) -> Value {
    let Ok(c) = std::ffi::CString::new(p.as_os_str().as_encoded_bytes()) else {
        return Value::Null;
    };
    // SAFETY: zeroed statvfs is a valid out-parameter; c is a NUL-terminated path.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return Value::Null;
    }
    let f = st.f_frsize as u64;
    json!({ "total": st.f_blocks as u64 * f, "free": st.f_bavail as u64 * f })
}

fn user_op(cfg: &Config, paths: &Paths, req: &Request) -> Result<Value> {
    let name = arg(req, "name")?;
    let d = drasl::Drasl::admin(cfg, paths)?;
    let u = d.user_by_name(name)?;
    let protected = u.username.eq_ignore_ascii_case(&cfg.admin);
    let (text, result) = match req.op.as_str() {
        "user.ban" => {
            if protected {
                bail!("{} to konto admina — nie można go zablokować", u.username);
            }
            (
                format!("Zablokowano gracza {}", u.username),
                d.update_user(&u.uuid, json!({ "isLocked": true }))
                    .map(|_| Value::Null),
            )
        }
        "user.unban" => (
            format!("Odblokowano gracza {}", u.username),
            d.update_user(&u.uuid, json!({ "isLocked": false }))
                .map(|_| Value::Null),
        ),
        "user.delete" => {
            if protected {
                bail!("{} to konto admina — nie można go usunąć", u.username);
            }
            (
                format!("Usunięto konto {}", u.username),
                d.delete_user(&u.uuid).map(|_| Value::Null),
            )
        }
        _ => {
            // An admin changes their own password in the launcher; the panel never resets one.
            if protected || u.is_admin {
                bail!(
                    "{} to konto admina — hasło zmienia sam w launcherze",
                    u.username
                );
            }
            let pw = temp_password()?;
            (
                format!("Nowe hasło tymczasowe dla {}", u.username),
                d.set_password(cfg, &u, &pw)
                    .map(|_| json!({ "password": pw })),
            )
        }
    };
    audit(paths, req, "players", &text, result.is_ok());
    result
}

/// 12 characters without look-alikes (I/l/1, O/0), for the admin to pass on.
pub fn temp_password() -> Result<String> {
    const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut bytes = [0u8; 12];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes))
        .context("brak /dev/urandom")?;
    Ok(bytes
        .iter()
        .map(|b| ALPHABET[*b as usize % ALPHABET.len()] as char)
        .collect())
}

/// The hub's admin CLI: only reading commands and removing a proposal.
fn hub(paths: &Paths, req: &Request) -> Result<Value> {
    let cmd = arg(req, "cmd")?;
    let a = req.args.get("arg").and_then(Value::as_str);
    fn ok_arg(a: Option<&str>, f: fn(&str) -> bool) -> Result<&str> {
        a.filter(|a| f(a)).context("nieprawidłowy argument")
    }
    let args: Vec<String> = match cmd {
        "stats" | "reports" | "reports-json" | "players" | "game-servers" | "proposals"
        | "names" => {
            vec![cmd.into()]
        }
        "report" | "report-remove" => {
            let code = ok_arg(a, |c| {
                c.len() == 14
                    && c.starts_with("BLOP-")
                    && c.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            })?;
            vec![cmd.into(), code.into()]
        }
        "proposal" | "proposal-remove" => {
            let n = ok_arg(a, |n| {
                !n.is_empty() && n.len() <= 9 && n.bytes().all(|b| b.is_ascii_digit())
            })?;
            vec![cmd.into(), n.into()]
        }
        _ => bail!("nieznane polecenie huba {cmd}"),
    };
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = docker::hub_cli_output(paths, &refs);
    match cmd {
        "proposal-remove" => audit(
            paths,
            req,
            "packs",
            &format!("Usunięto propozycję paczki nr {}", a.unwrap_or("")),
            out.is_ok(),
        ),
        "report-remove" => audit(
            paths,
            req,
            "server",
            &format!("Usunięto zgłoszenie awarii {}", a.unwrap_or("")),
            out.is_ok(),
        ),
        _ => {}
    }
    let out = out?;
    Ok(serde_json::from_str(out.trim()).unwrap_or(Value::String(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn socket_roundtrip_rejects_unknown_ops_and_bad_args() {
        let dir = tempfile::tempdir().unwrap();
        let paths = Paths::at(dir.path());
        let cfg = Config::new("example.org", "admin");
        cfg.save(&paths).unwrap();
        let p = paths.clone();
        std::thread::spawn(move || serve(&p));
        for _ in 0..50 {
            if paths.agent_socket().exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let req = |op: &str, args: Value| Request {
            op: op.into(),
            args,
            actor: "t".into(),
            ip: String::new(),
        };
        let e = call(&paths, &req("rm-rf", Value::Null)).unwrap_err();
        assert!(e.to_string().contains("nieznana operacja"));
        let e = call(&paths, &req("service.restart", json!({ "name": "sshd" }))).unwrap_err();
        assert!(e.to_string().contains("nieznana usługa"));
        let e = call(
            &paths,
            &req(
                "game.command",
                json!({ "pack": "../etc", "command": "stop" }),
            ),
        )
        .unwrap_err();
        assert!(e.to_string().contains("identyfikator"));
        let e = call(&paths, &req("hub", json!({ "cmd": "prune" }))).unwrap_err();
        assert!(e.to_string().contains("nieznane polecenie"));
        let e = call(
            &paths,
            &req("hub", json!({ "cmd": "proposal", "arg": "1; rm" })),
        )
        .unwrap_err();
        assert!(e.to_string().contains("argument"));
        assert_eq!(call(&paths, &req("games", Value::Null)).unwrap(), json!([]));
    }

    #[test]
    fn temp_passwords_are_long_and_unambiguous() {
        let p = temp_password().unwrap();
        assert_eq!(p.len(), 12);
        assert!(!p.contains(['0', 'O', '1', 'l', 'I']));
    }
}
