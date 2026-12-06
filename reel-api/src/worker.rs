//! Render worker: runs the CLI as a subprocess per job, maps progress and exit codes.
use std::{
    path::Path,
    process::Stdio,
    sync::Mutex,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
};

use crate::{AppState, jobs::Job};

const DEFAULT_COOLDOWN: Duration = Duration::from_secs(15 * 60);

/// Global pause after GitHub rate limiting.
#[derive(Default)]
pub struct Cooldown(Mutex<Option<Instant>>);

impl Cooldown {
    pub fn active(&self, now: Instant) -> bool {
        let g = self.0.lock().unwrap_or_else(|e| e.into_inner());
        g.is_some_and(|until| until > now)
    }

    pub fn set_until(&self, until: Instant) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Some(until);
    }
}

pub async fn run_worker(state: AppState) {
    loop {
        while let Some(job) = state.jobs.next_queued() {
            let id = job.id.clone();
            let dir = job.dir.clone();
            let st = state.clone();
            if tokio::spawn(async move { run_job(&st, job).await }).await.is_err() {
                tracing::error!(job = %id, "render task panicked");
                let _ = tokio::fs::remove_dir_all(&dir).await;
                state.jobs.finish_err(&id, FAILED);
            }
        }
        state.jobs.notify.notified().await;
    }
}

enum Outcome {
    Ok,
    Err(&'static str),
}

async fn run_job(state: &AppState, job: Job) {
    let id = job.id.clone();
    state.jobs.set_rendering(&id);
    if state.cooldown.active(Instant::now()) {
        let _ = tokio::fs::remove_dir_all(&job.dir).await;
        state.jobs.finish_err(&id, "busy, try again in a few minutes");
        return;
    }
    let outcome = render(state, &job).await;
    match outcome {
        Outcome::Ok => {
            state.jobs.finish_ok(&id);
            tracing::info!(job = %id, login = %job.login, "render ok");
            state.joblog.record("render ok", &job.login, Some(job.key.year), Some(&job.key.music), Some(&id));
        }
        Outcome::Err(e) => {
            let _ = tokio::fs::remove_dir_all(&job.dir).await;
            state.jobs.finish_err(&id, e);
            tracing::info!(job = %id, login = %job.login, error = e, "render failed");
            state.joblog.record("render failed", &job.login, Some(job.key.year), Some(&job.key.music), Some(&id));
        }
    }
}

const FAILED: &str = "render failed";

async fn render(state: &AppState, job: &Job) -> Outcome {
    let cfg = &state.config;
    if tokio::fs::create_dir_all(&job.dir).await.is_err() {
        return Outcome::Err(FAILED);
    }
    let poster = job.dir.join("poster.png");
    let video = job.dir.join("video.mp4");
    let Some((prog, args)) = cfg.render_cmd.split_first() else {
        return Outcome::Err(FAILED);
    };
    let mut cmd = Command::new(prog);
    cmd.args(args)
        .arg("--user")
        .arg(&job.login)
        .arg("--year")
        .arg(job.key.year.to_string())
        .arg("--music")
        .arg(&job.key.music)
        .arg("--progress")
        .arg("--poster")
        .arg(&poster)
        .arg("-o")
        .arg(&video)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("HOME", "/tmp")
        .env("GITHUB_TOKEN", &cfg.github_token)
        .envs(cfg.extra_env.iter().map(|(k, v)| (k, v)))
        .current_dir(&cfg.app_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    // Own process group, so a timeout can kill the CLI and the ffmpeg it started.
    #[cfg(unix)]
    cmd.process_group(0);
    // Windows needs SystemRoot for networking (DNS fails without it), and env_clear drops it.
    #[cfg(windows)]
    if let Some(root) = std::env::var_os("SystemRoot") {
        cmd.env("SystemRoot", root);
    }
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!(error = %e, "spawn failed");
            return Outcome::Err(FAILED);
        }
    };
    let pid = child.id();
    let stderr = child.stderr.take().expect("stderr piped");
    let jobs = &state.jobs;
    let id = &job.id;
    let mut reset: Option<u64> = None;

    let run = async {
        let mut lines = BufReader::new(stderr).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::debug!(job = %id, "child: {line}");
            let line = line.trim();
            if line == "poster ready" {
                jobs.set_poster_ready(id);
            } else if let Some(p) = line.strip_prefix("progress ") {
                if let Some((a, b)) = p.split_once('/')
                    && let (Ok(a), Ok(b)) = (a.trim().parse::<f32>(), b.trim().parse::<f32>())
                    && b > 0.0
                {
                    jobs.set_progress(id, (a / b).clamp(0.0, 1.0));
                }
            } else if let Some(r) = line.strip_prefix("rate-limit-reset ") {
                reset = r.trim().parse().ok();
            }
        }
        child.wait().await
    };

    let status = match tokio::time::timeout(cfg.render_timeout, run).await {
        Ok(Ok(s)) => s,
        Ok(Err(_)) => return Outcome::Err(FAILED),
        Err(_) => {
            kill_tree(&mut child, pid);
            let _ = child.wait().await;
            return Outcome::Err(FAILED);
        }
    };

    match status.code() {
        Some(0) => {
            if file_exists(&poster).await && file_exists(&video).await {
                Outcome::Ok
            } else {
                Outcome::Err(FAILED)
            }
        }
        Some(3) => Outcome::Err("user not found"),
        Some(4) => {
            state.cooldown.set_until(cooldown_until(reset));
            Outcome::Err("busy, try again in a few minutes")
        }
        _ => Outcome::Err(FAILED),
    }
}

/// Kill the render and everything it started (its process group on Unix).
#[cfg(unix)]
fn kill_tree(_child: &mut tokio::process::Child, pid: Option<u32>) {
    if let Some(pid) = pid {
        // SAFETY: plain syscall; negative-pid semantics handled by killpg.
        unsafe { libc::killpg(pid as libc::pid_t, libc::SIGKILL) };
    }
}

/// Elsewhere there are no process groups: kill the CLI itself, which closes ffmpeg's
/// stdin so it exits too. Lets the API build and run its tests on Windows.
#[cfg(not(unix))]
fn kill_tree(child: &mut tokio::process::Child, _pid: Option<u32>) {
    let _ = child.start_kill();
}

async fn file_exists(p: &Path) -> bool {
    tokio::fs::metadata(p).await.is_ok()
}

fn cooldown_until(reset: Option<u64>) -> Instant {
    let now = Instant::now();
    if let Some(r) = reset
        && let Ok(since) = SystemTime::now().duration_since(UNIX_EPOCH)
        && let Some(d) = Duration::from_secs(r).checked_sub(since)
        && !d.is_zero()
    {
        return now.checked_add(d).unwrap_or_else(|| now + DEFAULT_COOLDOWN);
    }
    now + DEFAULT_COOLDOWN
}
