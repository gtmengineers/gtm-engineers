# syntax=docker/dockerfile:1
# One small image: the gtm-server binary (API, screens, MCP; the screens are built in) plus the migrations. Run the web
# app with the default command, the background worker with `/app/gtm-server worker`, and `/app/gtm-server migrate`
# before each release. No Node at run time.
# Sign-in settings are built into the screens, so pass them as build args (the server reads the same names at run time):
#   docker build --build-arg NEXT_PUBLIC_SUPABASE_URL=… --build-arg NEXT_PUBLIC_SUPABASE_ANON_KEY=… -t gtm-engineers .

FROM node:22-slim AS web
WORKDIR /web
COPY web/package.json web/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm,sharing=locked npm ci --no-audit --no-fund
COPY web/ ./
# The price list the screens read for one price per job (web/src/lib/job-price.ts).
COPY crates/engine/src/prices.json /crates/engine/src/prices.json
ARG NEXT_PUBLIC_SUPABASE_URL=""
ARG NEXT_PUBLIC_SUPABASE_ANON_KEY=""
ARG NEXT_PUBLIC_AUTH_GOOGLE=""
ENV VITE_SUPABASE_URL=$NEXT_PUBLIC_SUPABASE_URL VITE_SUPABASE_ANON_KEY=$NEXT_PUBLIC_SUPABASE_ANON_KEY \
    VITE_AUTH_GOOGLE=$NEXT_PUBLIC_AUTH_GOOGLE
RUN npm run build

FROM rust:1-slim-bookworm AS build
WORKDIR /src
# rust-toolchain.toml pins the compiler; rustup installs it here once (cached with the registry).
COPY rust-toolchain.toml Cargo.toml Cargo.lock ./
COPY crates crates
COPY xtask xtask
COPY contracts/routes.csv contracts/tools.json contracts/operations-described.json contracts/
COPY data data
COPY plugin plugin
COPY gtm-template gtm-template
COPY --from=web /web/dist web/dist
# The app's translations: the server builds them in for its own text (crates/core/src/i18n.rs).
COPY web/src/i18n web/src/i18n
RUN --mount=type=cache,target=/usr/local/rustup,sharing=locked \
    --mount=type=cache,target=/usr/local/cargo/registry,sharing=locked \
    --mount=type=cache,target=/src/target,sharing=locked \
    cargo build --release --locked -p gtm-server && cp target/release/gtm-server /gtm-server
# Empty folders owned by the run user (distroless has no shell to make them).
RUN mkdir -p /out/data/uploads && chown -R 65532:65532 /out/data

FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app
COPY --from=build /gtm-server /app/gtm-server
COPY migrations /app/migrations
COPY public/infographics/looks /app/public/infographics/looks
COPY --from=build --chown=65532:65532 /out/data /data
# Everything on Rust, no Node behind it. Files go to /data/uploads unless R2 is set (production: set R2).
# Without SEAL_MASTER_KEY (or the four sealing keys) a random one is made once in /data, shared by app and worker;
# with APP_MODE=live the keys must be set.
ENV HOST=0.0.0.0 PORT=3300 SCREENS=rust RUST_ROUTES=all UPSTREAM=off NODE_ENV=production \
    MIGRATIONS_DIR=/app/migrations UPLOADS_DIR=/data/uploads \
    SEAL_KEY_FILE=/data/seal-master.key
VOLUME /data
EXPOSE 3300
CMD ["/app/gtm-server"]
