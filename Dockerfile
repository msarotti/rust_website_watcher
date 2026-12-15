# Stage 1: Build the release binary on Debian 12 (Bookworm) to match distroless glibc ABI
FROM rust:1-slim-bookworm AS builder
WORKDIR /app

# Pre-compile and cache Cargo dependencies
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src target/release/web_checker target/release/deps/web_checker*

# Copy application sources (HTML/CSS/JS assets are embedded at compile time via include_str!)
COPY src ./src
RUN cargo build --release --locked

# Stage 2: Minimal distroless runtime image (~20 MB, non-root, no external OpenSSL deps)
FROM gcr.io/distroless/cc-debian12:nonroot
WORKDIR /app

COPY --from=builder /app/target/release/web_checker /app/server

ENV HOST=0.0.0.0
ENV PORT=8080
EXPOSE 8080

ENTRYPOINT ["/app/server"]
