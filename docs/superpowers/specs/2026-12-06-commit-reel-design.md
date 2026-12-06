# commit-reel — design

## Intent

A Rust CLI that takes a GitHub username, pulls that user's year of activity,
and renders it as a **vertical video** (1080×1920 MP4, with music) that
replays the git-wrapped.com story: every slide, its layout and its
animations, as close to the site as we can get it. Anything that only makes
sense on a web page, or that isn't the user's, is removed.

Why: the site is an interactive web story with a still-image export. The user
wants a clip to post on vertical-video platforms (Reels, TikTok, Shorts, X),
produced by a fast, self-owned Rust tool.

References (in the repo):
- `docs/reference/story/*.png`: contact sheets of every slide (committed).
- `reference/site-story.mp4`: a 25 fps screen recording of the full site
  story for @DFanso, cropped to the phone frame. It is **local only and
  gitignored**. It's the timing reference: match each slide's beats against it.

## Goals

- `commit-reel --user DFanso` → `DFanso-2026.mp4`: about 100 s, 1080×1920, 30 fps, H.264 + AAC.
- Every story slide, in the site's order, with the site's colours, type, layout and motion.
- Music selection: `--music techno|acoustic|lofi|off|<path>`.
- Pure Rust plus `ffmpeg` on PATH. No Node, no browser.
- Fast: frames render in parallel; the whole run (fetch, render and encode)
  should take well under a minute on a modern laptop. This is a target, not a hard pass/fail.
- `--still out.png` renders just the final summary card as a PNG.

## Removed (the "unwanted stuff")

- The ad slide (Context.dev / "Sponsored").
- The "Counting your commits…" loading screen.
- UI controls: Music on/off pill, Back, "Swipe for styles", left/right arrows,
  Share, Save image, Replay, "Beat them?", "Make yours", the style dots and
  colour swatches under the summary card.
- Third-party branding: the "git-wrapped.com" footer and "Powered by Creem".
- The "GITHUB WRAPPED" label in the header becomes `YEAR IN CODE` (their
  product name stays theirs).

Kept: the story progress segments at the top (one per slide, filling over
time), because they read well in a video.

## Anti-goals

- Committing anything we don't have rights to: their MP3s, their font files
  (we bundle the same OFL fonts from the official upstream sources), their
  images or their branding.
- Needing Node or Chrome.
- Numbers that don't add up across slides.

## Constraints

- Rust stable (cargo 1.100 on the dev machine). One binary. `ffmpeg` on PATH
  (clear error if it's missing).
- Token from `--token`, then `GITHUB_TOKEN`, then `gh auth token`.
- Fonts bundled with `include_bytes!` under `assets/fonts/` with their OFL licences:
  **Archivo** (the site uses the variable font, weight 100–900 and width
  62–125%; the display style is heavy and expanded), **Inter** (body
  lines) and **JetBrains Mono 600** (labels). If resvg can't drive the
  variable axes reliably, ship static instances, e.g. Archivo Expanded
  ExtraBold/Black, generated with `fonttools varLib.instancer`.
- Music presets: `assets/music/{techno-house,acoustic-indie,chill-lofi}.mp3`
  are **gitignored**. They're downloaded from the site for the user's local
  use only. The tool looks for them there (and next to the binary). If a
  preset is missing, it errors with a hint to use `--music <path>` or `off`.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Rust builds an SVG string per frame; `resvg`/`tiny-skia` rasterise it; `rayon` renders in parallel; raw RGBA goes to `ffmpeg` stdin. | Fast, pure Rust, and SVG handles everything the site does here (flat shapes, rotated tiles, outlined text, masks). CSS easing and timing have to be re-created by hand, using the recording. |
| B | Rust fetches stats; HyperFrames (HTML/CSS/GSAP in headless Chrome) renders. | Closest to the web for free, but needs Node and Chrome, renders are slower, and Rust is only glue. |
| C | Rust GPU (`vello`/`wgpu`). | Fastest raw rendering, but much more code and unstable crates. Not worth it for ~3000 frames. |

The user picked A, then widened the scope from one card to the full story.
A still fits.

## CLI

```
commit-reel --user <login> [--year 2026] [--token <t>] [-o out.mp4]
            [--music techno|acoustic|lofi|off|<path>]   (default: techno)
            [--fps 30] [--still out.png]
            [--data stats.json] [--dump-data stats.json]
```

`--data` runs fully offline: the stats JSON includes the avatar as base64
bytes. `--dump-data` writes that same JSON.

## Data (GitHub GraphQL, `user(login:)`)

All of these are computed from raw API data by pure functions, which are unit-tested.

| Field | Source / rule |
|---|---|
| name | First word of the profile `name`; falls back to `login`. "Hey, Leo." |
| avatar | `avatarUrl` (size 400), downloaded and stored as bytes in `Stats` |
| commits | **Total calendar contributions for the year** (`contributionCalendar.totalContributions`). The site's label is "commits" and we keep it, but the number covers every contribution type. That makes it agree with the month bars, best day, streak and summary, which all come from the same calendar. (My call: chosen so the numbers add up.) |
| per-day average | commits ÷ days elapsed in the year, one decimal ("31.5") |
| longest streak | Longest run of consecutive days with count > 0, plus its start and end dates ("Apr 16 → Jun 27") |
| monthly totals | Calendar days summed per month; peak month = max, plus its total and day count ("1,899 commits in 31 days") |
| best weekday | Weekday with the highest total, plus that total ("1,898 commits on Wednesdays") |
| stars | **All-time**, as the site labels it ("Total stars · All time"): sum of `stargazerCount` over owned, non-fork, **public** repos |
| languages | Top 5 by bytes across owned, non-fork, **public** repos; percentages of the total |
| calendar grid | Weeks × days with `contributionLevel` (used on the year and summary slides) |
| power level | Tier from commits. The thresholds are the builder's call, with the top tier "God Mode" |
| badge | The site shows "Top 0.5%", but we have no population data, so show the total instead: "10,717 contribs" (my call) |

Public-only repos for stars and languages (my call): the clip is meant for
posting, so private repo languages shouldn't leak into it.

## Slides and timing

**Source of truth:** the recording wins over this doc for timing *and* for
on-screen wording; the table below is a summary of it. Where they disagree
(e.g. the commits reveal reads "Typing, clicking, shipping. That's 31.5
commits a day."; the month reveal reads "Every coder has a moment. Yours was
July" plus "1,899 commits in 31 days"), copy the recording.

Slide boundaries measured from the URL changes during recording:
year 3.2 s, intro 7.7 s, streak 13.6 s, commits 26.2 s, month 38.8 s,
day 51.3 s, stars 63.9 s, languages 76.4 s, (ad 88.9 s, removed), summary 99.6 s.
So the main slides run ~12.6 s each, intro ~6 s, year ~4.5 s. The summary
holds 10 s in our video (on the site it waits for interaction; my call).
Total ≈ 98 s. Each
slide has 2–3 "intro lines" that cross-fade (about 3 s each), then a
**reveal** beat (about 3–4 s) where the big stat animates in. Exact
beats are measured from `reference/site-story.mp4`.

| # | Slide | Bg | Content and motion |
|---|---|---|---|
| 1 | Year (~4.5 s) | lime #d4ff3a | Huge "20 / 26" in Archivo, a small contribution grid lighting up, a green rounded tile; "Your year in code is ready." |
| 2 | Intro | green #39d353 | Tilted avatar card with a white border; "Hey, {name}." (display); "You pushed a lot of code this year. Let's rewind it."; a blue tile peeking in bottom-right; `@login` / `2026 EDITION` bottom-left |
| 3 | Streak | blue #2f3bff | Label "LONGEST STREAK" (mono, lime accent). Lines: "Consistency is key…" → "And you've been on fire." → "Let's see your streak." Reveal: "Consistency is key. You didn't miss a day for" + a giant lime number counting up + "days straight." + a row of lime squares popping in + "{start} → {end} / YOUR BEST RUN OF 2026". A pink tile sits bottom-right. |
| 4 | Commits | pink #ff4fb0 | Diagonal outlined "commit git" text scrolling behind. Lines: "You've been busy…" → "Typing, clicking, committing." → "All those commits, counted." Reveal: "TOTAL COMMITS" and a big number counting up, then "that's {avg} a day" and "THAT'S A LOT OF CODE SHIPPED". An orange tile bottom-left. |
| 5 | Month | orange #ff6a1f | "MOST PRODUCTIVE MONTH". Lines: "Every coder has a moment…" → "A moment of pure brilliance." → "Here's when you peaked." There are 12 empty squares over J–D labels; on the reveal the columns stack up in squares in proportion to each month, and the peak month is called out. |
| 6 | Day | lavender #c9b8ff | "PEAK PERFORMANCE DAY". An outlined Monday–Sunday list, with the weekend dimmed. Lines: "We've analyzed your patterns." → "One day stood out above the rest." → "Your most productive day." Reveal: the best day fills solid and grows; "{n} commits on {Day}s. The code just flows." A black tile bottom-right. |
| 7 | Stars | black #0b0b0b | "TOTAL STARS · ALL TIME". Sparkles (lime, pink, white, lavender) pop and twinkle. Lines: "They say reach for the stars…" → "But you didn't just reach." → "You collected them." Reveal: a giant lime number counting up; "You didn't reach. You collected." A cream tile bottom-right. |
| 8 | Languages | cream #f3f1ec | "TOP LANGUAGES". Lines: "You speak many languages…" → "But a few resonated deeply." → "Your top tools of choice." Reveal: "These five spoke back." A tilted black card "1 {lang}" with "{pct}% OF CODE"; rows 2–5 slide in with name, % and dividers. |
| 9 | Summary (hold ~10 s) | black | The Bento card (see `docs/reference/bento-summary.png`): header (avatar, "My 2026", @login, badge); Commits (lime, 12 mini bars), Streak (pink, 7 squares); Best month (lavender), Best day (orange), Stars (blue, sparkle); language bar and legend; Power level pill; contribution grid. Tiles pop in staggered, numbers count up, the grid lights up in a sweep. |

**Transitions** (seen in the recording): the corner tile of the outgoing
slide grows and rotates until it fills the screen with the next slide's
background colour, then the next slide's content fades and slides in.
About 0.6–0.8 s.

**Summary framing (my call):** with the carousel and buttons removed, the
Bento card is scaled up to fill the frame width (~60 px side margins),
vertically centred on black. `--still` writes that same full 1080×1920
frame as a PNG.

**Persistent chrome:** the top progress segments (9 of them, the current
one filling) and the `YEAR IN CODE` header label, using the slide's
foreground colour.

## Rendering pipeline

- `Timeline`: the list of slides, each with a duration. `frame → (slide, local t, transition progress)`.
- Each slide is a pure function `fn(&Stats, t) -> SvgFragment`. A `scene(stats, global_t)`
  composes chrome, the slide and the transition into one 1080×1920 SVG string.
- Easing helpers (cubic and back ease-out, springs) live in `anim.rs`. Number count-ups are
  formatted with thousands separators.
- The avatar is embedded as a base64 data URI. The fontdb holds the bundled fonts and is loaded once.
- `rayon` renders frames in chunks (e.g. 64) and writes them to ffmpeg stdin in order.
- ffmpeg: rawvideo RGBA from stdin plus the music file as a second input
  (`-stream_loop -1` so short tracks loop), then `-c:v libx264 -preset veryfast -crf 18
  -pix_fmt yuv420p -c:a aac -b:a 192k -af afade=out:st={dur-2}:d=2 -shortest
  -movflags +faststart`.
- Print the timings for each stage at the end.

## Testing

- Unit tests: streak (including its dates), monthly totals, best weekday,
  average, language percentages, tier thresholds, and the timeline's frame→slide mapping.
- Every slide's SVG parses with `usvg` at t = 0, the middle and the end.
- Offline smoke run: `--data fixtures/sample.json --still` and a short `-o`
  render. The fixture includes a tiny avatar.
- Visual check against the recording: render a side-by-side comparison
  (ours next to the reference, using ffmpeg `hstack`) and eyeball each slide.

## Left to the builder

Crate choices beyond resvg/rayon (HTTP, CLI, errors), module layout, exact
pixel values and easing taken from the recording, power-level thresholds,
and whether static layers are cached between frames for speed.
