# syntax=docker/dockerfile:1.7
# ---- build ----
FROM rust:1-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release -p maktab-server && cp target/release/maktab-server /maktab-server

# ---- runtime ----
FROM debian:bookworm-slim
# poppler-utils: import PDF berbasis teks; postgresql-client: backup/restore
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates poppler-utils postgresql-client curl \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home /app maktab \
    && mkdir -p /data && chown maktab:maktab /data
# /data harus milik pengguna 'maktab' sebelum VOLUME agar volume baru mewarisi pemiliknya.
WORKDIR /app
COPY --from=build /maktab-server /usr/local/bin/maktab-server
ENV BIND_ADDR=0.0.0.0:8080 DATA_DIR=/data LOG_JSON=true
VOLUME ["/data"]
USER maktab
EXPOSE 8080
HEALTHCHECK --interval=15s --timeout=3s --start-period=20s --retries=5 CMD curl -fsS http://127.0.0.1:8080/api/healthz || exit 1
ENTRYPOINT ["maktab-server"]
CMD ["serve"]
