FROM --platform=$BUILDPLATFORM oven/bun:1-alpine AS web
WORKDIR /web
COPY web/package.json web/bun.lock ./
RUN bun install --frozen-lockfile
COPY web .
RUN bun run build

FROM rust:1-alpine AS build
RUN apk add --no-cache musl-dev cmake make perl
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY install install
COPY --from=web /web/dist web/dist
ARG TARGETARCH
RUN cargo build --release --locked \
 && mkdir -p /out/agents /out/data \
 && cp target/release/temuku-hub /out/ \
 && cp target/release/temuku-agent /out/agents/temuku-agent-linux-$TARGETARCH \
 && cd /out/agents && sha256sum temuku-agent-linux-$TARGETARCH > temuku-agent-linux-$TARGETARCH.sha256

# The agent for the other architecture comes from the GitHub release of the same version.
FROM scratch
COPY --from=build /out/temuku-hub /temuku-hub
COPY --from=build /out/agents /agents
COPY --from=build --chown=65532:65532 /out/data /data
# The data folder is the default, ./data. Setting it here would hide an old RONDA_DATA_DIR.
WORKDIR /
ENV TEMUKU_AGENT_DIR=/agents
USER 65532:65532
VOLUME /data
EXPOSE 8090
HEALTHCHECK --interval=30s --timeout=5s CMD ["/temuku-hub", "healthcheck"]
ENTRYPOINT ["/temuku-hub"]
