# Deploying commit-reel (home server "acer")

Compose project `commit-reel`.

## Services
- `reel-api`: axum server plus the `commit-reel` renderer and ffmpeg. Listens on 8080 inside the `reel` network only.
- `cloudflared-reel`: Cloudflare tunnel; routes `wrapped-api.dfanso.dev` to `http://reel-api:8080` (ingress configured on the tunnel itself).

**reel-api must never get published ports.** It trusts `CF-Connecting-IP`, so it must only be reachable through the tunnel.

## Env files (secrets, split per service)
Never commit these; both are mode 600 (`chmod 600`), owned by root.
- `/opt/commit-reel/api.env` (reel-api only): `GITHUB_TOKEN`, `TURNSTILE_SECRET`, optional `ALLOWED_ORIGINS`, `TURNSTILE_HOSTNAME`, `TURNSTILE_VERIFY_URL`, `RENDER_TIMEOUT_SECS`, `DATA_CAP_GB`, and the job log trio `CF_ACCOUNT_ID`, `CF_D1_DATABASE_ID`, `CF_D1_TOKEN` (all or none).
- `/opt/commit-reel/tunnel.env` (cloudflared-reel only): `TUNNEL_TOKEN`. cloudflared reads it from its environment, so the token never appears in the command line (argv/`Cmd`), and no `--env-file` is needed. It is still visible in `docker inspect` Config.Env to anyone with Docker access (root on acer).

## Data directory (HDD)
    sudo mkdir -p /srv/share/commit-reel/data && sudo chown 10001:10001 /srv/share/commit-reel/data
Rendered files are large and short-lived, so they go on the HDD, not the root SSD. The container runs as uid 10001 with a read-only root fs, so this directory must be owned by it.

## Run
    docker compose -p commit-reel -f deploy/compose.yml up -d --build
    docker compose -p commit-reel -f deploy/compose.yml logs -f
    docker compose -p commit-reel -f deploy/compose.yml down

## Rollback
1. `docker compose -p commit-reel -f deploy/compose.yml down`
2. Delete the `wrapped-api` DNS record (and `wrapped`, if the site is retired too).
3. `cloudflared tunnel delete commit-reel`
4. `rm -rf /srv/share/commit-reel` (this deletes all cached renders)

## Local testing
Cloudflare's always-pass test secret `1x0000000000000000000000000000000AA` returns hostname `example.com` (verified), so for local tests set `TURNSTILE_HOSTNAME=example.com`. Locally use `RENDER_CMD="/app/commit-reel --data /fixtures/sample.json --fps 2"` with `-v fixtures:/fixtures:ro` and music `off`.

## Edge rule (as configured)
Configured 2026-12-06 on the `dfanso.dev` zone (free plan allows one rate-limiting rule, 10 s period, 10 s block):

- **Rule:** `commit-reel job submit limit`
- **Expression:** `(http.host eq "wrapped-api.dfanso.dev" and http.request.uri.path eq "/api/jobs" and http.request.method eq "POST")`
- **Counting:** per IP, 5 requests / 10 s → **Block** for 10 s.
- **Bot Fight Mode:** left off. On the free plan it can't be scoped or bypassed per path and may challenge the page's `fetch()` calls; Turnstile plus the app's 3 renders/IP/hour cover bots.

## Tunnel (as deployed)

- Tunnel `commit-reel` (`f410da81-6daf-4863-97b9-7054eff94158`), **remotely managed**: its ingress (`wrapped-api.dfanso.dev` → `http://reel-api:8080`) lives in the Cloudflare dashboard (Networking → Tunnels → commit-reel → Routes), so the container only needs `TUNNEL_TOKEN`.
- The route created a proxied CNAME `wrapped-api` → `<tunnel-id>.cfargotunnel.com`.
- The frontend lives on GitHub Pages at the custom domain `wrapped.dfanso.dev` (`web/CNAME`; DNS: `wrapped` CNAME → `dfanso.github.io`, DNS-only). `dfanso.github.io/commit-reel/` redirects there.
- `api.env` sets `ALLOWED_ORIGINS=https://wrapped.dfanso.dev,https://dfanso.github.io` and `TURNSTILE_HOSTNAME=wrapped.dfanso.dev`.
- Job log: D1 database `commit-reel` (`ef3ab9c0-7244-4fba-9a6a-2c95c86ac0ac`), table `jobs` (`at`, `event`, `login`, `year`, `music`, `job`), one row per submission, cache reuse, rejection and render result. reel-api creates the table if missing. Its token `commit-reel reel-api (D1 job log)` has only D1 Write on this account. Browse it in the dashboard under Storage & databases → D1 → commit-reel → Console, e.g. `SELECT at, event, login FROM jobs ORDER BY id DESC LIMIT 50;`.
- Turnstile widget `commit-reel` (hostnames `wrapped.dfanso.dev`, `dfanso.github.io`); its site key is in `web/config.js`, its secret in `api.env`.
