# Templates (Askama) and migrations (sqlx::migrate!) are compiled into the
# binary at build time, so the runtime image only needs the binary + static/.
#
# The compiler always runs on the build machine's own architecture and
# cross-compiles for the target: emulating it for arm64 took over 30 minutes.
FROM --platform=$BUILDPLATFORM rust:1-bookworm AS builder
ARG BUILDARCH
ARG TARGETARCH
WORKDIR /app
RUN if [ "$TARGETARCH" != "$BUILDARCH" ]; then \
        dpkg --add-architecture "$TARGETARCH" \
        && apt-get update \
        && apt-get install -y --no-install-recommends \
            "crossbuild-essential-$TARGETARCH" libssl-dev "libssl-dev:$TARGETARCH" \
        && rm -rf /var/lib/apt/lists/*; \
    fi
COPY Cargo.toml Cargo.lock ./
COPY migrations ./migrations
COPY templates ./templates
COPY src ./src
RUN set -e; \
    case "$TARGETARCH" in \
        amd64) cpu=x86_64 ;; \
        arm64) cpu=aarch64 ;; \
        *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    target="$cpu-unknown-linux-gnu"; \
    rustup target add "$target"; \
    export "CARGO_TARGET_$(echo "$cpu" | tr a-z A-Z)_UNKNOWN_LINUX_GNU_LINKER=$cpu-linux-gnu-gcc"; \
    export PKG_CONFIG_ALLOW_CROSS=1 "PKG_CONFIG_LIBDIR=/usr/lib/$cpu-linux-gnu/pkgconfig"; \
    cargo build --release --target "$target"; \
    cp "target/$target/release/watari" /usr/local/bin/watari

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --no-create-home watari
WORKDIR /app
COPY --from=builder /usr/local/bin/watari /usr/local/bin/watari
COPY docker-entrypoint.sh /usr/local/bin/
COPY static ./static

ENV DATABASE_PATH=/data/app.db
ENV APP_PORT=3000
EXPOSE 3000
VOLUME ["/data"]

ENTRYPOINT ["docker-entrypoint.sh"]
