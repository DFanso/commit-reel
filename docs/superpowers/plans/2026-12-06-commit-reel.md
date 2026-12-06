# commit-reel Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** A Rust CLI that turns a GitHub user's year into a ~98 s 1080×1920 MP4 replaying the git-wrapped.com story (minus the unwanted parts), with selectable music.

**Architecture:** Pure functions build one SVG string per frame from a `Stats` value and a time `t`. `resvg` rasterises frames in parallel with `rayon`, and the raw RGBA frames are piped in order into `ffmpeg` together with the music track. GitHub data comes from GraphQL. It can also be loaded from or dumped to JSON, so the tool runs offline.

**Tech Stack:** Rust stable, resvg 0.50 (usvg + tiny-skia), rayon 1.12, clap 4 (derive), reqwest 0.13 (blocking, json, rustls), serde/serde_json, chrono 0.4, base64 0.23, ttf-parser 0.25, anyhow; system `ffmpeg`.

**Spec:** `docs/superpowers/specs/2026-12-06-commit-reel-design.md`. Read it first. `reference/site-story.mp4` (local, gitignored) is the authority for timing and on-screen wording; `docs/reference/` holds the committed stills.

## Global Constraints

- Output 1080×1920, 30 fps default, H.264 `yuv420p` + AAC 192k, `-movflags +faststart`.
- Pure Rust plus `ffmpeg` on PATH. No Node or browser. A clear error if `ffmpeg` is missing.
- Token order: `--token`, then `GITHUB_TOKEN`, then `gh auth token`.
- Fonts are bundled with `include_bytes!` from `assets/fonts/`, with their OFL licence files: Archivo (variable), Inter (variable), JetBrains Mono (600). The upstream source is the google/fonts GitHub repo.
- Never commit `assets/music/*.mp3` or `reference/` (both are already in `.gitignore`).
- Header label text is `YEAR IN CODE`. No "git-wrapped.com", "Creem", ad, or UI-control elements anywhere.
- Palette: lime `#d4ff3a`, green `#39d353`, blue `#2f3bff`, pink `#ff4fb0`, orange `#ff6a1f`, lavender `#c9b8ff`, black `#0b0b0b`, cream `#f3f1ec`.
- Slide durations (s): year 4.5, intro 6.0, streak/commits/month/day/stars/languages 12.6 each, summary 10.0. Total 96.1 s; transitions overlap the slide boundaries and add no time.
- Every commit message ends with `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>` (the user asked for this in this repo).

## Review Focus

1. **A user with zero activity** (new account: no contributions, no repos, no stars). Expect every slide to render zeros or "—" with no panic and no NaN in the SVG. Tests: Task 2 `empty_calendar`, Task 11 `all_slides_parse_for_empty_stats`.
2. **The current, unfinished year.** The range is clamped to today, the average divides by days elapsed, and future grid cells are blank. Tests: Task 2 `average_uses_days_elapsed`, Task 3 `year_range_clamps_to_today`.
3. **Long or special text** (name `Tom & "Jerry" <dev>`, emoji, language names like `Common Workflow Language`, logins up to 39 chars). Expect XML-escaped output and text that shrinks to fit its box instead of overflowing. Tests: Task 1 `escape_xml`, Task 1 `fit_font_size_shrinks`, Task 11 `all_slides_parse_for_extreme_stats`.
4. **Big or few numbers** (2,500,000 stars, 1–4 languages, a 365-day streak). Expect grouped digits that fit, rank rows only for the languages that exist, and percentages that sum to 100. Tests: Task 2 `language_percentages_sum_to_100`, Task 2 `fewer_than_five_languages`, Task 11 extreme fixture.
5. **A missing environment piece** (no ffmpeg, no preset MP3, no token, an unknown user). Expect a one-line actionable error and a non-zero exit, with no partial MP4 left behind. Tests: Task 5 `missing_preset_errors_with_hint`, Task 3 `unknown_user_error`, Task 5 `ffmpeg_missing_message`.

---

## File Structure

```
Cargo.toml
assets/fonts/            Archivo[wdth,wght].ttf, Inter[opsz,wght].ttf, JetBrainsMono[wght].ttf, OFL-*.txt
src/main.rs              CLI parsing + orchestration only
src/fonts.rs             fontdb with bundled fonts; text measurement + fit
src/svg.rs               SVG string helpers (escape, rect, text, group/transform)
src/anim.rs              easing, lerp, clamp01, count-up formatting
src/stats.rs             Stats (serde) + pure computations from RawData
src/github.rs            GraphQL queries → RawData; avatar download; token resolution
src/timeline.rs          Slide enum, durations, frame → SlideTime
src/scene.rs             compose chrome + slide(s) + transition → full SVG
src/slides/mod.rs        dispatch Slide → fn(&Stats, local_t) -> String
src/slides/{year,intro,streak,commits,month,day,stars,languages,summary}.rs
src/render.rs            rasterise, parallel chunks, ffmpeg pipe, still PNG
src/music.rs             --music resolution
fixtures/sample.json     realistic Stats (DFanso-like numbers, tiny avatar)
fixtures/empty.json      zero-activity Stats
fixtures/extreme.json    long/special names, huge numbers, 2 languages
fixtures/graphql_*.json  canned API responses for github.rs tests
tests/smoke.rs           CLI end-to-end against fixtures
README.md
```

Every slide module exposes `pub fn render(s: &Stats, t: f32) -> String`. It returns an SVG fragment drawn in 1080×1920 space, where `t` is seconds into the slide, starting at 0.

---

### Task 1: Scaffold, fonts, SVG helpers, rasterise

**Files:**
- Create: `Cargo.toml`, `src/main.rs` (stub), `src/fonts.rs`, `src/svg.rs`, `src/render.rs` (only `rasterize` for now), `assets/fonts/*`

**Interfaces:**
- Produces:
  - `fonts::db() -> &'static Arc<usvg::fontdb::Database>` (built once via `OnceLock`)
  - `fonts::Family::{Display, Body, Mono}` with `.css_name() -> &'static str` ("Archivo", "Inter", "JetBrains Mono")
  - `fonts::measure(text: &str, fam: Family, weight: u16, stretch_pct: f32, size: f32) -> f32` (advance width in px, using ttf-parser with variation coords applied)
  - `fonts::fit(text: &str, fam: Family, weight: u16, stretch_pct: f32, max_size: f32, max_width: f32) -> f32` (the largest size ≤ max_size whose width fits)
  - `svg::esc(&str) -> String`, `svg::doc(body: &str) -> String` (wraps in `<svg width=1080 height=1920 viewBox=...>`), `svg::rect(x,y,w,h,rx,fill) -> String`, `svg::text(x,y,&TextStyle,content) -> String`, `svg::group(transform: &str, opacity: f32, body: &str) -> String`
  - `svg::TextStyle { family: Family, weight: u16, stretch: f32, size: f32, fill: String, anchor: Anchor, letter_spacing: f32, stroke: Option<(String, f32)> }` (stroke is used for outlined text)
  - `render::rasterize(svg: &str) -> anyhow::Result<tiny_skia::Pixmap>`

- [ ] **Step 1:** `cargo init --name commit-reel`. Add dependencies with `cargo add resvg@0.50 rayon clap -F clap/derive reqwest -F reqwest/blocking,reqwest/json,reqwest/rustls-tls --no-default-features serde -F serde/derive serde_json chrono -F chrono/serde base64 ttf-parser anyhow`.
- [ ] **Step 2:** Download the fonts and licences from `https://github.com/google/fonts/raw/main/ofl/{archivo,inter,jetbrainsmono}/` into `assets/fonts/`.
- [ ] **Step 3: Write failing tests** in `svg.rs` and `fonts.rs`:
  - `escape_xml`: `esc("Tom & \"J\" <x>") == "Tom &amp; &quot;J&quot; &lt;x&gt;"`
  - `fit_font_size_shrinks`: `fit("Common Workflow Language", Display, 800, 125.0, 120.0, 600.0) < 120.0`, and `measure` at the returned size ≤ 600.0
  - `wide_is_wider`: `measure("Wed", Display, 800, 125.0, 100.0) > measure("Wed", Display, 800, 100.0, 100.0)`. This proves the variable `wdth` axis is applied.
  - `render.rs` `variable_axes_render`: rasterise two SVGs with the text "WWWW", one with `font-stretch="125%"` and one at 100%. The count of dark pixels must differ by more than 10%.
- [ ] **Step 4:** Run `cargo test` and confirm the tests fail.
- [ ] **Step 5:** Implement. In `svg::text`, emit `font-family`, `font-weight`, `font-stretch="{stretch}%"`, and `font-variation-settings="'wdth' {stretch}, 'wght' {weight}"`. **If `variable_axes_render` still fails** (resvg ignores the axes), generate static instances with `uvx fonttools varLib.instancer "assets/fonts/Archivo[wdth,wght].ttf" wdth=125 wght=800 -o assets/fonts/Archivo-ExpandedExtraBold.ttf` (also wght=900 Black, and wdth=100 wght=700 Bold). Register each under a distinct family name, map `(Display, weight, stretch)` to the nearest instance, and adjust the test to compare instances. Note which path you took in the commit message.
- [ ] **Step 6:** Run `cargo test` and confirm everything passes.
- [ ] **Step 7:** Commit with the message `feat: scaffold with bundled fonts, svg helpers, rasterizer`.

### Task 2: Stats model and computations

**Files:**
- Create: `src/stats.rs`, `fixtures/sample.json`, `fixtures/empty.json`, `fixtures/extreme.json`

**Interfaces:**
- Produces:
  - `RawData { login, name: Option<String>, avatar: Vec<u8>, year: i32, today: NaiveDate, days: Vec<Day>, repos: Vec<Repo> }`
  - `Day { date: NaiveDate, count: u32, level: u8 /*0..=4*/ }`
  - `Repo { stars: u32, languages: Vec<(String, u64)> }` (owned, non-fork, public only, already filtered by github.rs)
  - `Stats` (Serialize/Deserialize; avatar as base64 via `#[serde(with=...)]`):
    `login, display_name, year, avatar: Vec<u8>, commits: u32, avg_per_day: f32, streak: Streak { days: u32, start: Option<NaiveDate>, end: Option<NaiveDate> }, months: [u32; 12], peak_month: Option<PeakMonth { index: usize, total: u32, days: u32 }>, weekdays: [u32; 7] /*Mon..Sun*/, best_weekday: Option<(usize, u32)>, stars: u32, languages: Vec<Lang { name, pct: f32 }> /*≤5*/, grid: Vec<[u8; 7]> /*weeks of levels; 255 = outside range*/, power: &'static str → String`
  - `Stats::from_raw(raw: &RawData) -> Stats`
  - `Stats::load(path) -> Result<Stats>`, `Stats::save(&self, path) -> Result<()>`
  - `power_tier(contribs: u32) -> &'static str`: <100 "Warming Up", <500 "Shipping", <2000 "Grinder", <5000 "Machine", otherwise "God Mode"

- [ ] **Step 1: Write failing tests** (in-module, built from small hand-made `RawData`):
  - `longest_streak_with_dates`: counts `[1,1,0,1,1,1,0]` starting 2026-01-01 give `days == 3`, start 01-04, end 01-06
  - `empty_calendar`: no days and no repos give commits 0, avg 0.0 (not NaN), streak 0 with `None` dates, `peak_month None`, `best_weekday None`, languages empty, power "Warming Up"
  - `monthly_and_peak`: July total largest → `peak_month == Some(PeakMonth{index:6,total,days:31})`
  - `best_weekday_monday_first`: counts on 2026-01-07 (a Wednesday) dominate → `best_weekday.unwrap().0 == 2`
  - `average_uses_days_elapsed`: year 2026, today 2026-01-10, 100 contributions → `avg_per_day == 10.0`
  - `language_percentages_sum_to_100`: 7 languages across repos give exactly 5 entries; their pct values sum within 0.01 of 100. Percentages are computed over all bytes and the top 5 are rescaled to sum to 100 (my call, so the summary bar fills completely). Ordering is by bytes descending.
  - `fewer_than_five_languages`: 2 languages give 2 entries
  - `stats_json_roundtrip`: `save` then `load` returns an equal value, including the avatar bytes
  - `power_tiers`: 99 → "Warming Up", 100 → "Shipping", 5000 → "God Mode"
- [ ] **Step 2:** Run `cargo test stats` and confirm the tests fail.
- [ ] **Step 3:** Implement `stats.rs`. `display_name` is the first whitespace-separated word of `name`, falling back to `login`. Grid weeks start on Sunday, matching GitHub's calendar.
- [ ] **Step 4:** Write the fixtures by hand with a small serde test helper you then delete, or write the JSON directly. `sample.json` uses commits 10717, streak 73 (Apr 16 → Jun 27), peak July 1899/31, best Wednesday 1898, stars 168, languages TypeScript 55 / Rust 30 / C++ 5 / Go 5 / Swift 5, power "God Mode", a full-year grid and a 64×64 PNG avatar. `extreme.json` uses name `Tom & "Jerry" <dev> 🚀`, a 39-char login, stars 2500000, streak 365, languages `Common Workflow Language` 80 / `Jupyter Notebook` 20. `empty.json` has everything zero.
- [ ] **Step 5:** Run `cargo test` and confirm everything passes.
- [ ] **Step 6:** Commit with the message `feat: stats model and computations`.

### Task 3: GitHub fetch

**Files:**
- Create: `src/github.rs`, `fixtures/graphql_user.json`, `fixtures/graphql_repos_p1.json`, `fixtures/graphql_repos_p2.json`, `fixtures/graphql_notfound.json`

**Interfaces:**
- Consumes: `RawData`, `Day`, `Repo` (Task 2)
- Produces:
  - `github::resolve_token(flag: Option<String>) -> Result<String>`
  - `github::year_range(year: i32, today: NaiveDate) -> (NaiveDate, NaiveDate)`
  - `github::fetch(login: &str, year: i32, token: &str, today: NaiveDate) -> Result<RawData>`
  - Pure parsers (the testable seam): `parse_user(json: &serde_json::Value) -> Result<(String, Option<String>, String /*avatar url*/, Vec<Day>)>` and `parse_repos_page(json) -> Result<(Vec<Repo>, Option<String> /*endCursor if hasNextPage*/)>`

Queries: (1) `user(login){ login name avatarUrl(size:400) contributionsCollection(from,to){ contributionCalendar{ weeks{ contributionDays{ date contributionCount contributionLevel }}}}}`; (2) paginated `repositories(first:100, after, ownerAffiliations:OWNER, isFork:false, privacy:PUBLIC){ pageInfo{hasNextPage endCursor} nodes{ stargazerCount languages(first:10, orderBy:{field:SIZE,direction:DESC}){ edges{ size node{name} }}}}`. The level enum maps NONE…FOURTH_QUARTILE to 0..=4. Send the header `User-Agent: commit-reel`.

- [ ] **Step 1: Write failing tests:**
  - `parses_user_fixture`: the login, the name, and the count of days in the fixture, with the first day's level mapped correctly
  - `paginates_repos`: p1 returns a cursor, p2 returns `None`; combined repo count is correct
  - `unknown_user_error`: `graphql_notfound.json` (`{"data":{"user":null},"errors":[{"type":"NOT_FOUND"...}]}`) gives an error whose message contains `GitHub user 'x' not found`
  - `year_range_clamps_to_today`: `year_range(2026, 2026-12-06) == (2026-01-01, 2026-12-06)`; `year_range(2025, 2026-12-06) == (2025-01-01, 2025-12-31)`
- [ ] **Step 2:** Run `cargo test github` and confirm the tests fail.
- [ ] **Step 3:** Implement. `resolve_token` runs `gh auth token` via `std::process::Command` as the last fallback. If no token is found, the error reads `no GitHub token: pass --token, set GITHUB_TOKEN, or run 'gh auth login'`.
- [ ] **Step 4:** Run `cargo test` and confirm everything passes.
- [ ] **Step 5:** Commit with the message `feat: GitHub GraphQL fetch`.

### Task 4: Animation helpers and timeline

**Files:**
- Create: `src/anim.rs`, `src/timeline.rs`

**Interfaces:**
- Produces:
  - `anim::{clamp01, lerp, ease_out_cubic, ease_in_out_cubic, ease_out_back, spring}`, all `fn(f32)->f32` (lerp takes `(a,b,t)`)
  - `anim::prog(t: f32, start: f32, dur: f32) -> f32`: clamped 0..1 progress of a beat
  - `anim::count(value: u32, p: f32) -> String`: thousands-grouped value of `round(value * ease_out_cubic(p))`
  - `timeline::Slide::{Year, Intro, Streak, Commits, Month, Day, Stars, Languages, Summary}` with `ALL: [Slide; 9]` and `duration(self) -> f32` (Global Constraints values)
  - `timeline::TRANSITION: f32 = 0.7`
  - `timeline::total() -> f32`
  - `timeline::at(t: f32) -> SlideTime { slide: Slide, local: f32, index: usize, progress: f32 /*0..1 of the slide*/, transition: Option<(Slide /*next*/, f32 /*0..1*/)> }`. The transition is active during the last `TRANSITION` seconds of each slide except Summary.

- [ ] **Step 1: Write failing tests:**
  - `count_groups_digits`: `count(10717, 1.0) == "10,717"`, `count(10717, 0.0) == "0"`
  - `ease_bounds`: every easing maps 0→0 and 1→1 (within 1e-4)
  - `total_duration`: `(total() - 96.1).abs() < 1e-3`
  - `slide_boundaries`: `at(0.0).slide == Year`; `at(4.5).slide == Intro`; `at(10.49).slide == Intro`; `at(10.5).slide == Streak`; `at(total()-0.01).slide == Summary`
  - `transition_window`: `at(4.5 - 0.35).transition == Some((Intro, ~0.5))`; `at(total()-0.1).transition == None`
- [ ] **Step 2:** Run `cargo test anim timeline` and confirm the tests fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test` and confirm everything passes.
- [ ] **Step 5:** Commit with the message `feat: easing helpers and slide timeline`.

### Task 5: Render pipeline, music, CLI (end-to-end with placeholder slides)

**Files:**
- Create: `src/scene.rs` (placeholder: full-screen slide bg colour + slide name), `src/slides/mod.rs`, `src/music.rs`, `tests/smoke.rs`
- Modify: `src/render.rs`, `src/main.rs`

**Interfaces:**
- Consumes: everything above
- Produces:
  - `scene::frame(s: &Stats, t: f32) -> String` (full SVG doc)
  - `slides::bg(slide) -> &'static str` (bg colour) and `slides::fg(slide) -> &'static str` (foreground colour for the chrome)
  - `music::resolve(arg: &str, exe_dir: &Path, cwd: &Path) -> Result<Option<PathBuf>>`. Presets `techno|acoustic|lofi` map to `assets/music/{techno-house,acoustic-indie,chill-lofi}.mp3`, searched under `cwd` then `exe_dir`. `off` returns `None`. Anything else is treated as a path that must exist.
  - `render::video(s: &Stats, fps: u32, music: Option<&Path>, out: &Path) -> Result<Timings>`
  - `render::still(s: &Stats, out: &Path) -> Result<()>`: renders `scene::frame(s, timeline::total() - 0.001)` to PNG
  - CLI flags exactly as in the spec's CLI section. The default output is `{login}-{year}.mp4`. `--data` skips fetching. `--dump-data` saves the stats after fetching.

The video pipeline: spawn `ffmpeg -y -f rawvideo -pix_fmt rgba -s 1080x1920 -r {fps} -i -` plus, when music is set, `-stream_loop -1 -i {music} -af afade=t=out:st={dur-2}:d=2 -c:a aac -b:a 192k -shortest`, then `-c:v libx264 -preset veryfast -crf 18 -pix_fmt yuv420p -movflags +faststart {out}`. Frame count is `ceil(total*fps)`. Render chunks of 64 frames with `par_iter`, then write each chunk's pixmap data to stdin in order. Write to `{out}.part` and rename on success; on error, delete the part file. `Timings { fetch, render, encode }` is printed by main as `fetch 1.2s · render 8.4s · encode 21.0s`.

- [ ] **Step 1: Write failing tests:**
  - `music.rs` `missing_preset_errors_with_hint`: in an empty tempdir, `resolve("lofi", ..)` errors with a message containing `--music <path>` and `off`
  - `music.rs` `off_is_none`, and `path_passthrough` (an existing temp file comes back as `Some`)
  - `render.rs` `ffmpeg_missing_message`: with a helper `ffmpeg_cmd(bin: &str)` given `"definitely-not-ffmpeg"`, the error contains `ffmpeg not found on PATH`
  - `tests/smoke.rs` `still_from_fixture`: running the binary with `--data fixtures/sample.json --still out.png` produces a PNG of 1080×1920 (decode it with `tiny_skia::Pixmap::load_png`)
  - `tests/smoke.rs` `video_from_fixture` (skipped when there's no ffmpeg): `--data fixtures/sample.json --music off --fps 5 -o out.mp4`, then `ffprobe` reports 1080×1920 and a duration within 0.5 s of 96.1
- [ ] **Step 2:** Run `cargo test` and confirm the new tests fail.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `cargo test` and confirm everything passes. Then run `cargo run --release -- --data fixtures/sample.json --music techno -o /tmp/cr.mp4` and check that the video has 9 coloured sections, plays the music and fades out at the end.
- [ ] **Step 5:** Commit with the message `feat: parallel render pipeline, music, CLI`.

### Task 6: Chrome and transitions

**Files:**
- Modify: `src/scene.rs`

**Interfaces:**
- Produces: `scene::chrome(slide: Slide, index: usize, progress: f32) -> String` and `scene::transition(from: Slide, to: Slide, p: f32) -> String`

The chrome holds 9 progress segments across the top (full-width, 6 px tall, rounded, 8 px gaps, at y≈28 in phone px scaled ×2.67). Earlier segments are filled, the current one fills by `progress`, and they use `fg` at 35% opacity for the unfilled part. It also shows a small filled square followed by `YEAR IN CODE` in JetBrains Mono 600, letter-spaced, top-left. The transition measured from the recording: the outgoing slide's corner tile scales and rotates (ease-in-out) until a rounded rect in `bg(to)` covers the frame; then the incoming content fades and slides in by 40 px over 0.35 s (handled by each slide's own t≈0 beats). Measure the exact feel with `ffmpeg -ss 12.9 -t 1.5 -i reference/site-story.mp4 -vf fps=25 /tmp/tr%02d.png`.

- [ ] **Step 1: Write a failing test** `transition_covers_frame`: rasterise `transition(Intro, Streak, 1.0)` and check that pixels at all four corners and the centre are `#2f3bff`. At `p = 0.0`, the centre pixel is not blue.
- [ ] **Step 2:** Run it and confirm it fails.
- [ ] **Step 3:** Implement, and wire both into `scene::frame`.
- [ ] **Step 4:** Run `cargo test`. Then render stills at t = 4.2 and 10.3 (add a hidden `--frame-at <secs>` debug flag that writes `scene::frame` at that time as a PNG) and compare them against the reference frames from the same moments.
- [ ] **Step 5:** Commit with the message `feat: story chrome and tile transitions`.

### Tasks 7–10: Slides

All four tasks follow the same cycle. Each slide implements `render(s, t)` to match the spec's slide table and **the recording's wording and beats**.

1. Extract reference frames with `ffmpeg -ss {slide_start} -t {dur} -i reference/site-story.mp4 -vf fps=4,scale=270:480,tile=8x{rows} /tmp/ref.png`, using slide starts from the spec. Write down each beat's start time and wording in a `// beats:` comment at the top of the slide file.
2. **Failing test** per slide: `{slide}_parses_at_beats`, which builds `svg::doc(render(&sample, t))` at t ∈ {0, every beat start, duration} and parses it with `usvg::Tree::from_str` using `fonts::db()`. Also add `{slide}_shows_value`: the SVG at the reveal's end contains the exact formatted value, e.g. `"73"`, `"10,717"`, `"July"`, `"Wednesday"`, `"168"` or `"TypeScript"`.
3. Implement.
4. Render the slide with `--frame-at` at the beat midpoints, compare against the reference sheet, and adjust.
5. Commit.

Text that depends on data uses `fonts::fit` for its box (the giant numbers, the language names, the "Hey, {name}." line). Every interpolated string goes through `svg::esc`. Use `s.display_name` for the name and `s.login` for the handle.

#### Task 7: `year.rs`, `intro.rs`
- Year: "20"/"26" stacked in display black, a 7×4-ish mini grid lighting up, a green tile popping in, and "Your year in code is ready."
- Intro: the avatar as an `<image href="data:image/png;base64,…">` clipped to a rounded rect inside a white rounded border, rotated about −6°; "Hey,\n{name}."; three body lines; a blue tile at bottom-right; `@login` / `{year} EDITION` in mono at bottom-left. Test value: `"Hey,"` and the escaped name.
- Commit with the message `feat: year and intro slides`.

#### Task 8: `streak.rs`, `commits.rs`
- Streak: label, three cross-fading lines, then the reveal block with the lime count-up number, a row of up to 12 squares popping in, and the date range formatted as `Apr 16 → Jun 27`. When the streak is 0, the date line reads `—`.
- Commits: diagonal outlined "commit git" rows (stroke only, `fill="none"`, rotated about −8°) scrolling sideways at a constant speed; the line beats; the reveal shows "TOTAL COMMITS", the count-up, and "Typing, clicking, shipping. That's {avg} commits a day."
- Commit with the message `feat: streak and commits slides`.

#### Task 9: `month.rs`, `day.rs`
- Month: 12 base squares over the J F M A M J J A S O N D labels. On the reveal, each column stacks `round(month/peak*6)` squares, staggered from the bottom up. Then "Every coder has a moment. Yours was {Month}" and "{total} commits in {days} days". With no peak, show the empty grid and "—".
- Day: an outlined Monday–Sunday list (stroked text) with Saturday and Sunday at about 40% opacity. On the reveal, the best day fills solid and scales to 1.1, and the others stay outlined. Then "{n} commits on {Day}s. The code just flows." A black tile at bottom-right.
- Commit with the message `feat: month and day slides`.

#### Task 10: `stars.rs`, `languages.rs`
- Stars: 4-point sparkle paths (lime large, pink, white small, lavender) popping in with `ease_out_back` and twinkling (a scale oscillation); the line beats; the reveal shows a giant lime count-up and "You didn't reach. You collected." A cream tile at bottom-right.
- Languages: the line beats; the reveal shows "These five spoke back." (with fewer than five languages, write the count in words: "These two spoke back."). A black card rotated about −3° holds "1" and the top language name in cream, with "{pct}% OF CODE" in lime. Rows 2..n slide in staggered, each with rank, name, `{pct}%` right-aligned and a divider. With no languages, show "No public code yet."
- Commit with the message `feat: stars and languages slides`.

### Task 11: Summary card and fixture sweep

**Files:**
- Create: `src/slides/summary.rs`
- Test: in-module, plus `src/scene.rs` sweep tests

**Interfaces:**
- Consumes: everything. Produces the final frame used by `--still`.

The layout follows the spec's "Summary framing" and `docs/reference/bento-summary.png`. The card is 960 px wide (60 px margins) and its height comes from the content, vertically centred.
- Header: avatar 150 px rounded; "My {year}" in display; `@login` in mono; a white pill reading `{commits} contribs`.
- Row 1: Commits (lime, 60%) with a number and 12 mini bars, the peak bar black; Streak (pink) with a number, "days in a row" and 7 squares.
- Row 2: Best month (lavender), Best day (orange, 3-letter name), Stars (blue with white text and a sparkle).
- Languages: a label, the top name on the right, a segmented bar in lime/pink/lavender/orange/blue order, and a legend with dots and `{name} {pct}%`.
- Power level: an outlined pill with the label on the left and the tier on the right.
- The contribution grid: dots by level (`#1a1a1a`, `#0e4429`, `#006d32`, `#26a641`, `#39d353`), with 255 cells left blank.
- Footer: `@login · {year}`.

Animation over the first 3.5 s: tiles pop in staggered by 0.12 s, numbers count up, bars grow, the language bar fills, the pill pops, and the grid lights up in a diagonal sweep. Hold after that.

- [ ] **Step 1: Write failing tests:**
  - `summary_final_values`: the SVG at t = 10 contains "10,717", "73", "July", "Wed", "168", "TypeScript", "God Mode" and does not contain "git-wrapped" or "Creem"
  - `all_slides_parse_for_empty_stats` and `all_slides_parse_for_extreme_stats`: for each of the `empty`/`extreme` fixtures, every 0.5 s across `timeline::total()`, `scene::frame` parses with usvg and contains no `NaN` or `inf`
  - `extreme_text_fits`: for `extreme.json`, the font size `fit` chooses for the name and for the top language makes `measure` ≤ the box width the slide used. Expose each slide's box widths as `pub const`.
- [ ] **Step 2:** Run them and confirm they fail.
- [ ] **Step 3:** Implement `summary.rs`, and fix any sweep failures in earlier slides.
- [ ] **Step 4:** Run `cargo test` and confirm everything passes. Then compare `--data fixtures/sample.json --still /tmp/s.png` against the reference image.
- [ ] **Step 5:** Commit with the message `feat: summary bento card`.

### Task 12: Side-by-side check, performance, README

**Files:**
- Create: `README.md`, `scripts/compare.sh`

- [ ] **Step 1:** Write `scripts/compare.sh <ours.mp4>`. It uses ffmpeg to scale both videos to 540×960, removes the 11.0 s ad segment from the reference (`trim`/`concat` around 88.9–99.6 s, plus the first 3.2 s of loading) and `hstack`s the two into `out/compare.mp4`.
- [ ] **Step 2:** Run it against a sample render. Watch each slide and fix any timing or wording drift of more than about 0.3 s. Commit the fixes with the message `fix: align beats with reference`.
- [ ] **Step 3:** Performance: run `cargo build --release && time ./target/release/commit-reel --data fixtures/sample.json -o /tmp/p.mp4`. The target is a total under 60 s. If rendering dominates, cache the static parts of each slide (the outlined "commit git" rows and the grid) as pre-built SVG strings in `OnceLock`s. Record the timings in the README.
- [ ] **Step 4:** Live run: `./target/release/commit-reel --user DFanso --dump-data /tmp/dfanso.json`. Check that the numbers look plausible against github.com/DFanso.
- [ ] **Step 5:** Write the README: what the tool is, the requirements (Rust, ffmpeg, a token), usage, the music note (the presets are local-only, not shipped, so use `--music <path>` with your own track), font credits (OFL), and an "inspired by the style of git-wrapped.com, not affiliated" line.
- [ ] **Step 6:** Commit with the message `docs: README, compare script`.
