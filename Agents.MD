# Agents.MD — `web_checker` Guide for AI Agents

## 1. Project Overview

`web_checker` is a lightweight, single-binary Rust tool built around two modes from the same binary:

1. **Web Server Mode (default)**: Starts a local HTTP server (`http://127.0.0.1:3000` by default) serving a unified dark-themed **Home** launcher (`/`) with direct access to:
   - **Link Desk (`/checker`)**: A personal dark-themed browser interface to check whether an HTTP/HTTPS URL is reachable (HTTP `2xx` within a 5-second timeout), with pinned sites, batch checking, and recent check history.
   - **Prezzi Carburanti (`/fuel`)**: A dedicated, isolated module (`src/fuel/`) that fetches nearby Italian fuel prices based on a user-specified location (city, address, coordinates, or browser geolocation) using the official MIMIT Osservaprezzi Carburanti backend (`carburanti.mise.gov.it/ospzApi/search/zone`, powering `carburanti.mise.gov.it/ospzSearch`).
2. **CLI Mode**: Passing a URL positional argument (`cargo run -- https://example.com`) runs a single reachability check in the terminal and exits with code `0` on success or `1` on failure.

---

## 2. Repository Structure

- `Cargo.toml` / `Cargo.lock` — Package manifest and lockfile (Rust edition 2021). Uses `reqwest`, `hyper` (`0.14`), `tokio`, `serde`, `serde_json`, and `url`.
- `src/main.rs` — Thin entrypoint that wires modules (`cli`, `rest`, `server`, plus feature modules via `#[path = "<feature>/src/mod.rs"]`), builds the Tokio runtime and shared `reqwest::Client`, and dispatches to web server or CLI mode.
- `src/rest.rs` — Pure, feature-agnostic shared REST helper layer:
  - Reusable HTTP helpers (`MAX_BODY_BYTES`, `json_response`, `json_error_response`, `html_response`, `js_response`, `read_limited_body`, `query_param`, `health_response`, `not_found_response`) shared across all feature modules.
- `src/server.rs` — Async `hyper` HTTP/1 web server, central router (`handle_request`, `run_server`), embedded `home.html` and `nav.js`, and offline end-to-end route tests.
- `src/cli.rs` — CLI argument parsing (`Mode`, `parse_args`, `print_help`), one-shot terminal runner (`run_cli_check`), and CLI parsing unit tests.
- `src/nav.js` — Shared, injectable navigation menu Web Component (`<app-nav>`) served at `/assets/nav.js`. Single source of truth for top-level navigation items (`NAV_ITEMS`), Shadow DOM dark styling, automatic active-tab highlighting via `window.location.pathname`, and an optional `slot="extra"` area for page-specific badges/shortcuts.
- `src/home.html` — Self-contained dark-theme Home launcher page served at `/` with two primary action cards/buttons leading to `/checker` and `/fuel`.
- `src/web_checker/` — Self-contained feature module folder for URL reachability checking, split into `src/` (Rust code) and `template/` (HTML):
  - `src/web_checker/src/mod.rs` — Module entrypoint re-exporting `build_http_client`, `check_url`, `serve_checker_page`, `handle_post_check`, and `handle_get_check`.
  - `src/web_checker/src/checker.rs` — Core URL reachability domain logic (`CheckResult`, `build_http_client`, `normalize_url`, `check_url`) and unit tests.
  - `src/web_checker/src/handlers.rs` — REST handlers for `/api/check` (POST/GET) built on top of `crate::rest`, plus `serve_checker_page` embedding `../template/index.html`.
  - `src/web_checker/template/index.html` — Self-contained personal dark-theme **Link Desk** web UI served at `/checker`.
- `src/fuel/` — Self-contained feature module folder for fuel price lookup, split into `src/` (Rust code) and `template/` (HTML):
  - `src/fuel/src/mod.rs` — Module entrypoint re-exporting `serve_fuel_page`, `handle_post_fuel`, and `handle_get_fuel`.
  - `src/fuel/src/models.rs` — Request/response structs, coordinate & filter validation (`NormalizedFuelQuery`, `ServiceFilter`, `SortOrder`), upstream MISE & Nominatim DTOs, and unit tests.
  - `src/fuel/src/client.rs` — Async HTTP client for OpenStreetMap Nominatim geocoding (when a place name is given) and MIMIT Osservaprezzi zone search (`POST /ospzApi/search/zone`), with configurable `FuelApiConfig` endpoints for offline testing, filtering, sorting, and lowest-price summary aggregation.
  - `src/fuel/src/handlers.rs` — REST handlers for `/api/fuel` (POST/GET) built on top of `crate::rest`, `serve_fuel_page` embedding `../template/fuel.html`, and offline end-to-end tests using an ephemeral local `hyper` mock server.
  - `src/fuel/template/fuel.html` — Self-contained dark-theme **Prezzi Carburanti** UI served at `/fuel`.

---

## 3. HTTP API & Page Contract

| Endpoint | Method | Description |
| --- | --- | --- |
| `/` or `/index.html` | `GET` | Serves `src/home.html` (`text/html; charset=utf-8`), the launcher with buttons to `/checker` and `/fuel`. |
| `/checker` or `/checker/` | `GET` | Serves `src/web_checker/template/index.html` (`text/html; charset=utf-8`), the **Link Desk** reachability checker UI. |
| `/fuel` or `/fuel/` | `GET` | Serves `src/fuel/template/fuel.html` (`text/html; charset=utf-8`), the **Prezzi Carburanti** UI. |
| `/assets/nav.js` | `GET` | Serves `src/nav.js` (`application/javascript; charset=utf-8`), the injectable `<app-nav>` navigation Web Component. |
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
# Start the local web UI (Home: http://127.0.0.1:3000, Checker: /checker, Fuel: /fuel)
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
cargo clippy --all-targets --offline -- -D warnings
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
   - Model API payloads and CLI modes with strongly typed structs and enums (`serde::Serialize` / `Deserialize`) rather than ad-hoc string manipulation.
4. **Code Quality & Safety**:
   - Keep `unsafe` out of the codebase unless strictly necessary.
   - Keep code warning-free under `cargo build`, `cargo test`, and `cargo clippy --all-targets -- -D warnings`.
   - Keep functions focused, small, and easy to unit test in isolation.
5. **Minimal Dependencies**:
   - Avoid adding new crates when the standard library or existing dependencies already solve the problem cleanly.

---

## 6. Project-Specific Best Practices

1. **Single-Binary, Offline-Ready Packaging**:
   - All frontend assets (`src/home.html`, `src/nav.js`, `src/web_checker/template/index.html`, `src/fuel/template/fuel.html`) are embedded with `include_str!(...)`. Do not depend on external CDNs, remote fonts, or a Node/npm build pipeline so the app runs offline as a standalone binary.
   - Prefer crates and features already present in `Cargo.lock` when possible so builds remain fast and reproducible in offline/sandboxed environments.
2. **Preserve Dual-Mode Usability**:
   - Keep both `cargo run` (web server) and `cargo run -- <URL>` (CLI check) working whenever modifying `parse_args` or `main`.
3. **URL & Input Validation / Security**:
   - All URL-checker targets must pass through `normalize_url` before making outbound requests, permitting only `http` and `https` schemes.
   - Validate geographic coordinates (`lat` in `[-90, 90]`, `lng` in `[-180, 180]`, finite) and radius bounds (`1..=10` km) before calling upstream APIs.
   - Bind the local dev server to `127.0.0.1` by default so it is not unintentionally exposed to external networks.
4. **Frontend Conventions (`src/home.html`, `src/nav.js`, `src/web_checker/template/index.html`, `src/fuel/template/fuel.html`)**:
   - Keep the **personal dark theme** (`color-scheme: dark`, `#0c0e13` background, `#141720` elevated surfaces, warm amber `#f59e0b` and emerald `#10b981` accents, monospace metadata, and subtle radial glow) consistent across all pages, with aligned `820px` main containers.
   - **Unified Navigation**: Never hardcode page navigation menus inside individual HTML files. Always include `<script src="/assets/nav.js"></script>` in `<head>` and place `<app-nav></app-nav>` at the top of `<main class="container">` (optionally passing page-specific badges into `slot="extra"`). Register new pages once in `NAV_ITEMS` inside `src/nav.js`.
   - **Prevent XSS**: Never interpolate URLs, HTTP statuses, station names, addresses, or error messages into `innerHTML`. Build elements via `document.createElement` and assign text with `textContent`; only render clickable `<a>` links for `http://` or `https://` URLs with `rel="noopener noreferrer"`.
   - Keep `localStorage` keys versioned (`web_checker_history_v1`, `web_checker_pins_v1`, `web_checker_fuel_history_v1`) and wrap storage reads/writes in `try/catch` so private browsing or quota errors never break the UI.
5. **Deterministic, Offline Tests**:
   - Never write tests that depend on external websites or internet connectivity.
   - Parameterize external API base URLs (as in `FuelApiConfig`) and spin up an ephemeral local `hyper` mock server on `127.0.0.1:0` to verify full HTTP request/response flows offline.
   - Whenever UI text or routes checked by tests change (e.g. `/` vs `/checker` vs `/fuel` in `src/server.rs`), update the corresponding test assertions and re-run `cargo test --offline`.
6. **Module Boundaries & Feature Isolation**:
   - Keep `src/main.rs` as a thin entrypoint; put shared REST utilities in `src/rest.rs`, HTTP routing in `src/server.rs`, and CLI handling in `src/cli.rs`.
   - Organize every vertical feature in its own folder under `src/<feature>/` with two dedicated subfolders:
     - `src/<feature>/src/` — all Rust source files (`mod.rs`, domain logic/models/client, and `handlers.rs`), wired in `src/main.rs` via `#[path = "<feature>/src/mod.rs"] mod <feature>;`.
     - `src/<feature>/template/` — all HTML templates for that feature, embedded via `include_str!("../template/<page>.html")` inside `handlers.rs`.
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

### Standard Process for Implementing New Feature Pages/Modules

Follow this workflow whenever adding a new page + REST feature to `web_checker`:

1. **Verify Upstream Contracts First**: Before writing DTOs, confirm the exact upstream endpoint URL, HTTP method, headers, and real JSON field types (including nullable fields or string-encoded numbers).
2. **Reuse `src/rest.rs` Primitives**: Build new HTTP handlers on top of `rest::read_limited_body`, `rest::json_response`, `rest::json_error_response`, `rest::html_response`, `rest::js_response`, and `rest::query_param` instead of duplicating `hyper` boilerplate.
3. **Create an Isolated Feature Folder (`src/<feature>/`) with `src/` and `template/`**:
   - `src/<feature>/src/mod.rs` — clean public re-exports for `server.rs`.
   - `src/<feature>/src/models.rs` — strongly typed request/response structs, input validation, and unit tests.
   - `src/<feature>/src/client.rs` (or domain logic file) — async upstream HTTP logic parameterized with a `Config` struct holding endpoint URLs (defaulting to production URLs) so tests can redirect traffic to a local mock server.
   - `src/<feature>/src/handlers.rs` — thin `hyper` handlers bridging `crate::rest` and domain logic, embedding `include_str!("../template/<feature>.html")`, plus offline mock-server end-to-end tests.
   - `src/<feature>/template/<feature>.html` — self-contained dark-theme UI using XSS-safe DOM APIs (`createElement` + `textContent`), versioned `localStorage` keys, and `<script src="/assets/nav.js"></script>` + `<app-nav>` for navigation.
4. **Wire Routes & Unified Navigation**:
   - Declare `#[path = "<feature>/src/mod.rs"] mod <feature>;` in `src/main.rs`.
   - Register page and `/api/<feature>` routes in `src/server.rs` and update startup logs + route tests.
   - Add the new route entry once to `NAV_ITEMS` in `src/nav.js` (and add a launcher card in `src/home.html` if it is a primary tool).
5. **Run Full Offline Verification**:
   - Format modified files (`rustfmt --edition 2021 ...`).
   - Run `cargo build --offline`, `cargo test --offline`, and `cargo clippy --all-targets --offline -- -D warnings`.
   - Update `Agents.MD` with any new routes, JSON contracts, modules, or conventions.
