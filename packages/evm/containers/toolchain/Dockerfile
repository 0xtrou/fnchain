# EVM toolchain container (linux/amd64). Build from the repository root:
#   docker build --platform linux/amd64 -f packages/evm/containers/toolchain/Dockerfile -t snapfzz-evm-toolchain .
# It runs on the VPS through packages/evm/containers/docker-compose.yml, not on Cloudflare.

FROM --platform=linux/amd64 rust:1.91-slim-bookworm AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock rust-toolchain.toml ./
# packages/ must include packages/contracts: snapfzz-contracts reads it at build time (ADR-051).
COPY packages packages
RUN cargo build --release -p snapfzz-evm-toolchain

# Compilers are downloaded here, once, and checked against the SHA-256 pinned in
# compilers.json. A mismatch fails the build. Nothing is downloaded at request time.
FROM --platform=linux/amd64 debian:bookworm-slim AS compilers
RUN apt-get update && apt-get install -y --no-install-recommends curl ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /src/target/release/snapfzz-evm-toolchain /usr/local/bin/snapfzz-evm-toolchain
RUN snapfzz-evm-toolchain install /opt/compilers && snapfzz-evm-toolchain verify /opt/compilers

FROM --platform=linux/amd64 debian:bookworm-slim
RUN useradd --system --no-create-home --shell /usr/sbin/nologin toolchain
COPY --from=build /src/target/release/snapfzz-evm-toolchain /usr/local/bin/snapfzz-evm-toolchain
COPY --from=compilers /opt/compilers /opt/compilers
USER toolchain
ENV LISTEN=0.0.0.0:8080 COMPILERS_DIR=/opt/compilers COMPILE_TIMEOUT_MS=20000 COMPILE_PARALLEL=2
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/snapfzz-evm-toolchain", "serve"]
