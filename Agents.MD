# Agents.MD — `web_checker` Guide for AI Agents

## 1. Project Overview

`web_checker` is a lightweight, single-binary Rust tool that checks whether a given HTTP/HTTPS URL is reachable (returns an HTTP `2xx` status code within a 5-second timeout).

It supports two modes from the same binary:
1. **Web Server Mode (default)**: Starts a local HTTP server (`http://127.0.0.1:3000` by default) serving **Link Desk**, a personal dark-themed browser interface with pinned sites, batch checking, and recent check history.
2. **CLI Mode**: Passing a URL positional argument (`cargo run -- https://example.com`) runs a single reachability check in the terminal and exits with code `0` on success or `1` on failure.

---

## 2. Repository Structure

- `Cargo.toml` / `Cargo.lock` — Package manifest and lockfile (Rust edition 2021). Uses `reqwest`, `hyper` (`0.14`), `tokio`, `serde`, `serde_json`, and `url`.
- `src/main.rs` — Thin entrypoint that wires modules, builds the Tokio runtime and shared `reqwest::Client`, and dispatches to web server or CLI mode.
- `src/checker.rs` — Core URL reachability domain logic:
  - `CheckResult` — Shared response struct for both API and CLI consumers.
  - `build_http_client` — Creates a `reqwest::Client` configured with a 5-second timeout.
  - `normalize_url` — Trims input, prepends `https://` if no scheme is given, validates URL syntax, and enforces `http`/`https` schemes only.
  - `check_url` — Performs the async `GET` request, measures latency (`elapsed_ms`), and returns a `CheckResult`.
  - Unit tests for URL normalization and scheme validation.
- `src/server.rs` — Async `hyper` HTTP/1 web server and JSON API handlers (`handle_request`, `run_server`, body size limiting, and offline end-to-end route tests).
- `src/cli.rs` — CLI argument parsing (`Mode`, `parse_args`, `print_help`), one-shot terminal runner (`run_cli_check`), and CLI parsing unit tests.
- `src/index.html` — Self-contained personal dark-theme web UI (HTML + CSS + vanilla JS), embedded directly into the binary via `include_str!("index.html")`.

---

## 3. HTTP API Contract

| Endpoint | Method | Description |
| --- | --- | --- |
| `/` or `/index.html` | `GET` | Serves `src/index.html` (`text/html; charset=utf-8`). |
| `/health` | `GET` | Returns `200 OK` with `{"status":"ok"}`. |
| `/api/check` | `POST` | Accepts JSON `{"url": "<target>"}` (max body `8 KiB`) and returns `CheckResult` JSON. |
| `/api/check?url=...` | `GET` | Accepts URL via query string and returns `CheckResult` JSON. |

`CheckResult` JSON shape (keep `src/checker.rs` and `src/index.html` in sync):
```json
{
  "url": "https://example.com/",
  "final_url": "https://example.com/",
  "reachable": true,
  "status": 200,
  "status_text": "200 OK",
  "elapsed_ms": 142,
  "error": null
}
```
- Returns `400 Bad Request` for invalid JSON or invalid/empty URLs.
- Returns `413 Payload Too Large` when request body exceeds `MAX_BODY_BYTES` (`8 KiB`).
- Returns `200 OK` for valid check requests even when the remote site is unreachable (inspect the `reachable` boolean and `error` field).

---

## 4. Common Commands

```bash
# Start the local web UI (default: http://127.0.0.1:3000)
cargo run

# Start on a custom port
cargo run -- --port 8080
PORT=8080 cargo run

# Run a one-shot CLI check
cargo run -- https://example.com

# Build and run all tests (works offline using Cargo.lock)
cargo build --offline
cargo test --offline

# Format and lint
cargo fmt --check
cargo clippy --all-targets
```

---

## 5. Generic Rust Best Practices

1. **Explicit Error Handling**:
   - Return `Result<T, E>` for fallible operations and propagate errors with `?`.
   - Avoid `.unwrap()` and `.expect()` on untrusted input, network I/O, or parsing in runtime code; reserve them for guaranteed invariants or test code.
2. **Async & Concurrency Hygiene**:
   - Never call blocking I/O or `std::thread::sleep` inside async Tokio tasks; use `tokio::time` or async primitives.
   - Reuse `reqwest::Client` across requests (it wraps an internal connection pool via `Arc` and is cheap to clone).
   - Always configure explicit network timeouts and cap incoming request body sizes to prevent resource exhaustion.
3. **Idiomatic Ownership & Types**:
   - Prefer borrowed slices (`&str`, `&[T]`) over owned allocations (`String`, `Vec<T>`) in function parameters unless ownership is required.
   - Model API payloads and CLI modes with strongly typed structs and enums (`serde::Serialize` / `Deserialize`) rather than ad-hoc string manipulation.
4. **Code Quality & Safety**:
   - Keep `unsafe` out of the codebase unless strictly necessary.
   - Keep code warning-free under `cargo build`, `cargo test`, and `cargo clippy`.
   - Keep functions focused, small, and easy to unit test in isolation.
5. **Minimal Dependencies**:
   - Avoid adding new crates when the standard library or existing dependencies already solve the problem cleanly.

---

## 6. Project-Specific Best Practices

1. **Single-Binary, Offline-Ready Packaging**:
   - `src/index.html` is embedded with `include_str!("index.html")`. Do not depend on external CDNs, remote fonts, or a Node/npm build pipeline so the app runs offline as a standalone binary.
   - Prefer crates and features already present in `Cargo.lock` when possible so builds remain fast and reproducible in offline/sandboxed environments.
2. **Preserve Dual-Mode Usability**:
   - Keep both `cargo run` (web server) and `cargo run -- <URL>` (CLI check) working whenever modifying `parse_args` or `main`.
3. **URL Validation & Security**:
   - All target URLs must pass through `normalize_url` before making outbound requests.
   - Only permit `http` and `https` schemes (reject `file://`, `ftp://`, `javascript:`, etc.).
   - Bind the local dev server to `127.0.0.1` by default so it is not unintentionally exposed to external networks.
4. **Frontend Conventions (`src/index.html`)**:
   - Keep the **personal dark theme** (`color-scheme: dark`, charcoal/ink surfaces with warm amber accents, monospace metadata, and subtle glow) consistent across any UI additions.
   - **Prevent XSS**: Never interpolate URLs, HTTP statuses, or error messages into `innerHTML`. Build elements via `document.createElement` and assign text with `textContent`; only render clickable `<a>` links for `http://` or `https://` URLs with `rel="noopener noreferrer"`.
   - Keep `localStorage` keys versioned (`web_checker_history_v1`, `web_checker_pins_v1`) and wrap storage reads/writes in `try/catch` so private browsing or quota errors never break the UI.
5. **Deterministic, Offline Tests**:
   - Never write tests that depend on external websites or internet connectivity.
   - For HTTP/API tests, spin up an ephemeral local `hyper` server on `127.0.0.1:0` (as in `web_routes_and_api_work_end_to_end`) and clean it up when the test finishes.
   - If you change UI text checked by tests (e.g. `"Link Desk"` in `src/server.rs`), update the corresponding test assertions and re-run `cargo test --offline`.
6. **Module Boundaries**:
   - Keep `src/main.rs` as a thin entrypoint; put URL checking logic in `src/checker.rs`, HTTP server/routing in `src/server.rs`, and CLI flag/output handling in `src/cli.rs`.
   - Keep module tests colocated in each module's `#[cfg(test)] mod tests` block.
