use std::{
    collections::{HashMap, VecDeque},
    sync::Mutex,
    time::{Duration, Instant},
};

const WINDOW: Duration = Duration::from_secs(3600);

/// Per-IP sliding-window limiter. `check` does not record; call `record` on acceptance.
pub struct RateLimiter {
    per_hour: u32,
    hits: Mutex<HashMap<String, VecDeque<Instant>>>,
}

impl RateLimiter {
    pub fn new(per_hour: u32) -> Self {
        Self { per_hour, hits: Mutex::new(HashMap::new()) }
    }

    fn prune(q: &mut VecDeque<Instant>, now: Instant) {
        while q.front().is_some_and(|t| now.saturating_duration_since(*t) >= WINDOW) {
            q.pop_front();
        }
    }

    /// Err carries the time until a slot frees up.
    pub fn check(&self, ip: &str, now: Instant) -> Result<(), Duration> {
        let mut map = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, q| {
            Self::prune(q, now);
            !q.is_empty()
        });
        match map.get(ip) {
            Some(q) if q.len() >= self.per_hour as usize => {
                let oldest = q.front().copied().unwrap_or(now);
                Err((oldest + WINDOW).saturating_duration_since(now))
            }
            _ => Ok(()),
        }
    }

    pub fn record(&self, ip: &str, now: Instant) {
        let mut map = self.hits.lock().unwrap_or_else(|e| e.into_inner());
        let q = map.entry(ip.to_string()).or_default();
        Self::prune(q, now);
        q.push_back(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn three_per_hour_then_retry_after() {
        let l = RateLimiter::new(3);
        let t = Instant::now();
        for i in 0..3 {
            assert!(l.check("1.1.1.1", t).is_ok());
            l.record("1.1.1.1", t + Duration::from_secs(i));
        }
        let wait = l.check("1.1.1.1", t + Duration::from_secs(10)).unwrap_err();
        assert!(wait <= Duration::from_secs(3600) && wait > Duration::from_secs(3500));
        assert!(l.check("2.2.2.2", t).is_ok());
        assert!(l.check("1.1.1.1", t + Duration::from_secs(3601)).is_ok());
    }
}
