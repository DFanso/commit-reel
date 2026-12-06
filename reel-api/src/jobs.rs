//! In-memory job store: dedup by (login, year, music), done-cache with TTL, bounded queue.
//!
//! The worker waits on `Jobs::notify` (a public `tokio::sync::Notify`); `submit` calls
//! `notify_one()` whenever it returns `Submit::New`.
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::Mutex,
    time::{Duration, Instant},
};

use serde::Serialize;
use tokio::sync::Notify;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Key {
    pub login_lc: String,
    pub year: i32,
    pub music: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Queued,
    Rendering,
    Done,
    Failed,
}

#[derive(Clone, Debug)]
pub struct Job {
    pub id: String,
    pub key: Key,
    pub login: String,
    pub status: Status,
    pub progress: f32,
    pub poster_ready: bool,
    pub error: Option<&'static str>,
    pub finished_at: Option<Instant>,
    pub dir: PathBuf,
}

#[derive(Clone, Debug, Serialize)]
pub struct JobView {
    pub id: String,
    pub status: Status,
    /// 1-based queue place; 0 when not queued.
    pub position: usize,
    pub progress: f32,
    pub poster_ready: bool,
    pub error: Option<&'static str>,
    #[serde(skip)]
    pub login: String,
    #[serde(skip)]
    pub year: i32,
}

#[derive(Debug)]
pub enum Submit {
    Hit(JobView),
    InFlight(JobView),
    Full,
    New(JobView),
}

#[derive(Default)]
struct Inner {
    jobs: HashMap<String, Job>,
    /// Submit order of all live jobs (oldest first).
    order: Vec<String>,
    /// Key -> job id for queued, rendering or done jobs.
    cache: HashMap<Key, String>,
}

impl Inner {
    fn position(&self, id: &str) -> usize {
        let Some(job) = self.jobs.get(id) else { return 0 };
        if job.status != Status::Queued {
            return 0;
        }
        self.order
            .iter()
            .filter_map(|i| self.jobs.get(i))
            .filter(|j| j.status == Status::Queued)
            .position(|j| j.id == id)
            .map_or(0, |p| p + 1)
    }

    fn view(&self, id: &str) -> Option<JobView> {
        let j = self.jobs.get(id)?;
        Some(JobView {
            id: j.id.clone(),
            status: j.status,
            position: self.position(id),
            progress: j.progress,
            poster_ready: j.poster_ready,
            error: j.error,
            login: j.login.clone(),
            year: j.key.year,
        })
    }

    fn queued_len(&self) -> usize {
        self.jobs.values().filter(|j| j.status == Status::Queued).count()
    }

    fn remove(&mut self, id: &str) -> Option<Job> {
        let job = self.jobs.remove(id)?;
        self.order.retain(|i| i != id);
        if self.cache.get(&job.key).is_some_and(|c| c == id) {
            self.cache.remove(&job.key);
        }
        Some(job)
    }
}

pub struct Jobs {
    data_dir: PathBuf,
    max_queue: usize,
    inner: Mutex<Inner>,
    /// Notified (`notify_one`) on every `Submit::New`.
    pub notify: Notify,
}

fn new_id() -> String {
    let bytes: [u8; 16] = rand::random();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl Jobs {
    pub fn new(data_dir: PathBuf, max_queue: usize) -> Self {
        Self { data_dir, max_queue, inner: Mutex::new(Inner::default()), notify: Notify::new() }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn submit(&self, login: &str, year: i32, music: &str, _now: Instant) -> Submit {
        let key = Key { login_lc: login.to_ascii_lowercase(), year, music: music.to_string() };
        let mut g = self.lock();
        if let Some(id) = g.cache.get(&key).cloned()
            && let Some(v) = g.view(&id)
        {
            return if v.status == Status::Done { Submit::Hit(v) } else { Submit::InFlight(v) };
        }
        if g.queued_len() >= self.max_queue {
            return Submit::Full;
        }
        let id = new_id();
        let job = Job {
            dir: self.data_dir.join(&id),
            id: id.clone(),
            key: key.clone(),
            login: login.to_string(),
            status: Status::Queued,
            progress: 0.0,
            poster_ready: false,
            error: None,
            finished_at: None,
        };
        g.jobs.insert(id.clone(), job);
        g.order.push(id.clone());
        g.cache.insert(key, id.clone());
        let v = g.view(&id).expect("just inserted");
        drop(g);
        self.notify.notify_one();
        Submit::New(v)
    }

    /// Non-mutating cache lookup: the done or in-flight job for this key, if any.
    pub fn lookup(&self, login: &str, year: i32, music: &str) -> Option<Submit> {
        let key = Key { login_lc: login.to_ascii_lowercase(), year, music: music.to_string() };
        let g = self.lock();
        let v = g.view(g.cache.get(&key)?)?;
        Some(if v.status == Status::Done { Submit::Hit(v) } else { Submit::InFlight(v) })
    }

    pub fn get(&self, id: &str) -> Option<JobView> {
        self.lock().view(id)
    }

    /// Oldest queued job (FIFO); status is left unchanged.
    pub fn next_queued(&self) -> Option<Job> {
        let g = self.lock();
        g.order.iter().filter_map(|i| g.jobs.get(i)).find(|j| j.status == Status::Queued).cloned()
    }

    fn with_job(&self, id: &str, f: impl FnOnce(&mut Job)) {
        if let Some(j) = self.lock().jobs.get_mut(id) {
            f(j);
        }
    }

    pub fn set_rendering(&self, id: &str) {
        self.with_job(id, |j| j.status = Status::Rendering);
    }

    pub fn set_progress(&self, id: &str, p: f32) {
        self.with_job(id, |j| j.progress = p.clamp(0.0, 1.0));
    }

    pub fn set_poster_ready(&self, id: &str) {
        self.with_job(id, |j| j.poster_ready = true);
    }

    pub fn finish_ok(&self, id: &str) {
        self.with_job(id, |j| {
            j.status = Status::Done;
            j.progress = 1.0;
            j.finished_at = Some(Instant::now());
        });
    }

    /// Marks the job failed and drops its cache entry so a resubmit creates a new job.
    pub fn finish_err(&self, id: &str, err: &'static str) {
        let mut g = self.lock();
        let Some(j) = g.jobs.get_mut(id) else { return };
        j.status = Status::Failed;
        j.poster_ready = false;
        j.error = Some(err);
        j.finished_at = Some(Instant::now());
        let key = j.key.clone();
        if g.cache.get(&key).is_some_and(|c| c == id) {
            g.cache.remove(&key);
        }
    }

    /// 1-based queue place; Some(0) while rendering; None if unknown, done or failed.
    pub fn position(&self, id: &str) -> Option<usize> {
        let g = self.lock();
        match g.jobs.get(id)?.status {
            Status::Queued | Status::Rendering => Some(g.position(id)),
            Status::Done | Status::Failed => None,
        }
    }

    pub fn dir(&self, id: &str) -> Option<PathBuf> {
        self.lock().jobs.get(id).map(|j| j.dir.clone())
    }

    /// Removes done/failed jobs finished at least `ttl` ago; returns their dirs.
    pub fn expire(&self, now: Instant, ttl: Duration) -> Vec<PathBuf> {
        let mut g = self.lock();
        let ids: Vec<String> = g
            .jobs
            .values()
            .filter(|j| matches!(j.status, Status::Done | Status::Failed))
            .filter(|j| j.finished_at.is_some_and(|t| t + ttl <= now))
            .map(|j| j.id.clone())
            .collect();
        ids.iter().filter_map(|id| g.remove(id)).map(|j| j.dir).collect()
    }

    /// Finished (done or failed) jobs, oldest first, for size-cap eviction.
    pub fn finished_oldest_first(&self) -> Vec<(String, PathBuf)> {
        let g = self.lock();
        let mut v: Vec<(Instant, String, PathBuf)> = g
            .jobs
            .values()
            .filter_map(|j| Some((j.finished_at?, j.id.clone(), j.dir.clone())))
            .collect();
        v.sort_by_key(|(t, ..)| *t);
        v.into_iter().map(|(_, id, d)| (id, d)).collect()
    }

    pub fn remove(&self, id: &str) {
        self.lock().remove(id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn jobs(max: usize) -> Jobs {
        Jobs::new(std::env::temp_dir().join("reel-jobs-test"), max)
    }
    fn id_of(s: &Submit) -> String {
        match s {
            Submit::Hit(v) | Submit::InFlight(v) | Submit::New(v) => v.id.clone(),
            Submit::Full => panic!("full"),
        }
    }

    #[test]
    fn dedup_is_case_insensitive() {
        let j = jobs(20);
        let now = Instant::now();
        let a = j.submit("DFanso", 2026, "techno", now);
        let b = j.submit("dfanso", 2026, "techno", now);
        assert!(matches!(a, Submit::New(_)));
        assert!(matches!(b, Submit::InFlight(ref v) if v.id == id_of(&a)));
        assert!(matches!(j.submit("dfanso", 2026, "lofi", now), Submit::New(_)));
    }

    #[test]
    fn cache_hit_after_done_until_ttl() {
        let j = jobs(20);
        let now = Instant::now();
        let a = j.submit("dfanso", 2026, "techno", now);
        let id = id_of(&a);
        j.set_rendering(&id);
        j.finish_ok(&id);
        let hit = j.submit("dfanso", 2026, "techno", now);
        assert!(matches!(hit, Submit::Hit(ref v) if v.id == id && v.status == Status::Done));
        let ttl = Duration::from_secs(24 * 3600);
        let later = now + Duration::from_secs(25 * 3600);
        let dirs = j.expire(later, ttl);
        assert_eq!(dirs, vec![std::env::temp_dir().join("reel-jobs-test").join(&id)]);
        assert!(j.get(&id).is_none());
        assert!(matches!(j.submit("dfanso", 2026, "techno", later), Submit::New(_)));
    }

    #[test]
    fn failed_job_is_not_cached() {
        let j = jobs(20);
        let now = Instant::now();
        let a = j.submit("dfanso", 2026, "techno", now);
        let id = id_of(&a);
        j.finish_err(&id, "boom");
        let v = j.get(&id).unwrap();
        assert_eq!(v.status, Status::Failed);
        assert_eq!(v.error, Some("boom"));
        let b = j.submit("dfanso", 2026, "techno", now);
        assert!(matches!(b, Submit::New(ref v) if v.id != id));
    }

    #[test]
    fn queue_full_at_20() {
        let j = jobs(20);
        let now = Instant::now();
        let ids: Vec<String> =
            (0..20).map(|i| id_of(&{ let s = j.submit(&format!("user{i}"), 2026, "m", now); assert!(matches!(s, Submit::New(_))); s })).collect();
        assert!(matches!(j.submit("user20", 2026, "m", now), Submit::Full));
        for (i, id) in ids.iter().enumerate() {
            assert_eq!(j.position(id), Some(i + 1));
            assert_eq!(j.get(id).unwrap().position, i + 1);
        }
    }

    #[test]
    fn fifo_next_queued_and_positions() {
        let j = jobs(20);
        let now = Instant::now();
        let a = id_of(&j.submit("a", 2026, "m", now));
        let b = id_of(&j.submit("b", 2026, "m", now));
        assert_eq!(a.len(), 32);
        assert_eq!(j.next_queued().unwrap().id, a);
        assert_eq!(j.next_queued().unwrap().id, a); // status unchanged
        j.set_rendering(&a);
        assert_eq!(j.position(&a), Some(0));
        assert_eq!(j.position(&b), Some(1));
        assert_eq!(j.next_queued().unwrap().id, b);
        j.set_progress(&a, 0.5);
        j.set_poster_ready(&a);
        let v = j.get(&a).unwrap();
        assert!((v.progress - 0.5).abs() < 1e-6 && v.poster_ready);
        j.finish_ok(&a);
        assert_eq!(j.position(&a), None);
        assert_eq!(j.position("nope"), None);
        let s = serde_json::to_value(&v).unwrap();
        assert_eq!(s["status"], "rendering");
        assert!(s.get("login").is_none() && s.get("year").is_none());
    }
}
