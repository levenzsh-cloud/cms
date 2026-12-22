# Lumen CMS — 多阶段构建：前端 → Rust → 精简运行时
FROM node:22-slim AS frontend
WORKDIR /build/app
COPY app/package.json app/package-lock.json ./
RUN npm ci
COPY app/ ./
RUN npm run build

FROM rust:1-slim AS backend
WORKDIR /build
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
COPY crates/ crates/
COPY app/ app/
RUN cargo build --release --workspace

FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && useradd -m lumen && mkdir -p /data/media \
    && chown -R lumen:lumen /data
WORKDIR /srv/lumen
COPY --from=backend /build/target/release/cms-app /usr/local/bin/cms-app
COPY --from=backend /build/target/release/cms-plugin-host /usr/local/bin/cms-plugin-host
COPY --from=frontend /build/app/public/build app/public/build
COPY themes/ themes/
COPY plugins/ plugins/
COPY templates/ templates/
COPY marketplace/ marketplace/
COPY examples/ examples/
COPY app/.env.example app/.env
RUN chown -R lumen:lumen /srv/lumen
USER lumen
ENV CMS_ROOT=/srv/lumen \
    CMS_DATABASE_URL=sqlite:///data/cms.db \
    CMS_MEDIA_DIR=/data/media \
    APP_ENV=production APP_DEBUG=false
VOLUME ["/data"]
EXPOSE 8000
HEALTHCHECK --interval=30s --timeout=5s \
    CMD curl -fs http://localhost:8000/robots.txt || exit 1
ENTRYPOINT ["sh", "-c", "grep -q '^APP_KEY=.\\+' app/.env || cms-app key:generate; exec cms-app serve --host 0.0.0.0 --port 8000"]
