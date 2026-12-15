# Agents.MD — `web_checker` Guide for AI Agents

## 1. Project Overview

`web_checker` is a lightweight, single-binary Rust web server (`http://0.0.0.0:8080` by default, Cloud Run ready) serving a unified dark-themed **Home** launcher (`/`) with direct access to:

- **Link Desk (`/checker`)**: A personal dark-themed browser interface to check whether an HTTP/HTTPS URL is reachable (HTTP `2xx` within a 5-second timeout), with pinned sites, batch checking, and recent check history.
- **Prezzi Carburanti (`/fuel`)**: A dedicated, isolated module (`src/fuel/`) that fetches nearby Italian fuel prices based on a user-specified location (city, address, coordinates, or browser geolocation) using the official MIMIT Osservaprezzi Carburanti backend (`carburanti.mise.gov.it/ospzApi/search/zone`, powering `carburanti.mise.gov.it/ospzSearch`).

---

## 2. Repository Structure

- `Cargo.toml` / `Cargo.lock` — Package manifest and lockfile (Rust edition 2021). Uses `reqwest` (`rustls-tls`, zero OpenSSL runtime dependency), `hyper` (`0.14`), `tokio` (including `signal` for graceful `SIGTERM` shutdown), `serde`, `serde_json`, and `url`, plus stripped thin-LTO `[profile.release]`.
- `Dockerfile` / `.dockerignore` — Multi-stage container build (`rust:1-slim-bookworm` → `gcr.io/distroless/cc-debian12:nonroot`) ready for Google Cloud Run continuous deployment from GitHub.
- `src/main.rs` — Thin entrypoint that wires modules (`rest`, `server`, plus feature modules via `#[path = "<feature>/src/mod.rs"]`), parses `HOST`/`--host` (default `0.0.0.0`), `PORT`/`--port` (default `8080`), and `--help`, builds the Tokio runtime and shared `reqwest::Client`, and starts the web server.
- `src/rest.rs` — Pure, feature-agnostic shared REST helper layer:
  - Reusable HTTP helpers (`MAX_BODY_BYTES`, `json_response`, `json_error_response`, `html_response`, `js_response`, `css_response`, `read_limited_body`, `query_param`, `health_response`, `not_found_response`) shared across all feature modules.
- `src/server.rs` — Async `hyper` HTTP/1 web server with graceful `SIGTERM`/`SIGINT` shutdown, central router (`handle_request`, `run_server`), embedded `home.html`, `nav.js`, and shared stylesheets (`styles/base.css`, `styles/nav.css`, `styles/home.css`), plus offline end-to-end route tests.
- `src/nav.js` — Shared, injectable navigation menu Web Component (`<app-nav>`) served at `/assets/nav.js`. Pure JS with zero embedded CSS (loads `/assets/nav.css` inside its Shadow DOM), single source of truth for `NAV_ITEMS`, automatic active-tab highlighting, and `slot="extra"`.
- `src/home.html` — Pure semantic HTML Home launcher page served at `/` (links `/assets/base.css`, `/assets/home.css`, and `/assets/nav.js`).
- `src/styles/` — Shared dedicated CSS stylesheets:
  - `src/styles/base.css` — Shared dark-theme design tokens (`:root`), reset, container layout, cards, buttons, input shells, spinner, and footer.
  - `src/styles/nav.css` — Dedicated stylesheet for `<app-nav>` Shadow DOM.
  - `src/styles/home.css` — Home launcher layout and card styles.
- `src/web_checker/` — Self-contained feature module folder for URL reachability checking, split into `src/`, `style/`, and `template/`:
  - `src/web_checker/src/mod.rs` — Module entrypoint re-exporting `build_http_client`, `serve_checker_page`, `serve_checker_css`, `handle_post_check`, and `handle_get_check`.
  - `src/web_checker/src/checker.rs` — Core URL reachability domain logic (`CheckResult`, `build_http_client`, `normalize_url`, `check_url`) and unit tests.
  - `src/web_checker/src/handlers.rs` — REST handlers for `/api/check` (POST/GET) built on top of `crate::rest`, plus `serve_checker_page` (`../template/index.html`) and `serve_checker_css` (`../style/checker.css`).
  - `src/web_checker/style/checker.css` — Dedicated stylesheet for **Link Desk** (`/assets/checker.css`).
  - `src/web_checker/template/index.html` — Pure HTML + JS **Link Desk** UI served at `/checker` (no embedded `<style>`).
- `src/fuel/` — Self-contained feature module folder for fuel price lookup, split into `src/`, `style/`, and `template/`:
  - `src/fuel/src/mod.rs` — Module entrypoint re-exporting `serve_fuel_page`, `serve_fuel_css`, `handle_post_fuel`, and `handle_get_fuel`.
  - `src/fuel/src/models.rs` — Request/response structs, coordinate & filter validation (`NormalizedFuelQuery`, `ServiceFilter`, `SortOrder`), upstream MISE & Nominatim DTOs, and unit tests.
  - `src/fuel/src/client.rs` — Async HTTP client for OpenStreetMap Nominatim geocoding (when a place name is given) and MIMIT Osservaprezzi zone search (`POST /ospzApi/search/zone`), with configurable `FuelApiConfig` endpoints for offline testing, filtering, sorting, and lowest-price summary aggregation.
  - `src/fuel/src/handlers.rs` — REST handlers for `/api/fuel` (POST/GET) built on top of `crate::rest`, `serve_fuel_page` (`../template/fuel.html`), `serve_fuel_css` (`../style/fuel.css`), and offline end-to-end tests using an ephemeral local `hyper` mock server.
  - `src/fuel/style/fuel.css` — Dedicated stylesheet for **Prezzi Carburanti** (`/assets/fuel.css`).
  - `src/fuel/template/fuel.html` — Pure HTML + JS **Prezzi Carburanti** UI served at `/fuel` (no embedded `<style>`).

---

## 3. HTTP API & Page Contract

| Endpoint | Method | Description |
| --- | --- | --- |
| `/` or `/index.html` | `GET` | Serves `src/home.html` (`text/html; charset=utf-8`), the launcher with buttons to `/checker` and `/fuel`. |
| `/checker` or `/checker/` | `GET` | Serves `src/web_checker/template/index.html` (`text/html; charset=utf-8`), the **Link Desk** reachability checker UI. |
| `/fuel` or `/fuel/` | `GET` | Serves `src/fuel/template/fuel.html` (`text/html; charset=utf-8`), the **Prezzi Carburanti** UI. |
| `/assets/nav.js` | `GET` | Serves `src/nav.js` (`application/javascript; charset=utf-8`), the injectable `<app-nav>` navigation Web Component. |
| `/assets/base.css` | `GET` | Serves `src/styles/base.css` (`text/css; charset=utf-8`), shared dark-theme tokens and common UI primitives. |
| `/assets/nav.css` | `GET` | Serves `src/styles/nav.css` (`text/css; charset=utf-8`), Shadow DOM stylesheet for `<app-nav>`. |
| `/assets/home.css` | `GET` | Serves `src/styles/home.css` (`text/css; charset=utf-8`), Home launcher page styles. |
| `/assets/checker.css` | `GET` | Serves `src/web_checker/style/checker.css` (`text/css; charset=utf-8`), Link Desk page styles. |
| `/assets/fuel.css` | `GET` | Serves `src/fuel/style/fuel.css` (`text/css; charset=utf-8`), Prezzi Carburanti page styles. |
| `/health` | `GET` | Returns `200 OK` with `{"status":"ok"}`. |
| `/api/check` | `POST` | Accepts JSON `{"url": "<target>"}` (max body `8 KiB`) and returns `CheckResult` JSON. |
| `/api/check?url=...` | `GET` | Accepts URL via query string and returns `CheckResult` JSON. |
| `/api/fuel` | `POST` | Accepts JSON location search payload (max body `8 KiB`) and returns `FuelSearchResponse` JSON. |
| `/api/fuel?location=...` | `GET` | Accepts `location` (or `lat` & `lng`), optional `radius`, `fuel_type`, `service`, `sort` via query string and returns `FuelSearchResponse` JSON. |

### `CheckResult` JSON shape (keep `src/web_checker/src/checker.rs` and `src/web_checker/template/index.html` in sync)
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

### `/api/fuel` Request & `FuelSearchResponse` JSON shape (keep `src/fuel/src/models.rs` and `src/fuel/template/fuel.html` in sync)

Request (`POST /api/fuel`):
```json
{
  "location": "Roma",
  "radius": 5,
  "fuel_type": "all",
  "service": "all",
  "sort": "price"
}
```
*(Alternatively pass `"lat": 41.9028, "lng": 12.4964`, or `"location": "41.9028, 12.4964"` to skip geocoding. `radius` defaults to `5` and must be within `1..=10` km.)*

Response (`200 OK`):
```json
{
  "query": "Roma",
  "resolved_location": "Roma, Roma Capitale, Lazio, Italia",
  "center": { "lat": 41.9028, "lng": 12.4964 },
  "radius_km": 5,
  "elapsed_ms": 420,
  "total_stations": 12,
  "summary": {
    "lowest_benzina": 1.819,
    "lowest_gasolio": 1.729,
    "lowest_gpl": 0.729,
    "lowest_metano": null
  },
  "stations": [
    {
      "id": 52684,
      "name": "IP TERMINI",
      "brand": "Api-Ip",
      "address": null,
      "lat": 41.9011,
      "lng": 12.5047,
      "distance_km": 0.7126,
      "updated_at": "2026-12-14T16:56:56+01:00",
      "min_price": 1.819,
      "fuels": [
        { "name": "Benzina", "price": 1.819, "is_self": true, "fuel_id": 1 }
      ]
    }
  ],
  "source": "https://carburanti.mise.gov.it/ospzSearch"
}
```
- Returns `400 Bad Request` for invalid JSON, missing/invalid location or coordinates, invalid radius, or unsupported filter values.
- Returns `404 Not Found` when a place name cannot be resolved by the geocoder.
- Returns `413 Payload Too Large` when request body exceeds `MAX_BODY_BYTES` (`8 KiB`).
- Returns `502 Bad Gateway` when upstream MIMIT or Nominatim requests fail or return invalid payloads.

---

## 4. Common Commands

```bash
# Start the web server (default: http://0.0.0.0:8080; Home: /, Checker: /checker, Fuel: /fuel)
cargo run

# Start on loopback / custom port for local development
cargo run -- --host 127.0.0.1 --port 3000
HOST=127.0.0.1 PORT=3000 cargo run

# Build and run all tests (works offline using Cargo.lock)
cargo build --offline
cargo build --release --offline
cargo test --offline

# Format and lint
cargo fmt --check
cargo clippy --all-targets --offline -- -D warnings

# Google Cloud Run deployment (one-time API enablement)
gcloud services enable run.googleapis.com cloudbuild.googleapis.com artifactregistry.googleapis.com
```

---

## 5. Generic Rust Best Practices

1. **Explicit Error Handling**:
   - Return `Result<T, E>` for fallible operations and propagate errors with `?`.
   - Avoid `.unwrap()` and `.expect()` on untrusted input, network I/O, or parsing in runtime code; reserve them for guaranteed invariants or test code.
2. **Async & Concurrency Hygiene**:
   - Never call blocking I/O or `std::thread::sleep` inside async Tokio tasks; use `tokio::time` or async primitives.
   - Reuse `reqwest::Client` across requests (it wraps an internal connection pool via `Arc` and is cheap to clone). Use per-request `.timeout(...)` when a specific upstream needs a different timeout than the client default.
   - Always configure explicit network timeouts and cap incoming request body sizes to prevent resource exhaustion.
3. **Idiomatic Ownership & Types**:
   - Prefer borrowed slices (`&str`, `&[T]`) over owned allocations (`String`, `Vec<T>`) in function parameters unless ownership is required.
   - Model API payloads and startup options with strongly typed structs and enums (`serde::Serialize` / `Deserialize`) rather than ad-hoc string manipulation.
4. **Code Quality & Safety**:
   - Keep `unsafe` out of the codebase unless strictly necessary.
   - Keep code warning-free under `cargo build`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
   - Keep functions focused, small, and easy to unit test in isolation.
5. **Minimal Dependencies**:
   - Avoid adding new crates when the standard library or existing dependencies already solve the problem cleanly.

---

## 6. Project-Specific Best Practices

1. **Single-Binary, Offline-Ready Packaging**:
   - All frontend assets (`src/home.html`, `src/nav.js`, `src/styles/*.css`, `src/web_checker/template/index.html`, `src/web_checker/style/checker.css`, `src/fuel/template/fuel.html`, `src/fuel/style/fuel.css`) are embedded with `include_str!(...)`. Do not depend on external CDNs, remote fonts, or a Node/npm build pipeline so the app runs offline as a standalone binary.
   - Prefer crates and features already present in `Cargo.lock` when possible so builds remain fast and reproducible in offline/sandboxed environments.
2. **URL & Input Validation / Security**:
   - All URL-checker targets must pass through `normalize_url` before making outbound requests, permitting only `http` and `https` schemes.
   - Validate geographic coordinates (`lat` in `[-90, 90]`, `lng` in `[-180, 180]`, finite) and radius bounds (`1..=10` km) before calling upstream APIs.
   - Default bind address is `0.0.0.0:8080` (`HOST`/`PORT` env vars) for container / Cloud Run compatibility; pass `--host 127.0.0.1` or `HOST=127.0.0.1` when restricting to loopback locally.
3. **Frontend Conventions (HTML, JS, CSS)**:
   - **No Inline or Embedded CSS**: Never put `<style>` tags in HTML files, `style="..."` inline attributes, or CSS strings inside `.js` files. Place shared theme tokens and reusable component styles in `src/styles/base.css`, navigation styles in `src/styles/nav.css`, and feature-specific styles in `src/<feature>/style/<feature>.css`.
   - Keep the **personal dark theme** (`color-scheme: dark`, `#0c0e13` background, `#141720` elevated surfaces, warm amber `#f59e0b` and emerald `#10b981` accents, monospace metadata, and subtle radial glow) consistent across all pages, with aligned `820px` main containers.
   - **Unified Navigation**: Never hardcode page navigation menus inside individual HTML files. Always include `<script src="/assets/nav.js"></script>` in `<head>` and place `<app-nav></app-nav>` at the top of `<main class="container">` (optionally passing page-specific badges into `slot="extra"`). Register new pages once in `NAV_ITEMS` inside `src/nav.js`.
   - **Prevent XSS**: Never interpolate URLs, HTTP statuses, station names, addresses, or error messages into `innerHTML`. Build elements via `document.createElement` and assign text with `textContent`; only render clickable `<a>` links for `http://` or `https://` URLs with `rel="noopener noreferrer"`.
   - Keep `localStorage` keys versioned (`web_checker_history_v1`, `web_checker_pins_v1`, `web_checker_fuel_history_v1`) and wrap storage reads/writes in `try/catch` so private browsing or quota errors never break the UI.
4. **Deterministic, Offline Tests**:
   - Never write tests that depend on external websites or internet connectivity.
   - Parameterize external API base URLs (as in `FuelApiConfig`) and spin up an ephemeral local `hyper` mock server on `127.0.0.1:0` to verify full HTTP request/response flows offline.
   - Whenever UI text or routes checked by tests change (e.g. `/` vs `/checker` vs `/fuel` in `src/server.rs`), update the corresponding test assertions and re-run `cargo test --offline`.
5. **Module Boundaries & Feature Isolation**:
   - Keep `src/main.rs` as a thin entrypoint; put shared REST utilities in `src/rest.rs` and HTTP routing in `src/server.rs`.
   - Organize every vertical feature in its own folder under `src/<feature>/` with three dedicated subfolders:
     - `src/<feature>/src/` — all Rust source files (`mod.rs`, domain logic/models/client, and `handlers.rs`), wired in `src/main.rs` via `#[path = "<feature>/src/mod.rs"] mod <feature>;`.
     - `src/<feature>/style/` — dedicated `.css` stylesheet(s) for that feature, embedded via `include_str!("../style/<feature>.css")` inside `handlers.rs` and served via `rest::css_response`.
     - `src/<feature>/template/` — pure HTML templates for that feature (no `<style>` tags), embedded via `include_str!("../template/<page>.html")` inside `handlers.rs`.
   - Keep module tests colocated in each module's `#[cfg(test)] mod tests` block.

---

## 7. Changelog & Implementation Processes

### Summary of Recent Changes

1. **Shared REST Layer Extraction (`src/rest.rs`)**
   - Promoted core HTTP primitives to `pub` (`MAX_BODY_BYTES`, `json_response`, `read_limited_body`) and added `json_error_response`, `html_response`, and `query_param` so every feature module shares identical body-size protection, JSON/HTML headers, and query-string parsing.

2. **Isolated Fuel Prices Module (`src/fuel/`)**
   - Created a standalone folder module (`src/fuel/mod.rs`, `models.rs`, `client.rs`, `handlers.rs`, `fuel.html`) with zero new Cargo dependencies.
   - Integrated MIMIT Osservaprezzi Carburanti (`POST https://carburanti.mise.gov.it/ospzApi/search/zone`), verifying the live response schema (notably string-encoded `distance`, nullable `address`, nested `location` and `fuels` arrays, and `insertDate` on each station).
   - Added flexible user location resolution: direct coordinate parsing (`"lat, lng"`), explicit `lat`/`lng` fields (used by browser Geolocation), and place-name geocoding via OpenStreetMap Nominatim (`countrycodes=it`).
   - Added `/fuel` embedded HTML UI with dark-theme parity, quick city chips, instant client-side filtering (fuel type, Self/Servito, price/distance sorting), summary KPIs, and `localStorage` search history.
   - Added unit tests (`models.rs`) and an offline end-to-end mock-server test (`handlers.rs`) covering geocoding, MISE zone lookup, filtering/sorting, 404/400 error cases, and HTML page serving.

3. **Home Launcher Page & Multi-Page Navigation (`src/home.html`, `src/server.rs`, `src/index.html`, `src/fuel/fuel.html`)**
   - Created `src/home.html` and routed `GET /` (and `/index.html`) to it, presenting two dedicated buttons/cards:
     - **Apri Link Desk →** (`/checker`) for website reachability checking.
     - **Apri Prezzi Carburanti →** (`/fuel`) for local fuel prices lookup.
   - Moved the Link Desk UI (`src/index.html`) to `GET /checker` (and `/checker/`) and added consistent cross-page navigation links (`Home`, `Link Desk`, `Prezzi Carburanti`) across all pages.
   - Updated startup logs and end-to-end route tests in `src/server.rs` to verify `/`, `/checker`, `/fuel`, `/api/check`, `/api/fuel`, and `404` handling.

4. **Unified Injectable Navigation Menu (`src/nav.js`, `src/rest.rs`, `src/server.rs`)**
   - Created `src/nav.js`, a Shadow DOM Web Component (`<app-nav>`) embedded into the binary and served at `GET /assets/nav.js` via `rest::js_response`.
   - Removed all hardcoded navigation markup and CSS from `src/home.html`, `src/index.html`, and `src/fuel/fuel.html`, replacing them with `<script src="/assets/nav.js"></script>` + `<app-nav>` (using `slot="extra"` for contextual elements like `Focus /` on `/checker` and `Fonte: Osservaprezzi MIMIT ↗` on `/fuel`).
   - Aligned main container widths (`820px`) across all pages so switching tabs never shifts the top navigation bar horizontally.
   - Added offline tests in `src/server.rs` verifying `/assets/nav.js` headers/content and `<app-nav>` inclusion across `/`, `/checker`, and `/fuel`.

5. **Symmetric Feature Folder Layout (`<feature>/src/` + `<feature>/template/`)**
   - Reorganized `src/fuel/` into `src/fuel/src/` (`mod.rs`, `models.rs`, `client.rs`, `handlers.rs`) and `src/fuel/template/` (`fuel.html`).
   - Extracted the URL reachability feature into its own symmetric folder `src/web_checker/` with `src/web_checker/src/` (`mod.rs`, `checker.rs`, `handlers.rs`) and `src/web_checker/template/` (`index.html`).
   - Moved `/api/check` handlers out of `src/rest.rs` into `src/web_checker/src/handlers.rs`, leaving `src/rest.rs` as a pure feature-agnostic REST helper layer.
   - Wired both feature modules cleanly in `src/main.rs` via `#[path = "fuel/src/mod.rs"]` and `#[path = "web_checker/src/mod.rs"]`.

6. **Dedicated External CSS Architecture (`src/styles/`, `src/web_checker/style/`, `src/fuel/style/`)**
   - Extracted all shared design tokens and common primitives (`:root`, layout, `.card`, `.input-shell`, `.btn`, `.btn-subtle`, `.spinner`, `footer`) into `src/styles/base.css`.
   - Extracted `<app-nav>` Shadow DOM styles out of `src/nav.js` into `src/styles/nav.css`, loaded via `<link rel="stylesheet" href="/assets/nav.css">`.
   - Extracted page-specific styles into `src/styles/home.css`, `src/web_checker/style/checker.css`, and `src/fuel/style/fuel.css`, eliminating all `<style>` blocks from HTML templates and all CSS strings from JS.
   - Added `rest::css_response` (`text/css; charset=utf-8`), wired `/assets/*.css` routes in `src/server.rs`, and added automated assertions verifying every CSS route serves cleanly and no HTML/JS file contains embedded `<style>` blocks.

7. **Removal of Legacy CLI Reachability Script (`src/cli.rs`, `src/main.rs`)**
   - Deleted `src/cli.rs` and removed the one-shot CLI URL reachability mode (`Mode::CliCheck` / `run_cli_check`).
   - Kept lightweight server startup option parsing (`--port`, `-p`, `PORT`, `--help`) directly in `src/main.rs` with unit tests, preserving the Home (`/`), Link Desk (`/checker`), and Prezzi Carburanti (`/fuel`) web pages unchanged.

8. **Google Cloud Run Deployment Readiness (`Dockerfile`, `.dockerignore`, `Cargo.toml`, `src/main.rs`, `src/server.rs`)**
   - Switched `reqwest` from OpenSSL (`native-tls`) to pure-Rust `rustls-tls` so the compiled binary runs natively on `gcr.io/distroless/cc-debian12:nonroot` without any system `libssl`/`libcrypto` runtime dependency.
   - Added `[profile.release]` (`lto = "thin"`, `codegen-units = 1`, `strip = true`) to minimize release binary size, container storage, and cold start latency.
   - Updated `src/main.rs` and `src/server.rs` to bind `0.0.0.0:$PORT` (default `8080`, configurable via `HOST`/`PORT` env vars or `--host`/`--port` flags) and handle graceful shutdown on `SIGTERM` and `SIGINT` (`tokio::signal`).
   - Added a multi-stage `Dockerfile` (`rust:1-slim-bookworm` matching Debian 12 glibc → `gcr.io/distroless/cc-debian12:nonroot`) with dependency layer caching and `.dockerignore` excluding `target/` and `.git/`.

### Standard Process for Implementing New Feature Pages/Modules

Follow this workflow whenever adding a new page + REST feature to `web_checker`:

1. **Verify Upstream Contracts First**: Before writing DTOs, confirm the exact upstream endpoint URL, HTTP method, headers, and real JSON field types (including nullable fields or string-encoded numbers).
2. **Reuse `src/rest.rs` Primitives**: Build new HTTP handlers on top of `rest::read_limited_body`, `rest::json_response`, `rest::json_error_response`, `rest::html_response`, `rest::js_response`, `rest::css_response`, and `rest::query_param` instead of duplicating `hyper` boilerplate.
3. **Create an Isolated Feature Folder (`src/<feature>/`) with `src/`, `style/`, and `template/`**:
   - `src/<feature>/src/mod.rs` — clean public re-exports for `server.rs`.
   - `src/<feature>/src/models.rs` — strongly typed request/response structs, input validation, and unit tests.
   - `src/<feature>/src/client.rs` (or domain logic file) — async upstream HTTP logic parameterized with a `Config` struct holding endpoint URLs (defaulting to production URLs) so tests can redirect traffic to a local mock server.
   - `src/<feature>/src/handlers.rs` — thin `hyper` handlers bridging `crate::rest` and domain logic, embedding `include_str!("../template/<feature>.html")` and `include_str!("../style/<feature>.css")`, plus offline mock-server end-to-end tests.
   - `src/<feature>/style/<feature>.css` — dedicated feature stylesheet leveraging shared custom properties from `src/styles/base.css`.
   - `src/<feature>/template/<feature>.html` — pure HTML + JS UI (zero `<style>` tags or inline styles) linking `/assets/base.css`, `/assets/<feature>.css`, and `/assets/nav.js` with `<app-nav>`, using XSS-safe DOM APIs (`createElement` + `textContent`) and versioned `localStorage` keys.
4. **Wire Routes & Unified Navigation**:
   - Declare `#[path = "<feature>/src/mod.rs"] mod <feature>;` in `src/main.rs`.
   - Register page, `/assets/<feature>.css`, and `/api/<feature>` routes in `src/server.rs` and update startup logs + route tests.
   - Add the new route entry once to `NAV_ITEMS` in `src/nav.js` (and add a launcher card in `src/home.html` if it is a primary tool).
5. **Run Full Offline Verification**:
   - Format modified files (`rustfmt --edition 2021 ...`).
   - Run `cargo build --offline`, `cargo test --offline`, and `cargo clippy --all-targets --offline -- -D warnings`.
   - Update `Agents.MD` with any new routes, JSON contracts, modules, or conventions.
