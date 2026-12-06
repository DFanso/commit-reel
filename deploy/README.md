# Deploying commit-reel (home server "acer")

Compose project `commit-reel`.

## Services
- `reel-api`: axum server plus the `commit-reel` renderer and ffmpeg. Listens on 8080 inside the `reel` network only.
- `cloudflared-reel`: Cloudflare tunnel; routes `wrapped.dfanso.dev` to `http://reel-api:8080` (ingress configured on the tunnel itself).

**reel-api must never get published ports.** It trusts `CF-Connecting-IP`, so it must only be reachable through the tunnel.

## Env file
`/opt/commit-reel/.env` (referenced by `env_file:` for both services; never commit it). Keys:
`GITHUB_TOKEN`, `TURNSTILE_SECRET`, `TUNNEL_TOKEN`, `ALLOWED_ORIGINS`.
Optional: `TURNSTILE_HOSTNAME`, `TURNSTILE_VERIFY_URL`, `RENDER_TIMEOUT_SECS`, `DATA_CAP_GB`.
Note: compose expands `${TUNNEL_TOKEN}` from the shell/project `.env`, so run with `--env-file /opt/commit-reel/.env`.

## Data directory (HDD)
    sudo mkdir -p /srv/share/commit-reel/data && sudo chown 10001:10001 /srv/share/commit-reel/data
Rendered files are large and short-lived, so they go on the HDD, not the root SSD. The container runs as uid 10001 with a read-only root fs, so this directory must be owned by it.

## Run
    docker compose -p commit-reel --env-file /opt/commit-reel/.env -f deploy/compose.yml up -d --build
    docker compose -p commit-reel -f deploy/compose.yml logs -f
    docker compose -p commit-reel -f deploy/compose.yml down

## Rollback
1. `docker compose -p commit-reel -f deploy/compose.yml down`
2. Delete the `wrapped` DNS record.
3. `cloudflared tunnel delete commit-reel`
4. `rm -rf /srv/share/commit-reel`

## Local testing
Cloudflare's always-pass test secret `1x0000000000000000000000000000000AA` returns hostname `example.com` (verified), so for local tests set `TURNSTILE_HOSTNAME=example.com`. Locally use `RENDER_CMD="/app/commit-reel --data /fixtures/sample.json --fps 2"` with `-v fixtures:/fixtures:ro` and music `off`.

## Edge rule (as configured)
_To be filled in at deploy time._
