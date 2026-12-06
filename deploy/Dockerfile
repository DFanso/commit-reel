# syntax=docker/dockerfile:1
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --workspace \
 && mkdir -p /out \
 && cp target/release/commit-reel target/release/reel-api /out/

FROM debian:bookworm-slim
RUN apt-get update \
 && apt-get install -y --no-install-recommends ffmpeg ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && groupadd -g 10001 reel \
 && useradd -u 10001 -g 10001 -M -s /usr/sbin/nologin reel \
 && mkdir -p /data && chown 10001:10001 /data
COPY --from=build /out/commit-reel /out/reel-api /app/
COPY assets/music/*.mp3 assets/music/CREDITS.md /app/assets/music/
WORKDIR /app
ENV RENDER_CMD=/app/commit-reel DATA_DIR=/data APP_DIR=/app
USER 10001
CMD ["/app/reel-api"]
