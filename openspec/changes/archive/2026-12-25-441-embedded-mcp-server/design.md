# Design: MCP-Server direkt im Backend bereitstellen (#441)

## Context

Siehe `proposal.md` – Why. Ausgangslage:

- Der MCP-Server liegt in `mcp/` als eigenständiges Binary (`rmcp` 3.5, `transport-io`). Er spricht über `VinylApiClient` (reqwest) mit der REST-API des Backends und authentifiziert sich per `VINYL_AUTH_TOKEN` oder Username/Passwort.
- Das Backend (`backend/`, Axum 0.8) hat bereits eine JWT-basierte Authentifizierung (`CurrentUser`/`AdminUser`), Benutzerstatus (blockiert/aktiv), Rate-Limiting (`governor`) und gemeinsame API-Typen in `backend/crates/vinyl-api-types`.
- Das Frontend-Nginx proxyt ausschließlich `/api` zum Backend. `/api/mcp` ist damit automatisch über TLS und die bestehende Domain erreichbar.
- `docs/adr/0003-nativer-rust-mcp-server-mit-rmcp.md` legt den stdio-REST-Client als Ausgangsarchitektur fest; die Entscheidung wird durch diesen Umbau erweitert (Hybrid).

## Goals / Non-Goals

**Goals:**

- Ein einziger Ort für die MCP-Tool-/Resource-/Prompt-Implementierung, genutzt von HTTP und stdio.
- MCP über `/api/mcp` (Streamable HTTP) mit persönlichen Bearer-Tokens, die pro Benutzer gescopet und sofort widerrufbar sind.
- Keine Breaking Changes für bestehende stdio-Nutzer, REST-Endpunkte, das Backup-Format oder Tool-Signaturen.
- Sichere Defaults für einen öffentlich erreichbaren Endpunkt (Host-Prüfung, Rate-Limit, keine Token-Leaks, Blockierungsprüfung).

**Non-Goals:**

- OAuth 2.1 / Dynamic Client Registration (kommt ggf. später; statische Tokens sind der erste Schritt).
- Entfernen des stdio-Binaries oder der Release-Assets.
- Umbau der Tool-Implementierungen auf direkte Backend-Service-Aufrufe (bleibt REST-Client).
- Browser-Nutzung des MCP-Endpunkts oder CORS-Öffnung für beliebige Origins.

## Decisions

### 1. Gemeinsames Crate im Backend-Workspace

Die transportunabhängige Logik (Server, Tools, Resources, Prompts, Client, Models) zieht in ein neues Crate **`backend/crates/vinyl-mcp`** (Library). Das Backend hängt davon ab; `mcp/` wird zum dünnen Binary-Wrapper, der `vinyl-mcp` und `rmcp/transport-io` nutzt.

- **Warum:** `backend/crates/` ist bereits der Ort für geteilte Crates; das Backend-Dockerfile braucht keinen zusätzlichen Build-Kontext, die bestehende Backend-Workspace-/Coverage-Konfiguration erfasst das Crate automatisch. `mcp/` hängt schon heute per Pfad von `backend/crates/vinyl-api-types` ab.
- **Alternative:** Root-Cargo-Workspace für alle Crates – größerer Umbau von Locks, Dockerfiles und CI, ohne Mehrwert für dieses Ziel.
- **Version:** `vinyl-mcp` exportiert `SERVER_NAME`/`SERVER_VERSION` aus seiner `Cargo.toml`; der Release-Prozess bump't Backend- und MCP-Version weiterhin synchron, sodass beide Transporte dieselbe Version melden.
- **Abhängigkeiten & TLS:** `vinyl-mcp` übernimmt die `reqwest`-Abhängigkeit des MCP-Servers mit `default-features = false` und nur `json`/`query` (das bisherige `cookies`-Feature wird nicht genutzt) sowie `rustls-no-provider`; das Backend nutzt bereits dasselbe Feature-Set. Der `ring`-Provider-Helfer aus `backend/src/tls.rs` (ADR-0024) wandert in das Shared Crate bzw. wird darüber geteilt und vor jedem `reqwest::Client`-Aufbau idempotent installiert. Damit aktiviert die Cargo-Feature-Unifikation im Backend-Workspace weder `aws-lc-rs` noch `rustls-platform-verifier` und die Multi-Arch-Docker-Builds bleiben C-toolchain-frei. Ein CI-/Docker-Build-Check stellt sicher, dass `aws-lc-rs` nicht im Backend-Lockfile/Build landet.

### 2. Transport: Streamable HTTP im Backend, stdio bleibt

Das Backend mountet unter `/api/mcp` einen `StreamableHttpService` aus `rmcp` (Feature `transport-streamable-http-server`). Der Dienst arbeitet **stateless** (`legacy_session_mode: false`, `NeverSessionManager`, JSON-Antworten bevorzugt, SSE-Fallback bei Notifications/Streams): Jede Anfrage trägt das Bearer-Token, wird einzeln authentifiziert und erzeugt keine serverseitige Session, die Benutzer oder Neustarts binden müsste.

- **Warum:** Kein Session-Store, keine Cross-User-Session-Risiken, übersteht Backend-Neustarts; MCP-Clients mit modernem Protokoll reichen das Token pro Anfrage mit. Streamable HTTP erlaubt SSE-Antworten für lange Ergebnisse.
- **Alternative:** `LocalSessionManager` – Sessions müssten an Token/Benutzer gebunden und bei Widerruf invalidiert werden; mehr Zustand ohne Nutzen für die vorhandenen Request/Response-Tools.
- **Host-Prüfung:** `StreamableHttpServerConfig.allowed_hosts` ist standardmäßig loopback-only. Default sind `localhost`, `127.0.0.1`, `::1`, `backend` (Vite-Dev-Proxy) sowie die Hosts aus `WEBAUTHN_RP_ID` und `CORS_ALLOWED_ORIGINS` (jeweils ohne Schema/Port, soweit gesetzt), damit gängige Produktions-Deployments ohne zusätzliche Variable funktionieren. `MCP_ALLOWED_HOSTS` (kommagetrennt) überschreibt die Liste vollständig. Die Variablen werden in allen Compose-Dateien (`docker-compose.yml`, `docker/docker-compose.registry.yml`, `docker/docker-compose.prod.yml`) durchgereicht und in `.env.example` dokumentiert.
- **stdio:** `VinylMcpServer` bleibt in `vinyl-mcp` unverändert nutzbar; `mcp/src/main.rs` startet es weiterhin mit `rmcp::transport::stdio()` und den bisherigen Env-Variablen.

### 3. Authentifizierung: persönliche MCP-Tokens, intern JWT

Neue Tabelle `mcp_token` (Migration 21):

- `id UUID PK`, `user_id UUID NOT NULL REFERENCES app_user(id) ON DELETE CASCADE`, `name VARCHAR(100) NOT NULL`, `token_hash CHAR(64) NOT NULL UNIQUE` (SHA-256 hex), `token_prefix VARCHAR(16) NOT NULL`, `created_at TIMESTAMPTZ NOT NULL DEFAULT now()`, `last_used_at TIMESTAMPTZ NULL`.
- Index auf `user_id`.
- Tokenformat: `vtm_` + 32 Zufallsbytes (base64url, 43 Zeichen). Klartext wird nur in der `POST`-Antwort einmal ausgegeben; geloggt wird nur `prefix`.
- Lebenszyklus: Tokens laufen nicht ab (bewusster Trade-off für MCP-Clients), werden aber bei Widerruf, Blockierung, Kontolöschung und **jedem Passwort-Reset** sofort ungültig. `UserService::reset_password` und `admin_reset_password` löschen die Tokens des Benutzers innerhalb derselben Transaktion wie den Passwort-Update; ein Logout widerruft Tokens nicht. `POST /api/users/me/mcp-tokens` prüft das 10er-Limit atomar (Transaktion mit Advisory-Lock pro Benutzer oder bedingtes `INSERT`), damit parallele Anfragen es nicht überschreiten können.

Middleware `McpTokenAuth` (nur für `/api/mcp`):

0. Pre-Auth-Rate-Limit pro Client-IP (`governor`, `MCP_AUTH_RATE_LIMIT_PER_MINUTE`, Default 120) vor jedem Token-Lookup → `429` bei Überschreitung.
1. `Authorization: Bearer <token>` lesen, Token hashen, `mcp_token` + `app_user` laden (`is_active` prüfen, 401 bei unbekannt/widerrufen/blockiert).
2. Rate-Limit pro Benutzer/Token (`governor`, `MCP_RATE_LIMIT_PER_MINUTE`, Default 60) → `429`.
3. Kurzlebiges internes JWT für den Benutzer erzeugen (bestehender `jwt::generate_token`, TTL `max(300 s, long_request_timeout_secs + 60 s)`) und einen Request-Kontext `McpRequestContext { user_id, username, api_client }` in die Request-Extensions legen. `VinylApiClient` zeigt auf die lokale Backend-Basis-URL aus der Konfiguration (neues optionales `INTERNAL_API_BASE_URL`, Default `http://127.0.0.1:<PORT>`).
4. `last_used_at` nur gedrosselt aktualisieren (z. B. max. einmal pro 5 Minuten pro Token), um keine Schreiblast pro Request zu erzeugen.
5. `Authorization`-Header in Logs nicht ausgeben (Trace-Layer loggt keine Header; zusätzlich keine Token-Werte in Fehlermeldungen).

- **Warum internes JWT statt MCP-Token an der REST-API:** Das persönliche Token bleibt auf `/api/mcp` beschränkt; die bestehende `CurrentUser`-Middleware und alle Endpunkt-Berechtigungen bleiben unverändert. Blockierte Konten und gelöschte Benutzer werden beim nächsten MCP-Request abgewiesen.
- **Alternative:** MCP-Tokens auch als Bearer für `/api/*` akzeptieren – vergrößert die Angriffsfläche und vermischt Token-Arten.
- **Alternative:** Tools rufen Services direkt auf – schneller, aber großer Refactor aller Tools; bleibt als späteres Optimierungsthema.
- **rmcp-Kontext:** `StreamableHttpService` kopiert `http::request::Parts` in `RequestContext.extensions`; die Tool-Handler beziehen ihren `VinylApiClient` aus diesem Kontext (Fallback auf den statisch konfigurierten Client für stdio). Dadurch bleibt eine Server-Instanz transportunabhängig.

### 4. Token-Verwaltungs-API und Oberfläche

Endpunkte (alle `CurrentUser`, nur eigene Tokens):

- `GET /api/users/me/mcp-tokens` → Liste `{ id, name, prefix, createdAt, lastUsedAt }`.
- `POST /api/users/me/mcp-tokens` `{ name }` → `201` `{ id, name, prefix, token, createdAt }`; Validierung 1–100 Zeichen; max. 10 Tokens (`409`).
- `DELETE /api/users/me/mcp-tokens/{id}` → `204`; fremde/unbekannte ID `404`.

Frontend: neue Komponente `McpSettingsComponent` in den Einstellungen (analog `PasskeySettingsComponent`): Liste, Anlegen-Formular, Einmal-Anzeige mit Kopierbutton (verschwindet beim Schließen/Neuladen), Widerruf mit Bestätigung, Endpunkt-URL `${location.origin}/api/mcp` und Konfigurationsbeispiel (Header `Authorization: Bearer <token>`). i18n de/en.

### 5. Nginx, Timeouts und Rate-Limit

- `frontend/nginx.conf`: `/api` proxyt bereits zu `backend:8080`; für Streaming werden `proxy_buffering off; proxy_cache off; proxy_http_version 1.1;` ergänzt. `proxy_read_timeout` bleibt großzügig (300 s).
- `backend/src/routes/timeout.rs`: `/api/mcp` wird vom Standard-Request-Timeout ausgenommen, da MCP-Streams und lange Tool-Aufrufe (z. B. `sync_collection`) sonst abgebrochen würden; Tool-eigene HTTP-Timeouts (reqwest) begrenzen einzelne Aufrufe.
- Rate-Limiter ist ein eigener `governor` im `AppState` (keyed nach `user_id`), damit `/api/mcp`-Aufrufe nicht das Auth-Login-Limit verbrauchen.
- `allowed_origins` bleibt leer (keine Browser-Origins nötig); CORS wird nicht für `/api/mcp` geöffnet.
- Neue Konfiguration (`MCP_ALLOWED_HOSTS`, `MCP_RATE_LIMIT_PER_MINUTE`, `MCP_AUTH_RATE_LIMIT_PER_MINUTE`, `INTERNAL_API_BASE_URL`) wird in `Config` validiert/geparst, in den Compose-Dateien (`docker-compose.yml`, `docker/docker-compose.registry.yml`, `docker/docker-compose.prod.yml`) aus `.env` durchgereicht und in `.env.example` sowie `docs/DEPLOYMENT.md` beschrieben; fehlende Werte fallen auf die oben genannten Defaults zurück.

### 6. Tests

- **Backend-Unit/Integration:** Token-Hashing/Format, Migrationstest (`mcp_token`, Cascade), Endpunkte anlegen/auflisten/widerrufen/Limit/fremde ID, Middleware `401/429`, blockierter Benutzer, `POST /api/mcp` `initialize` + Tool-Aufruf über echten lokalen Axum-Listener (Tool ruft Backend per Loopback-REST auf) inkl. SSE/JSON-Antwort und Ownership-Trennung zweier Benutzer.
- **Shared Crate:** bestehende `mcp`-Contract-Tests wandern mit nach `backend/crates/vinyl-mcp`; Paritätstest, dass dieselben Tools via stdio (In-Memory-Transport oder Service) und HTTP registriert sind.
- **MCP-Binary:** CLI-Tests (`--version`, `--help`) und Build-Check bleiben in `mcp/`.
- **Frontend:** Komponententests für Anlegen/Einmal-Anzeige/Widerruf/Fehlerfälle.

## Risks / Trade-offs

- **Loopback-Hop pro Tool-Aufruf** → lokale Verbindung mit wiederverwendetem `reqwest::Client`; messbar gering, später durch direkte Service-Aufrufe ablösbar.
- **Streaming/SSE wird durch vorgelagerten Proxy (NPM) gepuffert oder abgeschnitten** → `proxy_buffering off` im Frontend-Nginx, Hinweis in `docs/DEPLOYMENT.md`; Clients können auch reine JSON-Antworten nutzen (`json_response` bevorzugt).
- **`allowed_hosts` blockiert Prod-Domain** (rmcp-Default loopback) → Default aus `WEBAUTHN_RP_ID` ableiten und per `MCP_ALLOWED_HOSTS` überschreibbar; Test mit gesetztem Host-Header.
- **Token-Diebstahl aus Client-Konfiguration** → Tokens nur gehasht gespeichert, einmalig angezeigt, einzeln widerrufbar, Rate-Limit; Widerruf wirkt sofort. Tokens laufen bewusst nicht ab; als Kompensation werden sie bei Passwort-Reset (Selbstbedienung und Admin) sowie bei Blockierung/Löschung sofort ungültig.
- **Token in Logs** → keine Header-/Body-Logs mit Authorization, Tests prüfen, dass Fehlermeldungen das Token nicht enthalten.
- **Interne JWT-Erzeugung bei Nutzernamen-Änderung** → Claim wird pro Request frisch aus dem geladenen Benutzer gebildet; kein Cache.
- **Doppelte Versionen/Pflege in zwei Crates** → Release-Skript bump't `backend`, `backend/crates/vinyl-mcp` und `mcp` gemeinsam; CI prüft gleiche Version (analog bestehender Toolchain-Checks).

## Migration Plan

1. Migration `21_add_mcp_tokens.sql` läuft automatisch beim Backend-Start; bestehende Daten unberührt.
2. Deploy wie gewohnt (`deploy_proxmox.sh`); Frontend-Nginx-Update wird mit dem Frontend-Image ausgerollt.
3. Nutzer legen in den Einstellungen ein MCP-Token an und tragen `https://<domain>/api/mcp` samt Bearer-Header in ihrem MCP-Client ein; bestehende stdio-Konfigurationen funktionieren weiter.
4. Rollback: vorheriges Image starten; Tabelle `mcp_token` bleibt ohne Schaden bestehen, Stdio-Binary und REST-API sind unabhängig vom neuen Endpunkt.

## Docs & ADR

- ADR-0003 um einen Nachtrag/Status-Ergänzung „Hybrid: Streamable HTTP im Backend + stdio-Binary“ erweitern (oder neuen ADR anlegen, der ADR-0003 teilweise ersetzt) und in `docs/adr/README.md` sowie `docs/arc42.md` verlinken.
- README, `mcp/README.md`, `docs/DEPLOYMENT.md`, `docs/Help.md` + `docs/Help.en.md`, `docs/Release-Info.md` unter `## Unreleased`.
