# commit-reel

Turn a GitHub user's year of activity into a vertical video: a 74-second,
1080×1920 MP4 with music, ready for Reels, TikTok, Shorts or X.

It's a "year in code" story in nine slides: the year, a hello with your avatar,
your longest streak, total commits, most productive month, best weekday, stars,
top languages, and a summary card. Each slide has its own colour, type and
motion. Everything is drawn in Rust (SVG per frame, rasterised with
[resvg](https://github.com/linebender/resvg) across all cores) and piped to
`ffmpeg`. No Node, no browser.

## What you need

- **Rust** (stable)
- **ffmpeg** on your `PATH` (with libx264 and the AAC encoder; any normal build has them)
- **A GitHub token**, from one of these, tried in order:
  1. `--token <t>`
  2. the `GITHUB_TOKEN` environment variable
  3. `gh auth token`, if you're logged in with the [GitHub CLI](https://cli.github.com/)

  A token with no extra scopes is enough: only public data is read.

## Build

```sh
cargo build --release
# binary: target/release/commit-reel
```

## Usage

```sh
# Render your year: writes DFanso-2026.mp4
commit-reel --user DFanso --music ~/Music/my-track.mp3

# A past year, silent, to a chosen file
commit-reel --user DFanso --year 2025 --music off -o wrapped.mp4

# Just the summary card as a 1080×1920 PNG (no ffmpeg or music needed)
commit-reel --user DFanso --still card.png

# Fetch once, save the stats, then re-render offline as often as you like
commit-reel --user DFanso --music off --dump-data stats.json
commit-reel --data stats.json --music off -o again.mp4
```

### Flags

| Flag | Default | What it does |
|---|---|---|
| `--user <login>` | | GitHub login to render. Required unless `--data` is given. |
| `--year <year>` | current year | Year to render. The current year runs up to today. |
| `--token <t>` | `GITHUB_TOKEN`, then `gh auth token` | GitHub token for the GraphQL API. |
| `-o, --output <file>` | `{login}-{year}.mp4` | Output video. It's written to `<file>.part` first and renamed when ffmpeg finishes. |
| `--music <m>` | `techno` | `techno`, `acoustic`, `lofi`, `off`, or a path to an audio file. See [Music](#music). |
| `--fps <n>` | `30` | Frames per second. |
| `--still <file.png>` | | Write only the final summary card as a PNG instead of a video. |
| `--data <stats.json>` | | Load stats from JSON instead of fetching from GitHub (fully offline: the avatar is inside the JSON). |
| `--dump-data <stats.json>` | | Save the stats JSON (from GitHub or `--data`) before rendering. |
| `-h, --help` / `-V, --version` | | Help and version. |

There is also a hidden debug flag, `--frame-at <seconds>`, which writes a single
frame of the reel as a PNG (to `--still`, else `-o`, else `frame.png`).

When making a video, the music and ffmpeg are checked before anything is
fetched, so a missing track or a missing ffmpeg fails straight away.

## Music

The presets `techno`, `acoustic` and `lofi` use three bundled tracks in
`assets/music/` (`techno-house.mp3`, `acoustic-indie.mp3`, `chill-lofi.mp3`),
looked up under the current directory or next to the binary. Two are by
Kevin MacLeod (CC BY 4.0) and the techno track is by Alex Beroza (CC BY 3.0), so
if you publish a video made with them, credit them:

- "Art Now" by Alex Beroza (feat. Snowflake) (https://ccmixter.org/files/AlexBeroza/30344), licensed under CC BY 3.0
- "Porch Swing Days - faster" by Kevin MacLeod (https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1100716), licensed under CC BY 4.0
- "Almost Bliss" by Kevin MacLeod (https://incompetech.com/music/royalty-free/index.html?isrc=USUAN1900015), licensed under CC BY 4.0

The files are trimmed to 120 seconds with a short fade-out. Details are in
[assets/music/CREDITS.md](assets/music/CREDITS.md).

You can also use `--music <path>` with a track you have the rights to, or
`--music off` for a silent video. Short tracks loop; the audio fades out over
the last two seconds.

## What's in the numbers

All numbers come from the same contribution calendar, so they agree across slides.

- **Commits** is the calendar's total contributions for the year (commits,
  PRs, issues and reviews), the number GitHub shows on your profile for that year.
- **Streak**, **month** and **weekday** are computed from the calendar's days
  (dates as GitHub's API returns them, in UTC).
- **Stars** are all-time stars on your public, non-fork repositories.
- **Languages** are the top five by bytes across your public, non-fork
  repositories. Private repositories are never counted, so nothing private
  leaks into a video you post.

## Performance

Measured on a 12-thread laptop, rendering `fixtures/sample.json` with music
(`cargo build --release && time ./target/release/commit-reel --data fixtures/sample.json --music off -o /tmp/p.mp4`),
2,883 frames at 1080×1920:

| Stage | Time |
|---|---|
| render (SVG + rasterise, all cores) | 6.8 s |
| encode (x264 `veryfast`, waiting on ffmpeg) | 12.1 s |
| **total** | **19.3 s** (mean of 3 runs) |

A live run for a real account adds about 8 s of GitHub fetch (27.6 s in total).
The first measurement of the session was 30.4 s (render 9.8 s, encode 19.8 s)
on the same code while the machine was busier; the runs above were taken back
to back on an otherwise idle machine.

Before/after for the two speed-ups considered:

- **Overlapping render and encode** (rendering chunk N+1 while chunk N goes to
  ffmpeg): 19.3 s → 18.1 s (mean of 3 alternating runs each). Both stages are
  CPU-bound on the same cores, so the gain is about 6%. Not kept: the run is
  already well under the 60 s target and the extra threading isn't worth 1 s.
- **Caching static SVG parts**: not done. Rendering is about a third of the
  run and encoding dominates, so caching would save well under the 6.8 s
  render time.

## Checking against a reference recording

`scripts/compare.sh <ours.mp4> [reference.mp4]` puts a reference screen
recording (by default `reference/site-story.mp4`, local only and not in git)
next to a render, with the loading screen and ad cut from the reference, and
writes `out/compare.mp4` with a timestamp burned in.

## Credits

Bundled fonts, all under the [SIL Open Font License 1.1](https://openfontlicense.org)
(licence texts in `assets/fonts/`):

- [Archivo](https://github.com/Omnibus-Type/Archivo) by the Archivo Project Authors
- [Inter](https://github.com/rsms/inter) by the Inter Project Authors
- [JetBrains Mono](https://github.com/JetBrains/JetBrainsMono) by the JetBrains Mono Project Authors

Inspired by the style of git-wrapped.com; not affiliated.
