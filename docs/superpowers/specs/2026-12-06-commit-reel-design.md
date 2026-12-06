# commit-reel — design

> **Status: draft, superseded in scope.** The user has since asked for the full story (every slide, matching animations, music selection), not just the summary card. This doc will be rewritten.

## Intent

A Rust CLI that takes a GitHub username, pulls that user's year of activity,
and renders a **vertical video clip** (1080×1920, MP4) of a single animated
"year in code" summary card. The visual style follows the **Bento** summary
card on git-wrapped.com (reference screenshot:
`docs/reference/bento-summary.png`): a dark card made of bold, flat-colour
tiles. Instead of the site's still image, you get a short clip to post on
Instagram Reels, TikTok, YouTube Shorts or X.

Why: the site only exports a static PNG. A short clip performs better on
vertical-video platforms, and a self-hosted Rust tool is fast and fully under
the user's control.

## Goals

- `commit-reel --user DFanso` → `DFanso-2026.mp4`: a vertical H.264 clip, roughly 10 s at 30 fps.
- Matches the Bento look: black background, rounded tiles in lime / hot pink /
  lavender / orange / electric blue, a heavy wide display font, small all-caps
  mono labels, and a contribution grid.
- Animated: the card builds up piece by piece, numbers count up, then it holds
  so viewers can read it.
- High performance: frames render in parallel on the CPU, and the render
  step for a 10 s clip should take a few seconds on a modern laptop.
- Pure Rust plus `ffmpeg` on PATH. No Node, no browser.

## Non-goals

- The site's multi-slide story. Only the one summary card.
- Audio or music. It may be added later with an `--audio` flag; leave a seam for it.
- Multiple layouts or colour themes (the site's swatches). There's one palette for now.
- A web UI, hosting or sharing.

## Anti-goals (failure even if it technically works)

- Copying git-wrapped.com's branding or assets: no "git-wrapped.com" footer,
  no "Powered by Creem", no fonts or images lifted from their site. The style
  is borrowed; the identity is not.
- Needing Node or Chrome, or a render that takes minutes.
- Numbers that don't add up: every figure on the card must come from real GitHub data.

## Constraints

- Rust stable (the machine has cargo 1.100), a single binary.
- `ffmpeg` must be on PATH. Fail with a clear message if it isn't.
- GitHub token comes from `--token` or the `GITHUB_TOKEN` env var (required for GraphQL).
  Use `gh auth token` as a fallback if the `gh` CLI is installed.
- Fonts: OFL-licensed and bundled into the binary (`include_bytes!`), so output
  doesn't depend on the system's fonts.

## Approaches considered

| | Approach | Trade-off |
|---|---|---|
| **A (chosen)** | Rust builds an SVG string for each frame; `resvg`/`tiny-skia` rasterises it; `rayon` renders frames in parallel; raw RGBA frames are piped into `ffmpeg`. | Fast, pure Rust, SVG covers the flat Bento look. CSS-only effects (blur and so on) have to be hand-built. |
| B | Rust fetches the stats; a HyperFrames (HTML/GSAP) scene renders via headless Chrome. | Easiest to match the web look exactly, but needs Node and Chrome, renders are slower, and Rust is only glue. |
| C | Pure Rust GPU (`vello`/`wgpu`). | Fastest raw rendering, but far more code and unstable crates, for no real benefit at 300 frames. |

The user picked A.

## CLI

```
commit-reel --user <login> [--year 2026] [--token <t>] [-o out.mp4]
            [--fps 30] [--still out.png] [--data stats.json] [--dump-data stats.json]
```

- `--year` defaults to the current year. The range is Jan 1 to Dec 31, clamped to today.
- `--still` writes the final (fully built) frame as a PNG instead of a video. This is the "photo" version.
- `--data` loads stats from JSON instead of calling GitHub (offline and testing).
  `--dump-data` saves the fetched stats as JSON.

## Data (all from the GitHub GraphQL API, `user(login:)`)

| Card field | Source |
|---|---|
| Avatar | `avatarUrl` (download once, embed as a base64 data URI in the SVG) |
| Commits | `contributionsCollection(from,to).totalCommitContributions + restrictedContributionsCount` |
| Monthly bars (12) | Sum `contributionCalendar` days per month. Highlight the best month's bar. |
| Streak | Longest run of consecutive calendar days with `contributionCount > 0` in the year |
| Best month | Month with the most calendar contributions |
| Best day | Weekday (Mon–Sun) with the most total calendar contributions, shown as "Wed" |
| Stars | Sum of `stargazerCount` over the user's owned, non-fork repos (paginate) |
| Languages | Top 5 by bytes (`languages(first:10){edges{size node{name}}}`) over owned non-fork repos, as percentages; the rest rolls into the 5th or is dropped. The headline shows the top language. |
| Contribution grid | The year's `contributionCalendar` weeks × 7 days, with dot brightness from the contribution level (`contributionLevel` enum: NONE…FOURTH_QUARTILE) |
| Power level | A tier from total contributions (builder's call: e.g. <100 "Warming Up", <500 "Shipping", <2000 "Grinder", <5000 "Machine", ≥5000 "God Mode") |
| Badge next to the handle | The site shows "Top 0.5%", but we have no population data, so show the year's total contributions instead, e.g. "4,210 contribs" (my call) |

Stats live in one `Stats` struct (serde, so `--data` and `--dump-data` work).
Computing them (streak, best month, best day, language %) is pure functions over
the raw API data, and those functions are unit-tested.

## Card layout (1080×1920, in the style of the reference)

Card: rounded rectangle with ~60 px side margins, about 1660 px tall and
vertically centred, #0b0b0b background on the #000 canvas. A thin top
row of story-style progress segments can be omitted. From top to bottom:

1. Header: rounded-square avatar on the left; "My 2026" in the display font; `@login` in mono plus a white pill badge.
2. Row 1: **Commits** tile (lime #d4ff3a, wide, ~60%) with a big number and 12 mini bars; **Streak** tile (pink #ff4fb0) with a big number, "days in a row" and a row of 7 small squares.
3. Row 2: **Best month** (lavender #c9b8ff), **Best day** (orange #ff6a1f), **Stars** (blue #2f3bff, white text, a sparkle glyph).
4. **Languages**: a mono label on the left and the top language name on the right in the display font; a segmented bar using the tile colours in order; a legend with dots and percentages.
5. **Power level**: an outlined pill, mono label on the left, tier in the display font on the right.
6. Contribution grid: green dots (#1f6f2e → #39d353 by level) on the dark card.
7. Footer: `@login · 2026` in mono, small. No third-party branding.

Exact colours and spacing are the builder's call, using the reference screenshot.

## Animation timeline (30 fps, ~10 s)

| t (s) | What happens |
|---|---|
| 0.0–0.5 | Card fades and scales in from 0.96 |
| 0.4–1.0 | Header: avatar pops, "My 2026" slides up |
| 1.0–2.6 | Tiles enter staggered by ~0.15 s each (scale 0.85→1 with a slight overshoot, plus fade); each number counts up from 0 with ease-out over ~0.8 s; commit bars grow from the baseline left to right; streak squares fill in |
| 2.6–3.4 | Language bar fills left to right segment by segment; legend fades in |
| 3.4–3.8 | Power level pill fades in, tier text pops |
| 3.6–5.0 | Contribution grid lights up in a diagonal sweep |
| 5.0–10.0 | Hold on the full card (a subtle sparkle twinkle on Stars is optional) |

The frame at the final timestamp equals the `--still` output.

## Rendering pipeline

- `scene(stats, t) -> String`: a pure function producing the SVG for time `t`.
  Easing helpers (ease-out-cubic, ease-out-back) live in a small module.
- Rasterise with `resvg`, using one shared `fontdb` with the bundled fonts, loaded once.
- Render with `rayon` in chunks (e.g. 32 frames). Write each chunk's frames to
  ffmpeg stdin **in order**.
- ffmpeg: `-f rawvideo -pix_fmt rgba -s 1080x1920 -r 30 -i - -c:v libx264 -pix_fmt yuv420p -crf 18 -preset medium -movflags +faststart out.mp4`.
- Print timing (fetch / render / encode) at the end.

## Fonts (builder's call within these limits)

- Display: a heavy, wide OFL face close to the reference (e.g. Archivo
  ExtraBold Expanded, a static instance), used for big numbers and headings.
- Mono: an OFL monospace in bold (e.g. JetBrains Mono / Space Mono) for labels.
- Ship them under `assets/fonts/` with their OFL licence files.

## Testing

- Unit tests: streak, best month, best day, language percentages and tier
  thresholds against small hand-made calendars.
- A test that `scene(fixture, t)` parses with `usvg` for t = 0, the middle and the end.
- A `--data fixtures/sample.json --still` smoke run in CI or locally, to confirm the output renders.

## Left to the builder

Crate choices beyond resvg/rayon (HTTP client, CLI parser, error handling),
module layout, exact pixel layout and colours, easing curves, and power-level
thresholds.
