# Engine host container (linux/amd64). Build from the repository root:
#   docker build --platform linux/amd64 -f packages/host/containers/engine-host/Dockerfile -t snapfzz-engine-host .
# It runs on the VPS through packages/evm/containers/docker-compose.yml, not on Cloudflare (ADR-045).

FROM --platform=linux/amd64 rust:1.91-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# packages/ must include packages/contracts: snapfzz-contracts reads it at build time (ADR-051).
COPY packages packages
# The Workers are built for size (opt-level z, panic abort). The host is built for speed, and a
# panic in one request must not stop the process.
ENV CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_PANIC=unwind
RUN cargo build --release -p snapfzz-engine-host

FROM --platform=linux/amd64 debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --no-create-home --shell /usr/sbin/nologin enginehost
COPY --from=build /src/target/release/snapfzz-engine-host /usr/local/bin/snapfzz-engine-host
USER enginehost
ENV LISTEN=0.0.0.0:8080 HOST_THREADS=4 TOOLCHAIN_ORIGIN=http://toolchain:8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/snapfzz-engine-host", "serve"]
