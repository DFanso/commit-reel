# commit-reel web: design

## Intent

Make commit-reel usable by anyone on the internet without installing anything.
A static page on GitHub Pages asks for a GitHub username and renders the
year-in-code story video on the user's home server, **acer**. The visitor then
downloads the **MP4** and/or the **summary poster PNG** (the final Bento card,
the same frame `--still` produces).

Why: the user wants to share the tool publicly, while rendering stays on
hardware they own. The site must not open their home machine to abuse.

## Goals

- Public page with a username field and a music picker. It shows progress and
  queue position, previews the video, and has two download buttons: **Video
  (MP4)** and **Poster (PNG)**.
- A backend on acer that renders through the existing commit-reel library code
  (same output as the CLI).
- Reached through a **named Cloudflare Tunnel** at `wrapped.dfanso.dev`. No
  inbound ports open on acer, and nothing else on acer is exposed.
- Protection fit for an open-to-anyone service (see Protection).
- Music that can be legally served to the public: free-licence tracks
  bundled in the repo, replacing the three site MP3s as the presets.
- Encoding stays **x264** (no x265; acer's MX150 has no NVENC).

## Non-goals

- User accounts, history or galleries. Nothing is stored past 24 h.
- Private-contribution stats. The server token has no scopes, so the service
  sees public data only.
- Horizontal scaling. One box, one render at a time.
- Changes to the video's look or timing.

## Anti-goals (failure even if it works)

- Exposing anything on acer besides this one service (SSH, Docker, comet,
  stremio, the existing quick tunnel on :8000).
- Running the service as root or with host mounts beyond its scratch volume.
- Serving the git-wrapped.com MP3s to the public.
- One visitor or bot being able to exhaust the GitHub token, CPU, RAM or disk.

## Constraints (verified)

- **acer:** x86_64, 8 cores, 11 GiB RAM, Docker and ffmpeg present, GPU MX150
  (no NVENC). Reached over SSH as `acer` (root).
- **Existing containers stay untouched:** `cloudflared` (a quick tunnel to
  localhost:8000), `comet`, `comet-postgres` and `stremio-server`.
- **DNS:** `dfanso.dev` is on Cloudflare. `*.dfanso.dev` is a wildcard CNAME to
  `dfanso.dev`. A tunnel route creates a specific `wrapped` record, which takes
  precedence over the wildcard.
- **Cloudflare credentials:** `cloudflared` 2026.12.0 is installed on the
  laptop. The user still has to run `cloudflared tunnel login` (choosing
  `dfanso.dev`) before the tunnel can be created.
- **Render cost:** about 19 s and up to about 800 MB RAM per video on the
  laptop. acer is slower: expect about 30 s.
- **Disks on acer:** root is a 119 GB **SSD** (sda, LUKS/btrfs). A 931 GB
  **HDD** (sdb1, ext4, about 910 GB free) is mounted at `/srv/share`. **All job
  output (MP4, PNG, `.part` files) and the cache live on the HDD**, in
  `/srv/share/commit-reel/data`, which is bind-mounted to `/data` in the
  container. This keeps writes off the root SSD (user request). The container's
  `/tmp` is a small tmpfs (RAM). Docker logs use the json-file driver with
  rotation (`max-size: 10m`, `max-file: 3`). The image build is a one-time SSD
  write and is accepted.
- **Existing tunnels:** the account's Cloudflare tunnels `kattage server eka`
  and `local`, and acer's quick-tunnel `cloudflared` container, are left
  untouched. A new tunnel `commit-reel` is created.

## Approaches considered (exposure)

| | Approach | Trade-off |
|---|---|---|
| A | Tailscale Funnel, one path to a localhost-bound container | Nothing new to set up, but no edge protection: floods hit acer. |
| **B (chosen)** | **Named Cloudflare Tunnel** plus Cloudflare edge rules | Edge rate limiting, DDoS absorption and WAF, but needs a domain on Cloudflare (`dfanso.dev`, available). |
| C | Render in GitHub Actions instead of acer | Never exposes acer, but anonymous visitors can't trigger workflows without a token, and Actions queues are slow. Dropped. |

## Architecture

```
GitHub Pages (static)              Cloudflare edge                     acer
dfanso.github.io/commit-reel  -->  wrapped.dfanso.dev  --tunnel-->  cloudflared-reel (container)
  Turnstile widget                 rate-limit rule                     |  (docker network only)
  fetch() JSON API                 WAF / bot fight                     v
                                                                    reel-api (container, non-root)
                                                                      - axum HTTP on :8080 (not published)
                                                                      - job queue, 1 worker
                                                                      - renders via commit-reel lib
                                                                      - /data on HDD (24 h TTL)
```

- **One Cargo workspace, two binaries.** The existing CLI stays as it is.
  `commit-reel` becomes a library plus a CLI binary, and a new `reel-api`
  binary (axum + tokio) uses the library: `github::fetch`,
  `Stats::from_raw`, `render::video` and `render::still`.
- **Two new containers on acer, in their own compose project
  (`/opt/commit-reel`):**
  - `reel-api` publishes **no ports**.
  - `cloudflared-reel` is a named tunnel whose ingress is
    `wrapped.dfanso.dev → http://reel-api:8080`. It runs on the same private
    Docker network and has no host networking.
- **Frontend:** a static site in `web/`, deployed to GitHub Pages by a GitHub
  Actions workflow. The API base URL is a build-time constant
  (`https://wrapped.dfanso.dev`).

## API

| Method & path | Body / params | Response |
|---|---|---|
| `POST /api/jobs` | `{login, music, turnstile_token}` | `202 {id, status, position}`, or `200 {id, status:"done"}` on a cache hit |
| `GET /api/jobs/{id}` | none | `{status: queued\|rendering\|done\|failed, position, progress 0..1, error?}` |
| `GET /api/jobs/{id}/video` | none | `video/mp4` (attachment `{login}-{year}.mp4`) |
| `GET /api/jobs/{id}/poster` | none | `image/png` (attachment `{login}-{year}-poster.png`) |
| `GET /api/health` | none | `ok` |

- `id` is a random 128-bit token (unguessable). Jobs are kept in memory and
  lost on restart, which is acceptable.
- The poster is rendered right after stats are fetched, so it is ready before
  the video.
- `progress` comes from frames rendered divided by total frames. That needs a
  progress callback added to `render::video`.

## Protection

### Edge (Cloudflare, configured on the dfanso.dev zone)
- Rate-limiting rule on `wrapped.dfanso.dev/api/jobs` POST: **10 requests/min per IP**, then block for 10 min.
- A looser rule on all `wrapped.dfanso.dev/*`: 120/min per IP.
- Bot Fight Mode on. The WAF managed rules on the free plan are the defaults.
- If the free plan can't express a rule exactly, the builder uses the nearest
  free-plan equivalent and records it in the deploy notes.

### Application (reel-api)
- **Turnstile.** Every `POST /api/jobs` needs a valid Cloudflare Turnstile
  token, verified server-side with the secret key. A failure returns 403.
  Status and download routes need no token, because the job id is the
  capability.
- **Per-IP limit.** 3 new renders per IP per hour, keyed on the
  `CF-Connecting-IP` header. Only trust that header: requests arrive only
  through the tunnel. Cache hits don't count. Over the limit returns 429 with
  `Retry-After`.
- **Global queue.** 1 render worker. At most 20 queued jobs; beyond that,
  return 503 "busy, try again in a few minutes".
- **Dedup and cache.** The key is `(login lower-cased, year, music)`. A key that
  is already queued or rendering returns that job. A key finished within 24 h
  returns the cached files instantly.
- **Validation.**
  - `login` must match GitHub's rules: `^[A-Za-z0-9](?:[A-Za-z0-9]|-(?=[A-Za-z0-9])){0,38}$`.
  - `music` must be one of the preset names or `off`. Paths are never accepted.
  - Request bodies are capped at 2 KB.
- **CORS.** Allow only the Pages origin (`https://dfanso.github.io`) and
  `http://localhost:*` for development.
- **Timeouts.** A render running past 180 s is killed (ffmpeg child included)
  and the job fails. A GitHub fetch times out at 20 s.
- **Disk.** Files live in `/data/{id}/` on the acer HDD. A sweeper deletes
  anything older than 24 h, and also deletes the oldest files whenever `/data`
  grows past 20 GB.
- **GitHub token.** A fine-grained or classic token with **no scopes**
  (public read), given through a Docker secret or env file with mode 600. It is
  never logged. When GitHub returns a rate-limit error, the job fails with
  "service busy" and new jobs are refused until the reset time.
- **Errors to the client** are generic ("user not found", "busy", "render
  failed"). Details go to the server logs only.

### Container hardening
- `reel-api`:
  - runs as a non-root user (uid 10001), with `read_only: true` and the
    `/data` volume as the only writable path (plus a tmpfs `/tmp`)
  - `cap_drop: [ALL]` and `no-new-privileges`
  - `mem_limit: 2g`, `cpus: 6` (leaving acer room for its other services)
  - no Docker socket and no host mounts besides the data bind mount
    (`/srv/share/commit-reel/data` on the HDD, owned by uid 10001)
  - json-file logging with `max-size: 10m`, `max-file: 3`
- `cloudflared-reel` runs on its own tunnel credentials, with no host network.

## Music (replaces the git-wrapped.com MP3s)

| Preset | Licence | Target style |
|---|---|---|
| `techno` | CC0 or CC BY 4.0 | four-on-the-floor techno/house, about 125–130 BPM, bright, high energy (matches the old track: ~129 BPM, F minor) |
| `acoustic` | CC0 or CC BY 4.0 | upbeat acoustic/indie guitar, about 115–125 BPM, major key (old: ~123 BPM, E major) |
| `lofi` | CC0 or CC BY 4.0 | lo-fi hip hop, about 80–95 BPM, mellow (old: ~89 BPM, G♯ major) |

- **Files:** stored in `assets/music/` and **committed**, replacing the
  gitignore rule for those three names. Each is about 60 s or longer; the
  pipeline already loops short tracks.
- **Credits:** `assets/music/CREDITS.md` gives the title, artist, source URL
  and licence for each track. If any track is CC BY, the README and the
  frontend footer carry its attribution line.
- **Candidate sources** (the builder verifies the licence on the source page
  before using a track):
  - Open Lo-Fi (CC0): <https://github.com/btahir/open-lofi>
  - Twelvety9 on Bandcamp (CC0)
  - Kevin MacLeod / incompetech (CC BY 4.0)
  - Free Music Archive or ccMixter, filtered to CC0 or CC BY
- **Selection:** run the analysis script used during design (librosa tempo
  and key through `uvx`) on candidates, pick the closest match to each target,
  and record the measured values in CREDITS.md.
- **Old tracks:** the git-wrapped files are deleted from the laptop's
  `assets/music/` folder once the replacements are in. They were never
  committed.

## Frontend (GitHub Pages)

- **Location:** plain static HTML/CSS/JS in `web/`, with no framework and no
  build step beyond copying files. The style follows the video: black
  background, lime/pink/lavender accents, Archivo display type and JetBrains
  Mono labels, with fonts loaded from Google Fonts.
- **Flow:**
  1. The visitor enters a username and picks music (techno, acoustic, lofi or
     off). The Turnstile widget sits inline.
  2. Clicking "Make my reel" posts the job, then polls status every 2 s.
  3. While polling, the page shows queue position, then a progress bar.
  4. When done, it shows an inline `<video>` preview, a **Download video**
     button and a **Download poster** button. The poster can be shown as soon
     as it is ready.
- **Errors:** the page shows the API's generic message, plus a retry button.
- **Footer:** "Inspired by the style of git-wrapped.com; not affiliated", the
  music credits and a repo link.
- **Deploy:** `.github/workflows/pages.yml` publishes `web/` on push to
  `main`. The Turnstile site key is public and lives in `web/config.js`.
- **Look:** the builder may use the visual companion and the reference
  screenshots for styling. Mockups get user sign-off before building.

## Deployment (acer)

- `deploy/compose.yml`, `deploy/Dockerfile` (multi-stage: rust builder, then a
  debian-slim runtime with ffmpeg) and `deploy/README.md`.
- **Secrets on acer:** `/opt/commit-reel/.env`, mode 600, holding
  `GITHUB_TOKEN`, `TURNSTILE_SECRET` and the tunnel token or credentials file.
  None of these are committed.
- **Steps the controller performs:**
  1. Build the image on acer.
  2. Create the named tunnel `commit-reel` and route DNS for
     `wrapped.dfanso.dev` from the laptop (needs the user's `cloudflared tunnel login`).
  3. Copy the credentials to acer.
  4. `docker compose up -d`.
  5. Smoke-test `https://wrapped.dfanso.dev/api/health`.
  6. Run one full job end to end.
- **Steps the user performs** (they need dashboard access or secrets only the
  user can create):
  - `cloudflared tunnel login`
  - creating the Turnstile widget (site key and secret)
  - creating the no-scope GitHub token
  - approving the Cloudflare rate-limit rules, if the API token lacks rights
  - enabling GitHub Pages for the repo

## Testing

- **Unit tests:** validation (login regex, music whitelist), rate limiter (3/h
  per IP, cache hits free), queue limit (21st job gets 503), dedup and cache
  key, sweeper TTL and size cap, and Turnstile verification against a mocked
  verify endpoint.
- **Integration test:** start reel-api on a random port with
  `--data fixtures/sample.json`-style injected stats (no network) and a fake
  Turnstile verifier. POST, poll to done, GET the video and poster, then check
  the content types and that the PNG is 1080×1920.
- **After deploy:** a curl smoke test through the tunnel, plus one real
  render from the Pages site.

## Decisions from the builder check (controller's calls)

- **Year rendered:** the server picks it, with no `year` field in the API. Before Feb 1 it renders the **previous** calendar year, because a January "year in code" would be nearly empty. From Feb 1 on it renders the current year to date. The year is part of the cache key and the filenames.
- **Scope of the plan:** it covers the code, the deploy artifacts **and** the live deploy on acer. Each step that needs something from the user is an explicit gate: the Turnstile keys, the no-scope GitHub token, Pages enablement and possibly the edge rules. **Rollback:** `docker compose -p commit-reel down`, `cloudflared tunnel delete commit-reel`, and removing the `wrapped` DNS record. The existing containers and tunnels are never touched.
- **Cancellation and progress:** each job runs as a **child process** of reel-api, invoking the existing `commit-reel` CLI binary that ships in the same image. reel-api kills the process group on timeout, which takes ffmpeg with it. A hidden `--progress` flag on the CLI prints `progress <frames>/<total>` lines to stderr, and reel-api parses them. The library's render API stays as it is. The CLI gets `--progress` and a `--poster <png>` that writes the still in the same run as the video. The 6-CPU cap applies to the whole container.
- **Rate limit accounting:** every accepted `POST /api/jobs` that is not a cache hit counts against the IP's 3 renders an hour, including jobs that later fail ("user not found" and the like). This stops free username probing. Requests rejected before queueing (validation, Turnstile, a full queue) don't count.
- **Frontend origin:** `https://dfanso.github.io` (the project page at `/commit-reel/`). The allowed CORS origins and the Turnstile hostname come from env and config, so a custom domain later is a config change only.

## Left to the builder

- Crate choices beyond axum/tokio (the rate-limit implementation, the
  Turnstile client).
- Exact module layout of the workspace.
- Frontend styling details, within the look described above and after
  mockup sign-off.
- The specific music tracks, within the licence and style rules.
- The exact Cloudflare rule syntax on the free plan.
