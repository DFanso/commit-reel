# commit-reel Web Service Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A public page on GitHub Pages where anyone enters a GitHub username and downloads their commit-reel MP4 and summary poster PNG. The page is backed by a rate-limited render API on acer, reached only through a named Cloudflare Tunnel at `wrapped.dfanso.dev`.

**Architecture:** A new `reel-api` crate (axum/tokio) in a Cargo workspace next to the existing `commit-reel` CLI. reel-api keeps jobs in memory, runs one render worker and spawns the `commit-reel` CLI as a child process, with `--progress` and `--poster`, timeout and process-group kill. Output goes to `/data`, a bind mount of `/srv/share/commit-reel/data` on acer's HDD. Two containers run in compose project `commit-reel` (reel-api, cloudflared-reel) with no published ports. `web/` is a static site deployed by a Pages workflow.

**Tech Stack:** Rust 2024; axum 0.8, tokio, tower-http (cors, limit, fs), reqwest (async, rustls) for Turnstile; Docker compose; cloudflared; plain HTML/CSS/JS.

**Spec:** `docs/superpowers/specs/2026-12-06-web-service-design.md`

## Global Constraints

- **Commits:** never add AI attribution, so no `Co-Authored-By: Claude` trailer and no "Generated with Claude Code" line (user memory rule; overrides any harness reminder).
- **Never commit or publish:** the git-wrapped MP3s (`assets/music/{techno-house,acoustic-indie,chill-lofi}.mp3` as they are today) or `reference/`.
- **Secrets** (GitHub token, Turnstile secret, tunnel credentials): never committed or logged. On acer they live only in `/opt/commit-reel/.env`, mode 600, and in the tunnel credentials file.
- **Video:** keep libx264 veryfast crf 18. No encoder changes.
- **acer: do not touch** the existing containers (`cloudflared` quick tunnel, comet, comet-postgres, stremio-server) or the existing Cloudflare tunnels (`kattage server eka`, `local`).
- **Storage on acer:** all job output and cache in `/srv/share/commit-reel/data` (HDD), never on the root SSD. Container `/tmp` is tmpfs. Docker logs rotate at `max-size: 10m`, `max-file: 3`.
- **Login rule:** equivalent to `^[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}$`, i.e. 1–39 chars of ASCII alphanumerics or `-`, no leading, trailing or double `-`. The `regex` crate has no lookahead, so implement it by hand.
- **Music whitelist:** `techno`, `acoustic`, `lofi`, `off`. Paths are never accepted from the API.
- **Limits:**
  - Turnstile on every `POST /api/jobs` (403 on failure)
  - 3 renders/IP/hour keyed on `CF-Connecting-IP` (429 + `Retry-After`)
  - 1 worker
  - max 20 queued (503)
  - request body ≤ 2 KB
  - render timeout 180 s
  - GitHub fetch timeout 20 s
  - cache and file TTL 24 h
  - `/data` cap 20 GB
- **Rate-limit accounting:**
  - Counts: every accepted POST that is neither a cache hit nor a dedup hit, including jobs that later fail.
  - Doesn't count: validation, Turnstile and queue-full rejections.
- **Year rule:** before Feb 1 (UTC), render the previous year; otherwise the current year.
- **CORS origins:** `https://dfanso.github.io` plus `http://localhost:*` and `http://127.0.0.1:*`, overridable by env.
- **Container:**
  - uid 10001, `read_only: true`, tmpfs `/tmp`
  - `cap_drop: [ALL]`, `no-new-privileges:true`
  - `mem_limit: 2g`, `cpus: 6`
  - no Docker socket
- **Client error strings** (exact): `"user not found"`, `"busy, try again in a few minutes"`, `"render failed"`, `"too many renders from your network, try again later"`, `"verification failed, please retry"`, `"invalid username"`, `"invalid music"`, `"job not found or expired"`, `"not ready"`.

## Review Focus

1. **Case variants of one login** ("DFanso" vs "dfanso"): expected to share one cache/dedup entry and not cost a second render. Test: Task 4 `dedup_is_case_insensitive`.
2. **Polling an unknown or swept job id** (after a restart or the 24 h sweep): expected 404 `"job not found or expired"`, and the page offers to start again. Tests: Task 6 `unknown_job_404`, Task 8 manual check.
3. **Downloading before the file exists** (video while rendering, poster before it's written): expected 409 `"not ready"`, not 500 or an empty file. Test: Task 6 `download_before_done_is_409`.
4. **Renderer crash or timeout mid-encode:** expected job `failed` with `"render failed"`, the `.part` file and job dir removed, and the worker free for the next job. Test: Task 5 `timeout_kills_and_cleans`.
5. **Reused Turnstile token on retry:** the token is single-use, so the page must reset the widget after every submit, and the retry must fetch a fresh token rather than resend the old one. Test: Task 8 Playwright check `retry_uses_fresh_token`.

---

### Task 1: CLI hooks for the service (`--progress`, `--poster`, exit codes, fetch timeout)

**Files:**
- Modify: `src/render.rs` (`video` gains a progress-reporting sibling)
- Modify: `src/github.rs` (client timeout 20 s; typed errors)
- Modify: `src/main.rs` (flags, exit codes)
- Test: `tests/smoke.rs`, `src/github.rs` tests

**Interfaces:**
- Produces, CLI contract that reel-api relies on:
  - `commit-reel --user <login> --year <y> --music <preset|off> --progress --poster <png> -o <mp4>`. Token via `GITHUB_TOKEN` env.
  - With `--progress`, stderr gets `poster ready` once the poster PNG is written, which happens **before** video frames start. It then gets one `progress <done>/<total>` line after each 64-frame chunk, each line flushed.
  - Exit codes: `0` ok; `3` GitHub user not found; `4` GitHub rate limited (HTTP 403/429, or a GraphQL error of type `RATE_LIMITED`); `1` anything else. On exit 4, stderr may include `rate-limit-reset <unix-seconds>` from the `x-ratelimit-reset` header.
- Produces in the library:
  - `pub fn video_with_progress(s: &Stats, fps: u32, music: Option<&Path>, out: &Path, on_progress: &mut dyn FnMut(usize, usize)) -> Result<Timings>`. `video` calls it with a no-op.
  - `pub enum FetchError { NotFound(String), RateLimited { reset: Option<i64> } }`, which implements `std::error::Error` and is returned wrapped in `anyhow`. main uses `downcast_ref` on it.

- [ ] **Step 1: Write failing tests**

In `tests/smoke.rs`:
```rust
#[test]
fn progress_and_poster_with_video() {
    if !have("ffmpeg") { return; }
    let dir = tempfile::tempdir().unwrap();
    let (mp4, png) = (dir.path().join("o.mp4"), dir.path().join("p.png"));
    let o = bin().args(["--data", &fixture(), "--music", "off", "--fps", "5", "--progress", "--poster"])
        .arg(&png).arg("-o").arg(&mp4).output().unwrap();
    assert!(o.status.success());
    let err = String::from_utf8_lossy(&o.stderr);
    let lines: Vec<&str> = err.lines().collect();
    let poster_at = lines.iter().position(|l| *l == "poster ready").unwrap();
    let first_prog = lines.iter().position(|l| l.starts_with("progress ")).unwrap();
    assert!(poster_at < first_prog);
    assert_eq!(*lines.iter().rev().find(|l| l.starts_with("progress ")).unwrap(), "progress 481/481"); // ceil(96.1*5)
    assert_eq!(Pixmap::load_png(&png).unwrap().width(), 1080);
    assert!(mp4.exists());
}
```
In `src/github.rs` tests: `unknown_user_error` additionally asserts that `e.downcast_ref::<FetchError>()` is `Some(FetchError::NotFound(_))`. Add `rate_limited_graphql_error`, built from a fixture JSON `{"errors":[{"type":"RATE_LIMITED","message":"API rate limit exceeded"}]}`, which asserts `FetchError::RateLimited { .. }`.

- [ ] **Step 2: Run them and confirm they fail**

Run: `cargo test progress_and_poster_with_video rate_limited unknown_user`
Expected: FAIL (unknown flag `--progress`, and `FetchError` undefined).

- [ ] **Step 3: Implement**

- `github.rs`:
  - `Client::builder().timeout(Duration::from_secs(20))`.
  - `check_errors` returns `FetchError::NotFound` for the existing not-found branch, and `RateLimited { reset: None }` when any error has `type == "RATE_LIMITED"`.
  - `gql` maps HTTP 403/429 to `RateLimited { reset }`, with `reset` parsed from the `x-ratelimit-reset` header.
- `render.rs`: call `on_progress(end, frames)` after each chunk is written to ffmpeg.
- `main.rs`:
  - Add `--progress` (hidden) and `--poster <PNG>`. When `--poster` is set, call `render::still` before the video; with `--progress`, print `poster ready`.
  - Progress lines go to stderr with an explicit flush.
  - `main` maps `FetchError::NotFound` to exit 3, and `RateLimited` to exit 4 after printing `rate-limit-reset <n>` when known.

- [ ] **Step 4: Run tests and confirm they pass**

Run: `cargo test`
Expected: all pass, including the existing smoke tests.

- [ ] **Step 5: Commit**

`git commit -am "feat(cli): progress, poster and exit codes for the web service"`

---

### Task 2: Workspace + `reel-api` skeleton: config, validation, year rule, health

**Files:**
- Modify: `Cargo.toml` (add `[workspace] members = [".", "reel-api"]`, `resolver = "3"`)
- Create: `reel-api/Cargo.toml`, `reel-api/src/main.rs`, `reel-api/src/config.rs`, `reel-api/src/validate.rs`, `reel-api/src/lib.rs`

**Interfaces:**
- Produces in `reel_api::config`:
  - `pub struct Config`, with fields:
    - `bind: SocketAddr` (env `BIND`, default `0.0.0.0:8080`)
    - `data_dir: PathBuf` (`DATA_DIR`, default `/data`)
    - `render_cmd: Vec<String>` (`RENDER_CMD`, whitespace-split, default `commit-reel`)
    - `github_token: String` (`GITHUB_TOKEN`, required)
    - `turnstile_secret: String` (`TURNSTILE_SECRET`, required)
    - `turnstile_verify_url: String` (default `https://challenges.cloudflare.com/turnstile/v0/siteverify`)
    - `turnstile_hostname: String` (default `dfanso.github.io`)
    - `allowed_origins: Vec<String>` (`ALLOWED_ORIGINS`, comma list, default `https://dfanso.github.io`)
    - `render_timeout: Duration` (`RENDER_TIMEOUT_SECS`, default 180)
    - `max_queue: usize` (20)
    - `renders_per_hour: u32` (3)
    - `ttl: Duration` (24 h)
    - `data_cap_bytes: u64` (`DATA_CAP_GB`, default 20 GB)
  - `Config::from_env() -> anyhow::Result<Config>`. Never include the secrets in `Debug`; implement `Debug` manually with them redacted.
- Produces in `reel_api::validate`:
  - `pub fn login(s: &str) -> bool`
  - `pub fn music(s: &str) -> bool`
  - `pub fn render_year(today: chrono::NaiveDate) -> i32`
- Produces in `reel_api`:
  - `pub fn app(state: AppState) -> axum::Router`
  - `pub struct AppState`: `Clone`, wraps `Arc` internals; filled in by later tasks.
  - In this task the router has only `GET /api/health` → `200 "ok"`.

- [ ] **Step 1: Write failing tests** (`reel-api/src/validate.rs`)

```rust
#[test] fn logins() {
    for ok in ["a", "DFanso", "a-b", "a1-2b", &"x".repeat(39)] { assert!(login(ok), "{ok}"); }
    for bad in ["", "-a", "a-", "a--b", "a_b", "a.b", "ünï", &"x".repeat(40), "../etc", "a b"] { assert!(!login(bad), "{bad}"); }
}
#[test] fn musics() { for m in ["techno","acoustic","lofi","off"] { assert!(music(m)); } for m in ["", "Techno", "/etc/passwd", "x.mp3"] { assert!(!music(m)); } }
#[test] fn year_rule() {
    let d = |y, m, dd| chrono::NaiveDate::from_ymd_opt(y, m, dd).unwrap();
    assert_eq!(render_year(d(2027, 1, 31)), 2026);
    assert_eq!(render_year(d(2027, 2, 1)), 2027);
    assert_eq!(render_year(d(2026, 12, 6)), 2026);
}
```
Plus `tests/health.rs`, which builds `app(test_state())` and uses `tower::ServiceExt::oneshot` on `GET /api/health` to assert 200 with body `ok`. Define `test_state()` in `reel-api/src/testutil.rs` behind `#[cfg(any(test, feature = "testutil"))]`; later tasks extend it.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p reel-api`
Expected: compile errors (functions undefined).

- [ ] **Step 3: Implement** the signatures above. `login` is a hand-written char loop: track the previous char and reject `--`, a leading `-` and a trailing `-`.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test --workspace`
Expected: PASS. The existing CLI tests still pass.

- [ ] **Step 5: Commit**

`git commit -m "feat(api): reel-api crate with validation and health route"`

---

### Task 3: Per-IP rate limiter and Turnstile verifier

**Files:**
- Create: `reel-api/src/limit.rs`, `reel-api/src/turnstile.rs`

**Interfaces:**
- Produces:
  - `pub struct RateLimiter { per_hour: u32, .. }` with:
    - `new(per_hour: u32)`
    - `check(&self, ip: &str, now: Instant) -> Result<(), Duration>` (Err = retry-after; does **not** record)
    - `record(&self, ip: &str, now: Instant)`
  - A sliding window: per IP, a `VecDeque<Instant>` of the last hour, behind a `Mutex<HashMap<..>>`. Entries older than 1 h are pruned on each call.
  - `#[async_trait]`-free trait: `pub trait Verifier: Send + Sync + 'static { fn verify(&self, token: &str, ip: &str) -> BoxFuture<'_, bool>; }`
  - `pub struct CloudflareVerifier { client: reqwest::Client, secret, url, hostname }`. It POSTs form fields `secret`, `response`, `remoteip` (timeout 10 s) and returns `success == true && hostname == expected`. Any error returns false.
  - `pub struct FakeVerifier(pub bool)`, available under the testutil cfg.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn three_per_hour_then_retry_after() {
    let l = RateLimiter::new(3); let t = Instant::now();
    for i in 0..3 { assert!(l.check("1.1.1.1", t).is_ok()); l.record("1.1.1.1", t + Duration::from_secs(i)); }
    let wait = l.check("1.1.1.1", t + Duration::from_secs(10)).unwrap_err();
    assert!(wait <= Duration::from_secs(3600) && wait > Duration::from_secs(3500));
    assert!(l.check("2.2.2.2", t).is_ok());
    assert!(l.check("1.1.1.1", t + Duration::from_secs(3601)).is_ok());
}
```
`turnstile.rs`: run an axum stub server on `127.0.0.1:0` that returns `{"success":true,"hostname":"dfanso.github.io"}` and test that:
- `verify` returns true;
- a stub returning hostname `evil.example` makes `verify` return false;
- a stub that is not reachable returns false.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p reel-api limit turnstile`
Expected: FAIL (undefined).

- [ ] **Step 3: Implement** the interfaces above.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p reel-api`
Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat(api): per-IP rate limiter and Turnstile verifier"`

---

### Task 4: Job store: dedup, cache, queue limit

**Files:**
- Create: `reel-api/src/jobs.rs`

**Interfaces:**
- Produces:
  - `pub struct Key { login_lc: String, year: i32, music: String }`
  - `pub enum Status { Queued, Rendering, Done, Failed }`, serialized lower-case
  - `pub struct Job`, with fields:
    - `id: String` (32 hex chars from 16 random bytes, using `rand`)
    - `key: Key`
    - `login: String` (as typed; used in filenames)
    - `status: Status`
    - `progress: f32`
    - `poster_ready: bool`
    - `error: Option<&'static str>`
    - `finished_at: Option<Instant>`
    - `dir: PathBuf` (`data_dir/id`)
  - `pub struct Jobs`, behind `Mutex`, inside `AppState`, with:
    - `submit(&self, login: &str, year: i32, music: &str, now: Instant) -> Submit`
    - `get(&self, id: &str) -> Option<JobView>`
    - `next_queued(&self) -> Option<Job>`
    - `set_rendering`, `set_progress`, `set_poster_ready`, `finish_ok`, `finish_err(id, &'static str)`
    - `position(&self, id) -> Option<usize>` (1-based place in the queue; 0 while rendering)
    - `expire(&self, now, ttl) -> Vec<PathBuf>` (removes done or failed jobs older than ttl and returns their dirs)
  - `pub enum Submit`:
    - `Hit(JobView)`: done for this key within ttl
    - `InFlight(JobView)`: the same key is queued or rendering
    - `Full`: queue length ≥ max_queue
    - `New(JobView)`
  - `Submit` never touches the rate limiter. The HTTP layer decides on that (Task 6).
  - `pub struct JobView { id, status, position, progress, poster_ready, error }`, which derives `Serialize`.
  - A `tokio::sync::Notify` in `Jobs` wakes the worker on `New`.
  - A failed job does **not** satisfy `Hit`. A later submit for its key creates a new job.

- [ ] **Step 1: Write failing tests**

```rust
#[test] fn dedup_is_case_insensitive() {
    let j = jobs(20); let now = Instant::now();
    let a = j.submit("DFanso", 2026, "techno", now);
    let b = j.submit("dfanso", 2026, "techno", now);
    assert!(matches!(a, Submit::New(_)));
    assert!(matches!(b, Submit::InFlight(ref v) if v.id == id_of(&a)));
    assert!(matches!(j.submit("dfanso", 2026, "lofi", now), Submit::New(_)));
}
#[test] fn cache_hit_after_done_until_ttl() { /* finish_ok, then submit → Hit; expire(now+25h) returns the dir; submit → New */ }
#[test] fn failed_job_is_not_cached() { /* finish_err, then submit same key → New */ }
#[test] fn queue_full_at_20() { /* 20 distinct logins → New; 21st → Full; positions are 1..=20 in order */ }
```

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p reel-api jobs`
Expected: FAIL.

- [ ] **Step 3: Implement** the interfaces above.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p reel-api`
Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat(api): in-memory job store with dedup, cache and queue limit"`

---

### Task 5: Render worker: subprocess, progress, timeout, GitHub cooldown

**Files:**
- Create: `reel-api/src/worker.rs`, `reel-api/tests/fake-render.sh` (executable)

**Interfaces:**
- Consumes: the Task 1 CLI contract, plus `Jobs` and `Config` from Tasks 2 and 4.
- Produces:
  - `pub async fn run_worker(state: AppState)`: a loop that waits on `Notify` and takes `next_queued`.
  - `pub struct Cooldown(Mutex<Option<Instant>>)` on `AppState`, with `active(now) -> bool` and `set_until(Instant)`.
  - The command line: `render_cmd[0] render_cmd[1..] --user <login> --year <y> --music <m> --progress --poster <dir>/poster.png -o <dir>/video.mp4`.
  - The child process:
    - Env is cleared, except `PATH`, `HOME=/tmp` and `GITHUB_TOKEN`.
    - Cwd is the image's app dir (`/app`, or `CARGO_MANIFEST_DIR/..` in tests), so the music presets resolve.
    - Spawned with `process_group(0)`.
  - On timeout, send SIGKILL to the whole process group (`libc::killpg`), then reap the child.
  - Stderr parsing:
    - `poster ready` → `set_poster_ready`
    - `progress a/b` → `set_progress(a/b)`
    - Every line is logged at debug level, with the token never present.
  - Exit mapping:
    - `0` with both files present → `finish_ok`
    - `3` → `"user not found"`
    - `4` → `"busy, try again in a few minutes"` plus cooldown until `rate-limit-reset`, or 15 min if no reset was printed
    - Anything else, or a timeout → `"render failed"`
  - On failure, remove the job dir (including `.part` files).

`fake-render.sh` behaviour, selected by `FAKE_MODE` env (passed through for tests only, via a `Config.extra_env` test hook):
- default: write `poster.png` (copy `fixtures/avatar.jpg` bytes; content doesn't matter), print `poster ready`, print `progress 1/2` and `progress 2/2`, write the `-o` file, exit 0
- `notfound`: exit 3
- `ratelimit`: print `rate-limit-reset <now+60>`, exit 4
- `hang`: write `<out>.part`, then `sleep 30` with a child `sleep 30` (proves the group kill)

- [ ] **Step 1: Write failing tests** (`reel-api/tests/worker.rs`, tokio tests using the fake script and `render_timeout` = 2 s)

- `ok_job_finishes_with_progress_and_poster`: status `Done`, `progress == 1.0`, `poster_ready`, `video.mp4` exists.
- `notfound_maps_to_generic_error`: `error == Some("user not found")`.
- `ratelimit_sets_cooldown`: cooldown is active, and the error is `"busy, try again in a few minutes"`.
- `timeout_kills_and_cleans`: `Failed`/`"render failed"` within 5 s; the job dir is gone; `pgrep -f "sleep 30"` finds no process from this test (match a unique marker argument); a following ok job completes.

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p reel-api --test worker`
Expected: FAIL.

- [ ] **Step 3: Implement** the interfaces above.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test -p reel-api`
Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat(api): subprocess render worker with timeout and cooldown"`

---

### Task 6: HTTP routes, CORS, body limit, sweeper

**Files:**
- Modify: `reel-api/src/lib.rs`, `reel-api/src/main.rs`
- Create: `reel-api/src/routes.rs`, `reel-api/src/sweep.rs`
- Test: `reel-api/tests/api.rs`

**Interfaces:**
- Consumes: Tasks 2–5.
- Routes:
  - `POST /api/jobs`
    - JSON `{login, music, turnstile_token}`. Unknown fields are rejected; bodies over 2 KB get 413 via `RequestBodyLimitLayer::new(2048)`.
    - Order of checks, which is the accounting the spec fixes:
      1. Validation fails → 400 `invalid username` / `invalid music`.
      2. Turnstile fails → 403 `verification failed, please retry`.
      3. `Hit` → 200 `{id, status:"done"}`; `InFlight` → 202 view. Neither is counted.
      4. Cooldown active → 503 `busy…`.
      5. `limiter.check` fails → 429 with `Retry-After: <secs>` and `too many renders…`.
      6. `Full` → 503 `busy…`.
      7. `New` → `limiter.record`, then 202 `{id, status, position}`.
    - Client IP: the `CF-Connecting-IP` header, else the peer address (`ConnectInfo`).
    - Year: `validate::render_year(Utc::now().date_naive())`.
    - Errors are JSON `{"error": "<string>"}`.
  - `GET /api/jobs/{id}`: the `JobView` JSON (`status`, `position`, `progress`, `poster_ready`, `error`), or 404 `job not found or expired`.
  - `GET /api/jobs/{id}/video` and `/poster`:
    - 404 if the job is unknown.
    - 409 `not ready` if the file isn't ready: video until `Done`, poster until `poster_ready`.
    - Otherwise serve it with `tower_http::services::ServeFile` (range support for `<video>`), plus `Content-Disposition: attachment; filename="{login}-{year}.mp4"` or `"{login}-{year}-poster.png"`.
  - CORS: `CorsLayer` allowing `allowed_origins`, plus a predicate for `http://localhost:*` and `http://127.0.0.1:*`; methods GET and POST; header `content-type`; expose `retry-after`.
- Sweeper:
  - `pub async fn run_sweeper(state: AppState)`, every 10 min:
    - `jobs.expire(now, ttl)`, then delete those dirs;
    - then, if `du(data_dir) > data_cap_bytes`, delete finished-job dirs oldest first (and drop those jobs) until under the cap.
  - At startup, `main` deletes every entry inside `data_dir`, because the jobs from before the restart are gone.
- `main.rs`: load config, wipe `data_dir`, spawn the worker and sweeper, then serve with `into_make_service_with_connect_info::<SocketAddr>()`. Logging uses `tracing_subscriber` with an env filter, default `info`.

- [ ] **Step 1: Write failing tests** (`reel-api/tests/api.rs`; real server on `127.0.0.1:0`, fake renderer, `FakeVerifier`, reqwest client)

- `post_poll_download_happy_path`: POST → 202. Poll until done. GET video → 200, `content-type: video/mp4` and the attachment filename `DFanso-<year>.mp4`. GET poster → `image/png`.
- `real_cli_end_to_end` (skipped without ffmpeg): `RENDER_CMD = "<target>/debug/commit-reel --data fixtures/sample.json --fps 2"`, music `off`. The poster decodes as 1080×1920.
- `fourth_render_from_same_ip_is_429_but_cache_hit_is_free`: 3 distinct logins from `CF-Connecting-IP: 9.9.9.9` → 202. The 4th → 429 with a `Retry-After` header. Re-POSTing a finished login → 200 even after the limit is hit. A different IP → 202.
- `turnstile_failure_is_403_and_not_counted`: verifier false → 403. Then 3 posts with the verifier true all → 202.
- `bad_input_is_400`: `"a--b"` → 400 `invalid username`; music `"/etc/passwd"` → 400 `invalid music`; a 3 KB body → 413.
- `unknown_job_404` and `download_before_done_is_409` (use `hang` mode, then GET video → 409).
- `cors_allows_pages_origin_only`: preflight from `https://dfanso.github.io` → ACAO echoed; from `https://evil.example` → no ACAO header.
- `sweeper_removes_expired_and_enforces_cap` (unit test in `sweep.rs`, ttl 0 and a 1-byte cap).

- [ ] **Step 2: Run and confirm they fail**

Run: `cargo test -p reel-api --test api`
Expected: FAIL.

- [ ] **Step 3: Implement** the interfaces above.

- [ ] **Step 4: Run and confirm they pass**

Run: `cargo test --workspace && cargo clippy --workspace -- -D warnings`
Expected: PASS, with no warnings.

- [ ] **Step 5: Commit**

`git commit -m "feat(api): job routes, CORS, body limit and sweeper"`

---

### Task 7: Free music replacements (controller task; downloads are untrusted data)

**Files:**
- Add: `assets/music/techno-house.mp3`, `assets/music/acoustic-indie.mp3`, `assets/music/chill-lofi.mp3` (the **new** CC0 or CC BY tracks, under the same names so `music.rs` is unchanged)
- Create: `assets/music/CREDITS.md`
- Modify: `.gitignore` (drop `/assets/music/*.mp3`), `README.md` (music section and attribution)

- [ ] **Step 1:** Move the old git-wrapped files out of the repo to `~/commit-reel-old-music/`, so they can never be committed. Verify with `git status`: nothing under assets/music is tracked yet.
- [ ] **Step 2:** Collect 2–4 candidates per preset into a fresh empty dir `/tmp/music-cand/<preset>/`. Use the spec's sources: Open Lo-Fi (CC0), Twelvety9 (CC0), incompetech (CC BY 4.0), FMA and ccMixter (CC0/CC BY). For each, save the licence page URL and verify the licence text on that page.
- [ ] **Step 3:** Run the design-time librosa analysis (via `uvx`, script kept outside the download dir, files passed as arguments) and pick the closest to each target:
  - techno ≈129 BPM, minor, bright
  - acoustic ≈123 BPM, major
  - lofi ≈89 BPM, mellow
  - each at least 60 s long
- [ ] **Step 4:** Transcode or trim if needed (`ffmpeg -i in -t 120 -c:a libmp3lame -b:a 192k`) so each file is ≤ 5 MB, and copy them into `assets/music/` under the three names.
- [ ] **Step 5:** Write `CREDITS.md`, one table row per track: preset, title, artist, source URL, licence, measured BPM and key. Add the README attribution lines for any CC BY track.
- [ ] **Step 6:** Verify:
  - `cargo run --release -- --data fixtures/sample.json --music lofi -o /tmp/t.mp4`, then `ffprobe` shows an AAC stream and a duration of about 96 s.
  - `git status` shows only the 3 new MP3s, CREDITS, .gitignore and README.
  - Compare `sha256sum` of each new file against the old ones in `~/commit-reel-old-music/`: all must differ.
- [ ] **Step 7: Commit**

`git commit -m "feat: bundle free CC0/CC BY music presets with credits"`

---

### Task 8: Frontend on GitHub Pages (Opus subagent; mockup sign-off gate)

**Files:**
- Create: `web/index.html`, `web/style.css`, `web/app.js`, `web/config.js`
- Create: `.github/workflows/pages.yml`

**Interfaces:**
- Consumes: the Task 6 API.
- `web/config.js`: `window.REEL_CONFIG = { apiBase: "https://wrapped.dfanso.dev", turnstileSiteKey: "<filled at Task 9 gate>" }`.
- `app.js`:
  - Turnstile in explicit render mode. After every POST response, success or not, call `turnstile.reset()`. Submit stays disabled until the token callback fires.
  - Polls `GET /api/jobs/{id}` every 2 s:
    - `queued` → "Position N in queue"
    - `rendering` → a progress bar from `progress`
    - when `poster_ready`, show the poster `<img>` and **Download poster**
    - `done` → `<video controls playsinline>` preview and **Download video**
    - `failed` or 404 → show the message and a **Try again** button, which needs a fresh Turnstile token
  - Downloads use `<a href=".../video" download>`, because the API sets the attachment filename.
- Styling as in the spec: black background, lime/pink/lavender accents, Archivo display and JetBrains Mono labels from Google Fonts, music picker for techno / acoustic / lofi / off.
- Footer: "Inspired by the style of git-wrapped.com; not affiliated", the music credits from CREDITS.md and a repo link.
- `pages.yml`: on push to `main` with paths `web/**`, run `actions/upload-pages-artifact` (path `web`) and `actions/deploy-pages`, with permissions `pages: write` and `id-token: write`.

- [ ] **Step 1:** The Opus subagent builds a static mockup (`web/` with mocked states, switchable via `?state=idle|queued|rendering|done|error`). It takes Playwright screenshots at 390 px and 1280 px for each state.
- [ ] **Step 2: GATE: user signs off the mockup screenshots.** Iterate until approved.
- [ ] **Step 3:** Wire it to the real API, run against a local reel-api (Task 6 binary with the fake renderer, `ALLOWED_ORIGINS` including the local server origin) and Turnstile's test keys: site key `1x00000000000000000000AA` with secret `1x0000000000000000000000000000000AA` (always passes).
- [ ] **Step 4:** Playwright checks:
  - happy path to both download buttons;
  - `retry_uses_fresh_token`: force a failure (`FAKE_MODE=notfound`), click Try again, and assert that the second POST body's `turnstile_token` differs from the first, or that a reset was called (count it with a stub `turnstile` object);
  - a 404 during polling shows "job not found or expired" plus Try again;
  - no horizontal scroll at 390 px.
- [ ] **Step 5: Commit**

`git commit -m "feat(web): GitHub Pages frontend and deploy workflow"`

---

### Task 9: Container image, compose and deploy docs

**Files:**
- Create: `deploy/Dockerfile`, `deploy/compose.yml`, `deploy/README.md`, `.dockerignore`

**Interfaces:**
- `Dockerfile`:
  - Stage 1 is `rust:1-bookworm`: `cargo build --release --workspace`.
  - Stage 2 is `debian:bookworm-slim` with `ffmpeg` and `ca-certificates`, and user `reel` with uid 10001. It contains `/app/commit-reel`, `/app/reel-api` and `/app/assets/music/*.mp3`; `WORKDIR /app`; `ENV RENDER_CMD=/app/commit-reel DATA_DIR=/data`; `USER 10001`; `CMD ["/app/reel-api"]`.
  - Docker `HEALTHCHECK` is omitted, because there is no curl in the image. Compose waits on nothing.
- `.dockerignore`: `target`, `reference`, `out`, `*.mp4`, `.git`.
- `compose.yml` (project `commit-reel`):
  - `reel-api`:
    - `build: {context: .., dockerfile: deploy/Dockerfile}`, `env_file: /opt/commit-reel/.env`
    - `read_only: true`, `tmpfs: ["/tmp:size=256m"]`
    - `volumes: ["/srv/share/commit-reel/data:/data"]`
    - `user: "10001:10001"`, `cap_drop: [ALL]`, `security_opt: ["no-new-privileges:true"]`
    - `mem_limit: 2g`, `cpus: 6`
    - logging json-file `max-size: 10m`, `max-file: "3"`
    - **no `ports:`**; network `reel`
  - `cloudflared-reel`:
    - `image: cloudflare/cloudflared:2026.12.0`
    - `command: tunnel --no-autoupdate run --token ${TUNNEL_TOKEN}` (`TUNNEL_TOKEN` from `.env`)
    - `read_only: true`, same `cap_drop`, `security_opt` and logging
    - network `reel`; `depends_on: [reel-api]`
  - Network `reel`: bridge, `internal: false` (cloudflared needs egress).
  - The ingress `wrapped.dfanso.dev → http://reel-api:8080` is configured on the tunnel itself (Task 10).
- `deploy/README.md`:
  - `.env` keys: `GITHUB_TOKEN`, `TURNSTILE_SECRET`, `TUNNEL_TOKEN`, `ALLOWED_ORIGINS`
  - the `mkdir -p /srv/share/commit-reel/data && chown 10001:10001` step
  - the up/down commands and the rollback commands from the spec
  - the free-plan edge rule as configured

- [ ] **Step 1:** Build locally: `docker build -f deploy/Dockerfile -t commit-reel:test .`. Expected: success.
- [ ] **Step 2:** Run it locally with a temp data dir owned by 10001, `RENDER_CMD="/app/commit-reel --data /app/fixtures/sample.json --fps 2"` (copy `fixtures/sample.json` into the image only in this local test via `-v`), `read_only` and `cap_drop`, and a published `-p 127.0.0.1:18080:8080` **for the local test only**. Then curl `/api/health` and expect `ok`. Use Turnstile test secret `1x0000000000000000000000000000000AA` to POST a job and download both files.
- [ ] **Step 3:** `docker compose -f deploy/compose.yml config` validates. `grep -n "ports:" deploy/compose.yml` returns nothing.
- [ ] **Step 4: Commit**

`git commit -m "feat(deploy): hardened image, compose and deploy guide"`

---

### Task 10: Live deploy on acer (controller; gated on user secrets; rollback ready)

Nothing outside the new `commit-reel` project, tunnel and DNS record is changed.

- [ ] **Step 1: GATE: the user provides:**
  - a Turnstile widget for hostname `dfanso.github.io`: the site key (public) and the secret, pasted with `! ` into the acer `.env`, never into chat logs if avoidable;
  - a no-scope GitHub token.
  - The site key goes into `web/config.js`; commit it.
- [ ] **Step 2:** On the laptop:
  - `cloudflared tunnel create commit-reel`
  - `cloudflared tunnel route dns commit-reel wrapped.dfanso.dev`
  - ingress `wrapped.dfanso.dev → http://reel-api:8080` plus a catch-all `http_status:404`, set via a locally-managed config (`cloudflared tunnel ingress validate`)
  - Then choose the run mode: a token (`cloudflared tunnel token commit-reel` → `TUNNEL_TOKEN` in acer `.env`) with the ingress pushed as remote config, **or** the credentials JSON plus `config.yml` mounted read-only. Record which one in `deploy/README.md`.
  - Verify with `cloudflared tunnel list`: the two existing tunnels are still there and unchanged.
- [ ] **Step 3:** On acer:
  - `mkdir -p /opt/commit-reel /srv/share/commit-reel/data && chown 10001:10001 /srv/share/commit-reel/data`
  - rsync the repo (excluding `target`, `reference`, `.git`) to `/opt/commit-reel/src`
  - write `.env` with mode 600
  - `docker compose -p commit-reel -f deploy/compose.yml up -d --build`
  - `docker ps` shows the old containers still running and untouched.
- [ ] **Step 4:** Smoke test:
  - `curl -s https://wrapped.dfanso.dev/api/health` → `ok`
  - `curl -s -o /dev/null -w '%{http_code}' -X POST https://wrapped.dfanso.dev/api/jobs -H 'content-type: application/json' -d '{"login":"x","music":"off","turnstile_token":"bad"}'` → `403`
- [ ] **Step 5: GATE: the user enables GitHub Pages** (Settings → Pages → Source: GitHub Actions) and adds the edge rule in the dashboard. Free-plan nearest equivalent: one rule on `http.host eq "wrapped.dfanso.dev" and http.request.uri.path eq "/api/jobs" and http.request.method eq "POST"`, 5 requests / 10 s per IP, block for 10 s. Also Bot Fight Mode on. Record the final values in `deploy/README.md`.
- [ ] **Step 6:** Push and merge (user-approved PR flow), so Pages deploys. Do one real render of `DFanso` from `https://dfanso.github.io/commit-reel/` and download both files. Confirm the files sit under `/srv/share/commit-reel/data/<id>/` and that `df /` shows no growth beyond the image.
- [ ] **Step 7:** Rollback, documented and dry-checked:
  - `docker compose -p commit-reel down`
  - `cloudflared tunnel route dns` removal: delete the `wrapped` CNAME in the dashboard
  - `cloudflared tunnel delete commit-reel`
  - `rm -rf /srv/share/commit-reel`
