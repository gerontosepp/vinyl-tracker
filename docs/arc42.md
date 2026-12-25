# Arc42 Architecture Documentation: Vinyl Tracker (AntiGrafity)

This document describes the software architecture of the **Vinyl Tracker** (AntiGrafity) application. It follows the [Arc42 template](https://arc42.org/).

## 1. Introduction and Goals

The **Vinyl Tracker** is a personal web application designed for vinyl enthusiasts to catalog their record collection and track listening habits.

### 1.1 Requirements Overview
- **Catalog Management**: Users can scan barcodes on vinyl records to automatically retrieve metadata (via the Discogs API) and add them to their personal collection.
- **Listening History**: Users can log when they listen to a record, creating a history of their listening habits.
- **Listening History Maintenance**: Users can explicitly delete individual listen events or reset their complete listening history from the Settings area.
- **Analytics**: Users can view statistics about their most played records and listening trends over time.
- **Collection Insights**: Dashboard provides Discogs collection value estimation and genre distribution from live analytics endpoints.
- **Multi-User**: Supports multiple users, each with their own collection and Discogs integration.
- **Barcode & QR Scanning**: Supports both mobile/desktop camera scanning (`html5-qrcode`) and hands-free handheld hardware scanners (e.g. Eyoyo EY-009P via global HID keyboard wedge listener in `ScannerService`) with configurable modes (Hardware, Camera, Hybrid) and live diagnostic testing.
- **QR Code Generation & Batch Export**: Ability to export the entire collection as a printable PDF from Settings, or selectively export marked records from the Collection view with quick selection reset.


### 1.2 Quality Goals
- **Maintainability**: High test coverage (>80%) and modular code structure.
- **Usability**: Responsive, modern, and aesthetically pleasing UI with intuitive interactions (glassmorphism, micro-animations, informative empty states).
- **Privacy**: Self-hosted solution where user data remains under their control; Discogs tokens are encrypted.
- **Reliability**: Robust handling of external API failures (Discogs) and database integrity.

### 1.3 Stakeholders
- **Users**: Vinyl collectors who want to organize their collection and see listening stats.
- **Developers**: Contributors maintaining and extending the open-source project.

## 2. Architecture Constraints

- **Technology Stack**:
    - **Backend**: Rust 2024 (Axum 0.8, Tokio, Tower-HTTP, SQLx 0.9). The former Spring Boot backend was replaced ([ADR-0001](adr/0001-backend-migration-spring-boot-zu-rust-axum.md)).
    - **Frontend**: Angular 22 (TypeScript, Signals, Tailwind CSS).
    - **MCP Server**: Rust (`rmcp` SDK), eingebettet im Backend als Streamable HTTP unter `/api/mcp` sowie als dünnes stdio-Binary (`mcp/`); gemeinsame Implementierung in `backend/crates/vinyl-mcp` ([ADR-0029](adr/0029-eingebetteter-mcp-server-streamable-http.md)).
    - **Database**: PostgreSQL 16.
    - **Caching & Rate Limiting**: `moka` (in-memory caches), `governor` (Discogs client and auth endpoints).
    - **Migrations**: `sqlx::migrate` (`backend/migrations/<n>_<name>.sql`, embedded at compile time, history in `_sqlx_migrations`; the one-time import of refinery/Flyway histories was removed after v1.0.0, [ADR-0017](adr/0017-datenbank-migrationen-mit-sqlx-migrate.md)).
    - **API Errors**: RFC 7807 Problem Details (`AppError` → `ProblemDetail`). No OpenAPI/Swagger endpoint.
    - **Containerization**: Docker & Docker Compose (`cargo-chef` multi-stage build).
- **License**: MIT License (Open Source).
- **Deployment**: Self-hosted via Docker Compose.
- **Browser Constraints**: Requires HTTPS (or localhost) for webcam access (Barcode scanning).

## 3. System Scope and Context

### 3.1 Business Context
The system acts as a personal catalog and usage tracker.
- **User**: Interacts with the Frontend via Browser/Mobile.
- **AI Assistant**: Interacts with the system via the native Rust Model Context Protocol (MCP) Server.
- **Discogs API**: External system used to fetch metadata (Artist, Title, Year, Cover Art) based on barcodes or search queries.
- **Roon Core**: Local music server (WebSocket over `ws://<ip>:9330/api` using binary MOO/1 protocol) used for direct zone selection and album playback ('Play Now').

**Context Diagram**:
```mermaid
graph LR
    User((Vinyl Collector)) -->|Uses| Frontend[Frontend SPA]
    AIAssistant((AI Assistant)) -->|Streamable HTTP /api/mcp oder stdio| MCPServer[Rust MCP Server]
    MCPServer -->|REST API Calls| Backend[Backend API]
    Frontend -->|REST API Calls| Backend
    Backend -->|Persists Data| DB[(PostgreSQL)]
    Backend -->|Fetches Metadata| Discogs[Discogs API]
    Backend -->|WebSocket MOO/1| RoonCore[Roon Core]
```

### 3.2 Technical Context
- **Protocol**: HTTP/HTTPS (REST), WebSocket (MOO/1 protocol for Roon Core).
- **Format**: JSON, PDF (for exports).
- **Security**: JWT-based authentication with backend-managed HttpOnly cookies as primary mechanism and Bearer header fallback for constrained environments; personal hashed MCP tokens (`mcp_token`, Bearer on `/api/mcp`, revoked on password reset/block/delete); BCrypt password hashing and AES-256-GCM encryption for Discogs API tokens.

## 4. Solution Strategy

- **Micro-Architecture**: Separation of Frontend (SPA) and Backend (REST API) to allow independent scaling and technology evolution.
- **Container-First**: The entire application is packaged as Docker containers to ensure consistent environments from development to production.
- **External Integration**: Rely on Discogs for rich metadata instead of building a proprietary database.
- **Resilience Strategy**: A `governor` rate limiter keeps the Discogs client within the API limit (60 requests per minute); server-side request timeouts (30 s / 300 s for long-running Discogs operations) bound hanging upstream calls. There are no automatic retries.
- **Caching Strategy**: `moka` in-memory caches for Discogs release details (24 h), price suggestions (1 h), Vinyl versions of a master (24 h), marketplace stats (1 h) and proxied cover images (24 h); prices and formats are additionally persisted in `record_cache`.
- **Testing**: rigorous automated testing (Unit & Integration) enforced by CI pipelines.

## 5. Building Block View

### 5.1 Level 1: Whitebox Overview

The system consists of three main containers:

| Building Block | Description | Technology |
| :--- | :--- | :--- |
| **Frontend** | Single Page Application handling UI, routing, and device integration (Camera & HID Scanner). | Angular 22, Tailwind CSS, html5-qrcode, ScannerService (HID listener) |
| **Backend** | Core business logic, API endpoints, schedulers, and database interactions. | Rust 2024, Axum 0.8, Tokio, SQLx |
| **API Types** (`vinyl-api-types`) | Request/response DTOs of the REST API, shared by Backend (serialization) and MCP Server (deserialization); JSON field names are pinned by contract tests. Workspace member of the backend at `backend/crates/vinyl-api-types`. | Rust, serde |
| **MCP Server** | Exposes collection, scanning, analytics and Roon actions as MCP tools/resources for AI assistants via embedded Streamable HTTP (`/api/mcp`, personal bearer tokens) and a thin stdio wrapper; calls the Backend REST API. Shared logic in `backend/crates/vinyl-mcp`. | Rust, `rmcp`, `reqwest`, `vinyl-api-types`, `vinyl-mcp` |
| **Database** | Persistent storage for users, records, and listening events. | PostgreSQL 16, `sqlx::migrate` |

### 5.2 Level 2: Backend Internals

The backend (`backend/src/`) follows a strict layered architecture (see `.agent/rules/coding_standards.md`):

- **Routes** (`routes/`): Axum routers and handlers per area – `users`, `collection`, `records`, `scan`, `analytics`, `discogs`, `label_photos`, `want_to_have`, `print`, `storage`, `roon`, `proxy`, `mcp`, `actuator` (health/info). Handlers parse requests, resolve the user via the `CurrentUser` extractor and delegate to services. Cross-cutting layers: CORS, `TraceLayer`, request timeouts (`routes/timeout.rs`) and the per-IP auth rate limit.
- **Services** (`services/`): Business logic and data access with SQLx queries (no separate repository layer) – `user_service`, `collection_query`, `collection_sync`, `record_service`, `scan_service`, `analytics_service` (recent listens, top records and top artists per period, collection value, genres), `marketplace` (condition-based pricing), `export_service` (CSV/JSON/PDF), `collection_restore` (merging JSON backup restore in one transaction), `print/` (print module: template renderers for Avery labels, scan list, QR cards and the inventory list via `printpdf`, `fast_qr`), `storage/` (shelf storage: storage types and shelves, even distribution, insertion by stored compartment boundaries and balancing of full compartments – ADR-0020), `image_proxy` (SSRF-protected), `crypto_service` (AES-256-GCM), `roon/` (WebSocket MOO/1 client, pairing, browse-and-play; host/port configured per user).
- **Clients** (`clients/discogs.rs`): `reqwest`-based Discogs API client with `governor` rate limiting and `moka` caches.
- **Models** (`models/`): Domain types (e.g. `AppUser` with `sqlx::FromRow`) and backend-internal DTOs. REST request/response DTOs shared with the MCP server live in the workspace crate `vinyl-api-types` and are re-exported here.
- **Infrastructure**: `auth/` (JWT, `CurrentUser` extractor, client IP resolution), `db/` (connection pool with startup retries, `sqlx::migrate` migrations), `config.rs` (environment configuration), `state.rs` (`AppState` shared by all handlers), `error.rs` (`AppError` → RFC 7807 `ProblemDetail`).
- **Persistence model**: Tables `app_user`, `record_cache` (+ `record_genres`, unique per record and genre since migration `16`; written only through `services/record_genres.rs`, incl. `disc_count`), `collection_item` (user ↔ record incl. media/sleeve condition and the optional custom sort string `sort_key`, migration `12`, which replaces the automatic artist sort key) and `listen_event`. Play counts and "last played" timestamps are computed from `listen_event`. Shelf storage (migration `10`): `storage_type` (grid, capacity per compartment, medium), `storage_unit` (shelf, order per medium) and `storage_boundary` (shelf sort key of the first record per compartment); the slot of every copy is computed from these boundaries, not stored. The JSON backup (`format_version: 3`, since `4` also manual records, since `5` their aliases after a takeover, since `6` the Want-to-Have list) carries types, shelves and boundaries (`storage/backup.rs`). Label inbox (migration `11`): `label_photo` holds label photos as downscaled JPEG (`BYTEA`, no EXIF) with status `pending` / `identified` / `failed` and the identified Discogs release ID (ADR-0021); the PWA view `/label-inbox` shows and deletes queued photos. Automatic identification (migration `13`, ADR-0022; provider-independent since migration `18`, ADR-0026): `ai_connection` holds per-user connections (name, preset, base URL, model, encrypted key, auth style, extra headers, exactly one default); `label_photo.identify_state` (`queued` / `running` / `done` / `error`), `suggestion` (JSONB: best match, alternatives, hint), `identify_error`, `identify_provider`, `identify_model`, `identified_at`. After an upload with a usable default connection, `LabelIdentificationService` runs a vision model through the generic OpenAI-compatible client (`clients/ai.rs`, at most two in parallel) with read-only tools (`search_discogs`, `get_record_details`, `submit_identification`); the user confirms the suggestion in the label inbox. The legacy `app_user.openrouter_api_key` / `openrouter_model` columns remain for one release and feed the compatibility alias `/api/users/me/openrouter`. User management (migration `19`, ADR-0027): `app_user.is_admin` (admin role) and `app_user.is_active` (blocked accounts) gate the admin endpoints and invalidate sessions of blocked users; `collection_item`/`listen_event` user foreign keys cascade on delete, and manual records are cleaned up transactionally when a user is deleted. Passkeys (migration `20`, ADR-0028): `app_user.webauthn_user_id` holds an immutable random WebAuthn user handle, `webauthn_credential` stores discoverable passkeys per user (`credential_id`, serialized `Passkey` JSONB incl. public key, counter and backup flags, name, timestamps, cascade on user delete); in-flight ceremony state lives only in the backend's short-lived challenge cache. MCP access (migration `21`, ADR-0029): `mcp_token` stores personal MCP bearer tokens per user (name, SHA-256 hash, display prefix, timestamps, cascade on user delete); `/api/mcp` runs the shared `vinyl-mcp` server statelessly and authenticates each request with a token, while tool handlers call the REST API via a short-lived internal JWT.
- **Want-to-Have** (migration `17`, #310): `want_to_have_item` (user ↔ `record_cache` record, unique per user and record, `created_at` in UTC) lists records the user wants to listen to without owning them; metadata comes from the shared `record_cache` (filled through `upsert_release`). `want_to_have_service` adds (409 if already owned or listed), lists (leaving out records owned meanwhile), removes and moves an entry to the collection: it claims the entry with `DELETE … RETURNING`, adds via the regular path (`add_release_and_sync`, skipped if already owned) and puts the entry back if that fails. Playing on Roon from this list does not log a listen. Online sources (#319, no schema change): `GET /api/want-to-have/{id}/sources` returns the Vinyl versions of the release's Discogs master (`/masters/{id}/versions`, at most 3 pages of 100; `master_id` comes from the cached release) with the wanted one first, plus shop search links built in `services/purchase_sources.rs`. Marketplace stats (`/marketplace/stats/{id}`) are attached to the first five versions only and without waiting: `DiscogsClient::try_get_marketplace_stats_nonblocking` uses the cache or a free `governor` slot and otherwise leaves `stats` empty, so a cold open costs at most 9 of the shared 60 requests/min; further versions are loaded on demand via `…/sources/{release_id}/stats`, which accepts only the wanted release and versions of its master. Both caches use `try_get_with`, so concurrent callers share one request. Discogs 429 maps to `AppError::TooManyRequests`, 404 to `NotFound`. The JSON backup (`format_version: 6`, #313) carries the list as `want_to_have` (metadata included, so the restore needs no Discogs call); `collection_restore` fills `record_cache` gaps and inserts entries with their original `created_at`, skipping owned or already listed records.
- **Manual records** (migration `14`, ADR-0023): records without a Discogs entry live in `record_cache` with `source = 'manual'`, a negative ID from `manual_record_seq` (used as `discogs_id` and `instance_id`), a `manual_uid` (UUID), an `owner_id` (only the owner can read, edit or log them) and their own `label`, `catno`, `country`, `barcode` and `notes`; the own value is stored in `median_price`. Covers are stored in `record_cover` (downscaled JPEG) and served publicly by UUID (`GET /api/covers/{uid}`). `manual_record_service` creates and edits them (`POST /api/records/manual`, `PUT /api/records/{id}/manual`, `PUT /api/records/{id}/cover`); the Discogs sync only deletes `instance_id > 0`, and all Discogs calls skip manual records. The scanner resolves their barcodes locally before asking Discogs. The label identification stores what it read (`label_photo.label_reading`) also without a match, which pre-fills the form; "no match" is a finished identification without suggestion. The JSON backup (`format_version: 4`) carries them with cover and is restored by `manualUid` among the user's own records (a foreign UUID becomes an own copy). Taking over to Discogs (migration `15`, #243): "Check on Discogs" (`GET /api/records/{id}/discogs-candidates`) searches by barcode, catalog number + label and artist + title; after confirmation `POST /api/records/{id}/takeover` (`manual_takeover_service`) adds the release to the Discogs collection (or merges into an owned copy) and moves listens, label photos, the copy and shelf boundaries to the Discogs record in one transaction, then deletes the manual record. If that fails after adding, the new Discogs copy is removed again. `manual_record_alias` (user, old negative ID → instance) keeps printed QR labels resolving and is part of the backup (`format_version: 5`).

## 6. Runtime View

### 6.1 Scenario: Scanning a Record
1.  **User** opens the scanner on the Frontend.
2.  **Frontend** accesses the camera and decodes a barcode.
3.  **Frontend** sends the barcode to `POST /api/scan`.
4.  **Backend** checks if the user has a linked Discogs account.
5.  **Backend** decrypts the user's Discogs token.
6.  **Backend** calls the **Discogs API** with the barcode.
7.  **Discogs API** returns release data.
8.  **Backend** returns the metadata to the Frontend.
9.  **User** confirms adding the record.
10. **Backend** saves the `Record` to the Database.

### 6.2 Scenario: Listening to a Record
1.  **User** selects a record from their collection.
2.  **User** clicks "Play".
3.  **Backend** receives `POST /api/records/{id}/listen`.
4.  **Backend** inserts a new row into `listen_event` with the current UTC timestamp.
5.  Play count and last-played time are derived from `listen_event` on the next read; no counters are stored on the record.

### 6.3 Scenario: Printing Labels and Lists
1.  **User** clicks "Drucken" in Settings (whole collection) or in the Collection toolbar (selection or current filters).
2.  **Frontend** opens the print dialog: template (Avery labels 70×37, scan list, QR cards, inventory list), scope and, for labels, the first free label on the sheet. The filter scope includes the location filter (`storage_unit`, `compartment`).
3.  **Frontend** posts `{ template, scope, options }` to `POST /api/print`.
4.  **Backend** `print` module validates the request and loads the records of the scope from the user's collection (one entry per copy, sorted by artist unless the filter sorts otherwise).
5.  **Backend** renders the PDF with the template's renderer (QR payload `discogs-id:<id>`). The inventory list groups the copies by their computed location (`StorageService::positions`): compartments in shelf order, copies without a place last.
6.  **Frontend** downloads `vinyl_<template>.pdf`.

### 6.4 Scenario: Resetting All Listening Events
1.  **User** opens the Settings page.
2.  **User** clicks "Reset All Listens" in the Data Management section.
3.  **Frontend** presents a confirmation dialog because the action is destructive and irreversible.
4.  **Frontend** sends `DELETE /api/scan/all` for the authenticated user after confirmation.
5.  **Backend** resolves the authenticated user via the `CurrentUser` extractor.
6.  **`scan_service`** deletes all `listen_event` rows belonging to that user in a single SQL statement.
7.  **Backend** returns a typed JSON response (`ResetResultDto`) containing success state, message, and deleted event count.
8.  **Frontend** displays the result as a success or failure toast message.

### 6.5 Scenario: Hardware Barcode Scanning (Eyoyo EY-009P / HID)
1.  **User** pairs the Eyoyo EY-009P via Bluetooth or 2.4 GHz USB receiver and selects *Hardware Scanner* mode in Settings.
2.  **User** aims the scanner at a vinyl sleeve or QR code and pulls the trigger (no input field focus required).
3.  **Frontend** `ScannerService` listens globally on `window` for rapid keystrokes (< 50ms) terminating with `Enter`.
4.  **ScannerService** filters out normal typing, plays an optional audio beep, and identifies the payload (1D Barcode vs 2D QR Code).
5.  **Frontend** automatically routes the decoded barcode to `POST /api/scan` and logs the listening session or opens the Discogs match preview.

### 6.6 Scenario: Batch Printing Selected Records
1.  **User** navigates to the Collection table view.
2.  **User** checks the selection checkboxes in column 1 for specific albums to print.
3.  **Frontend** updates the selection count and displays the "Drucken (N)" and "Auswahl aufheben" buttons in the toolbar.
4.  **User** clicks "Drucken (N)" and confirms the print dialog with scope "Auswahl".
5.  **Frontend** posts the selected Discogs IDs to `POST /api/print` (`scope.type = "ids"`).
6.  **Backend** prints only those records of the user's collection; foreign IDs are ignored.
7.  **Frontend** prompts a file download.

### 6.7 Scenario: Editing Media & Sleeve Condition with Discogs Sync
1.  **User** opens the record detail modal for an album in their collection.
2.  **User** selects a Goldmine grading (e.g. *Mint (M)*, *Near Mint (NM or M-)*, *Very Good Plus (VG+)*) from the Media Condition or Sleeve Condition dropdown.
3.  **Frontend** sends `PATCH /api/records/{id}/condition` with the selected values.
4.  **Backend** `record_service` persists the updated condition in the `collection_item` table.
5.  If Media Condition changed, **`record_service`** recalculates the estimated market price from Discogs price suggestions and updates `record_cache.median_price`.
6.  **Backend** `DiscogsClient` (`clients/discogs.rs`) synchronizes the custom fields to the user's Discogs collection instance (`POST /users/{username}/collection/folders/0/releases/{release_id}/instances/{instance_id}/fields/{field_id}`).
7.  **Backend** returns the updated `RecordDetailDto`.
8.  **Frontend** updates the modal, live condition badges, estimated value, and collection view reactively.

### 6.8 Scenario: Adding a Record to the Shelves
1.  **User** adds a record via scan or search (`POST /api/collection/releases/{id}`).
2.  **Backend** `collection_sync` adds it to Discogs and the local collection, then calls `StorageService::place_new_copy`.
3.  **`storage`** loads the copies of the record's medium and the stored compartment boundaries, computes the layout without and with the new copy (assignment by boundaries, then balancing of overflowing compartments towards the nearest compartment with space) and stores the new boundaries.
4.  **Backend** returns the placement hint in the `SyncResult`: shelf, compartment (row/column), neighbors and the copies that move to another compartment.
5.  **Frontend** shows the hint below the success message. Discogs syncs and backup restores sort in new copies the same way (`StorageService::commit_all`).

### 6.9 Scenario: Sorting the Collection on a Phone
1.  **User** taps "Sammlung sortieren" on the home page (phones only, shown once shelves exist) and opens the full-screen route `/sort` (no navigation).
2.  **User** picks a shelf and the start compartment as row:column; the medium follows from the shelf.
3.  **Frontend** loads the whole order of the medium once via `GET /api/storage/sequence?media=` (`StorageService::sequence`: copies in shelf order with slot and cover, copies without place last) and requests a Screen Wake Lock.
4.  **Frontend** pages through the snapshot locally: cover, title, artist, compartment and "x / n" within the compartment, highlighted when the compartment changes; "Next", "Back", "Quit". After the last copy a summary appears and the wake lock is released.

### 6.10 Scenario: Identifying a Record without Barcode from a Label Photo
1.  **User** taps *Take label photo* on the scan page; the **Frontend** downscales the photo to 1568 px and re-encodes it as JPEG (canvas).
2.  **Frontend** sends it to `POST /api/label-photos`; the **Backend** normalizes it again (orientation, size, no EXIF) and stores it as `pending`.
3.  Later, the **User** runs the prompt `process_label_inbox` in Claude Desktop/Code; **Claude** calls `get_label_inbox`, the **MCP Server** fetches the photos from the Backend (`GET /api/label-photos/{id}/image?max_edge=1024`, downscaled, aspect ratio kept, never upscaled; without `max_edge` the stored original is returned) and returns them as image content.
4.  **Claude** reads the labels and calls `search_discogs` (`catno` + `label`) and `get_record_details` (identifiers such as matrix/runout) to determine the pressing.
5.  After the **User** confirmed the matches, **Claude** calls `add_to_collection` and `resolve_label_photo` (`identified` + Discogs release ID).

## 7. Deployment View

The system is deployed as a multi-container Docker application orchestrated by Docker Compose.

- **Host**: Any machine running Docker (Linux Server, Raspberry Pi, macOS).
- **Network**: Private Docker network `default`.
- **Volumes**: `postgres_data` for database persistence.
- **Configuration**: Environment variables via `.env` file.

**Docker Compose Structure**:
- `postgres`: Database service containing the `vinyl_tracker` data. Includes a robust `pg_isready` healthcheck.
- `backend`: Rust/Axum binary (minimal Debian image), depends on `postgres` being `service_healthy`; runs migrations on startup and shuts down gracefully on `SIGTERM`. Port 8080 (production compose: bound to `127.0.0.1` only).
- `frontend`: Nginx (Production, port 80, proxies `/api` to the backend) or Angular dev-server (Development, port 5173). Serves the built Angular PWA: hashed bundles are cached as `immutable`, everything else (`index.html`, `ngsw.json`, `ngsw-worker.js`, icons) with `no-cache`. The frontend checks for a new service-worker version whenever the app returns to the foreground and offers a reload (`AppUpdateService`).

## 8. Cross-cutting Concepts

### 8.1 Security
- **Authentication**: JWT-based authentication. Backend issues and verifies an HttpOnly auth cookie for normal request flows; frontend additionally supports `Authorization: Bearer` fallback when cookie propagation is not available.
- **Rate Limiting & Brute-Force Protection**: Public authentication endpoints (`/api/users/login`, `/api/users/register`, `/api/users/reset-password`) are protected by a keyed `governor` rate limiter (`auth_rate_limit_middleware`). Limits are enforced per client IP (configurable via `AUTH_RATE_LIMIT_FOR_PERIOD`, default 10 requests/minute). The client IP is the TCP peer; `X-Forwarded-For` / `X-Real-IP` are only honoured from `TRUSTED_PROXIES` ([ADR-0016](adr/0016-vertrauenswuerdige-proxies-fuer-client-ip-ermittlung.md)). Requests exceeding the limit receive HTTP 429 as RFC-7807 `ProblemDetail`.
- **Data Protection**:
    - User passwords are hashed with **BCrypt** (`bcrypt` crate; the salt is embedded in the hash, the former `salt` column was dropped in migration `5`).
    - Discogs tokens are encrypted with **AES-256-GCM** (key derived via PBKDF2-HMAC-SHA256 from `VINYL_ENCRYPTION_PASSWORD`/`VINYL_ENCRYPTION_SALT`); values without the `v2:` prefix (AES-CBC from the Java era) are no longer decrypted since v1.0.0 ([ADR-0004](adr/0004-aead-aes-256-gcm-kryptografie-fuer-tokens.md)).
- **Network Exposure**: In the production compose files backend (8080) and PostgreSQL (5432) are only bound to `127.0.0.1`; external access goes through nginx.
- **Supply Chain**: GitHub Actions are pinned to commit SHAs and updated by Dependabot; fork PR workflows require maintainer approval.

### 8.2 Validation
- Request bodies are deserialized into typed DTOs (Serde); malformed JSON is rejected by Axum before reaching a handler. Business validation happens explicitly in the services and returns `AppError::BadRequest` (HTTP 400).
- **Password Policy**: User passwords must be at least 8 characters long, enforced in `user_service` (register, reset) and in the frontend forms.
- Destructive user actions in the UI require an explicit confirmation step before the backend request is issued.

### 8.3 Error Handling
- All handlers return `Result<_, AppError>`. `AppError` (`backend/src/error.rs`) maps to RFC-7807 `ProblemDetail` JSON (`type`, `title`, `status`, `detail`, optional `instance`):
    - `BadRequest` → 400, `Unauthorized` → 401, `Forbidden` → 403, `NotFound` → 404, `Conflict` → 409, `TooManyRequests` → 429
    - `Timeout` → 503 (request exceeded `REQUEST_TIMEOUT_SECS` / `LONG_REQUEST_TIMEOUT_SECS`)
    - `Database`, `Migration`, `Config`, `Internal` → 500 (details are logged; database errors are not exposed to the client)
- Failures of external integrations (Discogs, Roon) are currently reported as `Internal` (HTTP 500) with a descriptive message.
- Unknown routes return a 404 `ProblemDetail` via the router fallback.
- Lightweight success responses (e.g. scan, reset) are typed DTOs instead of ad-hoc maps.

### 8.4 Observability & Logging
- **Backend Logging**: Structured text logs via `tracing` (filter `RUST_LOG`); `tower_http::TraceLayer` logs every HTTP request with status and latency, `AppError` logs server-side failures (`error`) and client errors (`debug`, 403 `warn`); auth failures (login, password reset, rate limit, invalid JWT) are logged at `warn` with username and client IP, never with passwords or tokens; the AI client logs model, provider, duration and token usage at `debug`, never the key.
- **Frontend Logging**: 
    - **Browser Environment**: An Angular `HttpInterceptorFn` (`authInterceptor`) logs request latencies and response statuses transparently into the browser console.
    - **Container Proxy**: The frontend Docker container (Nginx in production, Angular dev-server in development) intercepts proxy API traffic and logs metrics matching the backend console format for centralized Docker monitoring.

### 8.5 API Documentation
- The REST API has no OpenAPI/Swagger endpoint. The contract is defined by the Rust DTOs in `backend/crates/vinyl-api-types` (pinned by JSON contract tests) and the backend-internal models; the MCP server uses the same crate.

### 8.6 Delivery Workflow
- **Branch Strategy**: The project uses a simplified flow with two main branches: `develop` (for new features) and `main` (for stable releases). Development happens in temporary feature branches that are merged into `develop`.
- **Versioning**: Before merging into `main`, version bumps across the frontend, backend, and documentation are automated via the `./scripts/release.sh` script on the `develop` branch.
- **Continuous Deployment (CD)**: Merging `develop` into `main` triggers the CI pipeline on `main`, which (after all tests) builds multi-arch frontend and backend Docker images, tags them `latest` and `v<version>` (from `frontend/package.json`) and pushes them to GHCR. In parallel, `release.yml` creates the GitHub Release `v<version>` with generated notes and attaches native MCP server binaries (Linux, macOS).

### 8.5 In-App Help & Tooltips
- **Help page** (`/help`): content is maintained as Markdown in `docs/Help.md` (de) and `docs/Help.en.md` (en), one section per `## Title {#anchor}`. `scripts/sync-help.js` converts both into `frontend/public/assets/help.<lang>.json` (escaped, rendered HTML plus plain text for the search) and fails if the anchors of the two languages differ. The Claude hook regenerates the files after every edit.
- **Context help**: `HelpLinkComponent` (`<app-help-link anchor="…">`) links pages to `/help#anchor`; a spec checks that every context anchor exists in both languages.
- **Tooltips**: `TooltipDirective` (`[appTooltip]`) shows a consistent tooltip on hover, keyboard focus and long press, links it via `aria-describedby` and names icon-only elements via `aria-label`. Native `title` remains only for truncated text.

## 9. Architecture Decisions

Architectural decisions in Vinyl Tracker are maintained as formal **Architecture Decision Records (ADRs)** located in [`docs/adr/`](adr/README.md).

| ADR | Date | Title | Status |
| :--- | :--- | :--- | :--- |
| [ADR-0001](adr/0001-backend-migration-spring-boot-zu-rust-axum.md) | 2026-10-05 | Migration of backend from Spring Boot (Java) to Rust (Axum, SQLx, Tokio) | `Accepted` |
| [ADR-0002](adr/0002-frontend-upgrade-auf-angular-22-und-signals.md) | 2026-10-18 | Frontend upgrade to Angular 22, Signals, and Vite-based Application Builder | `Accepted` |
| [ADR-0003](adr/0003-nativer-rust-mcp-server-mit-rmcp.md) | 2026-10-17 | Native Rust Model Context Protocol (MCP) server with `rmcp` SDK | `Accepted` |
| [ADR-0004](adr/0004-aead-aes-256-gcm-kryptografie-fuer-tokens.md) | 2026-10-17 | Cryptographic modernization to authenticated AES-256-GCM (AEAD) for Discogs tokens | `Accepted` |
| [ADR-0005](adr/0005-direkte-roon-core-integration-via-websocket-moo.md) | 2026-10-17 | Direct Roon Core integration via WebSockets and binary MOO/1 protocol | `Accepted` |
| [ADR-0006](adr/0006-rust-test-coverage-enforcement-mit-cargo-llvm-cov.md) | 2026-10-18 | Automated Rust test coverage enforcement in CI pipeline via `cargo-llvm-cov` (>= 80%) | `Accepted` |
| [ADR-0007](adr/0007-hardware-scanner-integration-ueber-keyboard-wedge.md) | 2026-10-12 | Eyoyo EY-009P & hardware scanner integration via global HID keyboard wedge listener | `Accepted` |
| [ADR-0008](adr/0008-zustandsbasierte-marktwert-ermittlung-nach-goldmine-standard.md) | 2026-10-14 | Condition-based market valuation and caching following Goldmine standard | `Accepted` |
| [ADR-0009](adr/0009-natuerliche-kuenstlersortierung-mit-kallax-collation.md) | 2026-10-18 | Natural artist sorting with article normalization and Kallax shelving collation | `Accepted` |
| [ADR-0010](adr/0010-serverseitige-vektor-pdf-generierung-via-printpdf.md) | 2026-10-15 | Server-side vector PDF generation via `printpdf` and `fast_qr` instead of headless browser | `Accepted` |
| [ADR-0011](adr/0011-dreiteilige-sammlungs-export-und-backup-strategie.md) | 2026-10-18 | Three-tier collection export and backup strategy (CSV, JSON, PDF) | `Accepted` |
| [ADR-0012](adr/0012-ssrf-geschuetzter-image-proxy-fuer-album-cover.md) | 2026-10-15 | Image proxy with Server-Side Request Forgery (SSRF) protection for album covers | `Accepted` |
| [ADR-0013](adr/0013-multi-architektur-container-builds-via-cargo-chef-und-buildplatform.md) | 2026-10-15 | Multi-architecture container builds via native compilation (`$BUILDPLATFORM`) and `cargo-chef` | `Accepted` |
| [ADR-0014](adr/0014-spec-driven-development-mit-openspec.md) | 2026-10-19 | Spec-Driven Development (SDD) with OpenSpec and native Antigravity integration | `Accepted` |
| [ADR-0015](adr/0015-automatisierte-ci-pipeline-ueberwachung-und-self-healing-agent.md) | 2026-10-19 | Automated CI pipeline monitoring and self-healing agent with GitHub CLI | `Accepted` |
| [ADR-0016](adr/0016-vertrauenswuerdige-proxies-fuer-client-ip-ermittlung.md) | 2026-10-19 | Trusted proxies for client IP resolution (auth rate limiting) | `Accepted` |
| [ADR-0017](adr/0017-datenbank-migrationen-mit-sqlx-migrate.md) | 2026-10-19 | Database migrations with `sqlx::migrate` instead of `refinery` | `Accepted` |
| [ADR-0018](adr/0018-frontend-unit-tests-mit-vitest.md) | 2026-10-19 | Frontend unit tests with Vitest instead of Karma/Jasmine | `Accepted` |
| [ADR-0019](adr/0019-druck-modul-mit-vorlagen-renderern.md) | 2026-10-20 | Print module with template renderers (`POST /api/print`) | `Accepted` |
| [ADR-0020](adr/0020-lagerposition-aus-gespeicherten-fachgrenzen.md) | 2026-10-20 | Shelf position computed from stored compartment boundaries | `Accepted` |
| [ADR-0021](adr/0021-label-erkennung-ueber-mcp-und-label-inbox.md) | 2026-10-22 | Label photo identification via MCP and a label inbox instead of calling the Claude API from the backend | `Accepted` |
| [ADR-0022](adr/0022-label-erkennung-in-der-app-ueber-openrouter.md) | 2026-10-23 | In-app label photo identification via OpenRouter (vision model with read-only Discogs tools) | `Accepted` |
| [ADR-0023](adr/0023-manuelle-platten-mit-negativen-lokalen-ids.md) | 2026-10-24 | Manual records without a Discogs entry with negative local IDs | `Accepted` |
| [ADR-0024](adr/0024-tls-provider-ring-fuer-reqwest.md) | 2026-11-05 | `ring` as the TLS provider for `reqwest` 0.13 (system trust store, `ca-certificates` required at runtime) | `Accepted` |
| [ADR-0025](adr/0025-einheitliche-navigations-konfiguration.md) | 2026-11-11 | One navigation configuration for rail, bottom nav and command palette | `Accepted` |
| [ADR-0026](adr/0026-anbieterunabhaengige-ki-verbindungen.md) | 2026-11-13 | Provider-independent AI connections (OpenAI-compatible client with presets, one default connection) | `Accepted` |
| [ADR-0027](adr/0027-benutzerverwaltung-mit-admin-rolle.md) | 2026-12-08 | User management with admin role, blocked status and first-run setup | `Accepted` |
| [ADR-0028](adr/0028-passkeys-webauthn-fuer-passwortlosen-login.md) | 2026-12-19 | Passkeys (WebAuthn) for passwordless login (discoverable credentials, password fallback) | `Accepted` |
| [ADR-0029](adr/0029-eingebetteter-mcp-server-streamable-http.md) | 2026-12-25 | Embedded MCP server with Streamable HTTP and personal tokens (shared crate + stdio wrapper) | `Accepted` |

## 10. Quality Requirements

- **Test Coverage**: Strict requirement of >=80% line coverage for both Backend (`cargo llvm-cov --fail-under-lines 80`) and Frontend (Vitest via `@angular/build:unit-test`, thresholds for statements/branches/functions/lines in `angular.json`). Both are enforced in the CI pipeline.
- **End-to-End Testing**: Automated Playwright E2E test suite covering authentication, navigation, dashboard scanner access, and Discogs sync flows, executed on every PR/push in the CI pipeline.
- **Dependency Hygiene**: Dependabot proposes weekly updates for GitHub Actions; npm installs run without `--legacy-peer-deps` so peer conflicts surface. (No automated vulnerability audit for Rust crates yet.)
- **Static Checks**: `cargo fmt --all -- --check` and `cargo clippy --all-targets -- -D warnings` for backend and MCP server; TypeScript strict build for the frontend.
- **Responsiveness**: The UI must adapt to mobile screens (< 768px) for usable barcode scanning on phones.
- **Performance**: API responses should be < 200ms (excluding external Discogs calls). Heavily accessed relationships (e.g. `user_id` on collections and listen events, `discogs_id` on records) are backed by explicit B-tree indexes (migration `2`). Collection listing, filtering and sorting run as SQL queries in `collection_query` instead of per-row lookups. Release pricing (`lowest_price`, `median_price`) and media format (`format`) are persisted in `record_cache` (migrations `3`, `4`, `9`) to avoid repeated remote marketplace lookups.

## 11. Risks and Technical Debt

- **Discogs Dependency**: The core scanning feature relies heavily on the Discogs API availability and rate limits.
    - *Mitigation*: Rate limiting and `moka` caches reduce API calls; a manual entry fallback is a possible future feature.
- **HTTPS Requirement**: Barcode scanning requires a secure context (HTTPS/localhost).
    - *Mitigation*: `mkcert` workflow documented for local development. Production setup requires a reverse proxy with SSL (e.g., Traefik/Nginx).

## 12. Glossary

- **PWA**: Progressive Web App (web apps that behave like native apps).
- **SPA**: Single Page Application (Frontend architecture).
- **Discogs**: Third-party database for music releases.
- **Barcode**: UPC/EAN code on the back of vinyl records.
