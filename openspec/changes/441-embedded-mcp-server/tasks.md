# Tasks

## 1. Gemeinsames MCP-Crate

- [ ] 1.1 Neues Library-Crate `backend/crates/vinyl-mcp` anlegen (Server, Tools, Resources, Prompts, `VinylApiClient`, Models aus `mcp/src/` übernehmen, `rmcp` mit `macros`/`server`-Features, Abhängigkeit auf `vinyl-api-types`); `[workspace] members` und `default-members` in `backend/Cargo.toml` erweitern. Verifikation: `cargo test --manifest-path backend/Cargo.toml -p vinyl-mcp` findet die bisherigen `mcp`-Tests und läuft grün.
- [ ] 1.2 Tool-Kontext transportunabhängig machen: Tool-Handler beziehen ihren API-Client aus `RequestContext.extensions` (HTTP-Kontext mit internem JWT), mit Fallback auf den statisch konfigurierten Client für stdio. Verifikation: Unit-/Contract-Test ruft ein Tool mit injiziertem Kontext-Client auf und erhält dessen Antwort; stdio-Pfad nutzt weiterhin den Env-Client.
- [ ] 1.3 `mcp/` auf dünnen stdio-Wrapper reduzieren: `main.rs` (CLI-Flags, `--version`/`--help`, Logging, Env-Variablen, `rmcp::transport::stdio()`) nutzt `vinyl-mcp`; Paketversion bleibt synchron. Verifikation: `cargo test --manifest-path mcp/Cargo.toml`, `cargo build --manifest-path mcp/Cargo.toml` und `./target/debug/vinyl-mcp-server --version` liefern `vinyl-mcp-server <Version>`.
- [ ] 1.4 Release-/CI-Anpassung prüfen: Version-Bump-Skript(e) und CI-Pfadfilter/Werkzeugprüfungen um `backend/crates/vinyl-mcp` ergänzen. Verifikation: `grep -rn "vinyl-api-types\|crates/" scripts .github/workflows` zeigt die Stellen; lokaler Trockenlauf bzw. `cargo fmt --manifest-path backend/Cargo.toml --all -- --check` schlägt nicht wegen des neuen Crates fehl.

## 2. Backend: Tokens & Streamable-HTTP-Endpunkt

- [ ] 2.1 Migration `backend/migrations/21_add_mcp_tokens.sql` mit Tabelle `mcp_token` (`id`, `user_id` FK ON DELETE CASCADE, `name` VARCHAR(100), `token_hash` CHAR(64) UNIQUE, `token_prefix` VARCHAR(16), `created_at`, `last_used_at`) und Index auf `user_id`; Migrations-/Cascade-Test ergänzen. Verifikation: `cargo test --manifest-path backend/Cargo.toml` inkl. Migrationstest grün; Backend-Start wendet Migration im lokalen Stack an.
- [ ] 2.2 `McpTokenService` (Tokenformat `vtm_` + 32 Zufallsbytes base64url, SHA-256-Hash, max. 10 Tokens, Namensvalidierung 1–100 Zeichen) und DTOs/Modelle implementieren. Verifikation: Unit-Tests für Formatlänge, Hashing (nie Klartext gespeichert), Limit `409` und Validierung `400`.
- [ ] 2.3 Routen `GET/POST /api/users/me/mcp-tokens` und `DELETE /api/users/me/mcp-tokens/{id}` unter `users::router` (`CurrentUser`, nur eigene Tokens) implementieren; `POST` liefert Klartext einmalig, Liste ohne Token/Hash, fremde ID `404`. Verifikation: Integrationstests in `backend/tests/` decken Anlegen (201 + Token), Liste (kein Klartext), Limit (409), Widerruf (204) und fremde ID (404) ab.
- [ ] 2.4 Middleware/Extraktor für `/api/mcp`: Bearer-Token hashen und laden, `is_active` prüfen (`401`), Rate-Limit pro Benutzer (`MCP_RATE_LIMIT_PER_MINUTE`, Default 60, `429`), kurzlebiges internes JWT erzeugen und `McpRequestContext` in die Request-Extensions legen; `last_used_at` gedrosselt aktualisieren. Verifikation: Integrationstests für fehlendes/ungültiges/widerrufenes Token (`401`), blockierten Benutzer (`401`), Rate-Limit (`429`) und dass die Fehlerantwort das Token nicht enthält.
- [ ] 2.5 Streamable-HTTP-Route `/api/mcp` in `routes/mod.rs` mit `rmcp::transport::streamable_http_server` (`transport-streamable-http-server`-Feature, stateless, `allowed_hosts` aus `MCP_ALLOWED_HOSTS` + Default `localhost`/`127.0.0.1`/`::1`/`WEBAUTHN_RP_ID`, `json_response` bevorzugt) und `INTERNAL_API_BASE_URL` (Default `http://127.0.0.1:<PORT>`) in `Config`/`AppState` einbinden. Verifikation: Integrationstest startet einen lokalen Axum-Listener, führt `initialize` und einen Tool-Aufruf (`get_current_user`/`get_user_collection`) mit gültigem Token aus und erhält `200` mit JSON-RPC-Antwort; Test mit fremdem `Host`-Header wird abgewiesen.
- [ ] 2.6 `/api/mcp` vom Standard-Request-Timeout in `routes/timeout.rs` ausnehmen und Tool-/Streaming-Verhalten prüfen. Verifikation: Test mit künstlich verlängerter Antwort (oder kurzem konfiguriertem Standard-Timeout) zeigt, dass eine MCP-Anfrage nicht mit `408`/Timeout abgebrochen wird.
- [ ] 2.7 Ownership- und Paritätstests: zwei Benutzer mit eigenen Tokens erhalten getrennte Sammlungen; HTTP-Endpunkt registriert dieselben Tools/Resources/Prompts wie die stdio-Serverinstanz. Verifikation: Integrationstests in `backend/tests/mcp_*` und Shared-Crate-Tests grün.
- [ ] 2.8 Qualitätsgate Backend: `cargo fmt --manifest-path backend/Cargo.toml --all -- --check`, `cargo test --manifest-path backend/Cargo.toml`, `cargo clippy --manifest-path backend/Cargo.toml --all-targets -- -D warnings`, `cargo llvm-cov --manifest-path backend/Cargo.toml --summary-only --fail-under-lines 80`. Verifikation: alle vier Befehle erfolgreich.

## 3. Frontend: Einstellungen „MCP-Zugriff“

- [ ] 3.1 API-Service/Modelle für `/api/users/me/mcp-tokens` (Liste, Anlegen, Widerrufen) mit Fehlerbehandlung ergänzen. Verifikation: Service-Unit-Tests mit `HttpTestingController` für Erfolg und Fehlerfälle.
- [ ] 3.2 `McpSettingsComponent` in den Einstellungen einbinden: Token-Liste (Name, Präfix, angelegt, zuletzt genutzt), Anlegen-Formular, Einmal-Anzeige des Klartext-Tokens mit Kopierbutton (nach Schließen nicht erneut sichtbar), Widerruf mit Bestätigung, Endpunkt-URL `${location.origin}/api/mcp` und Header-Konfigurationsbeispiel. Verifikation: Komponententests für Anlegen/Einmal-Anzeige/Widerruf/leere Liste; Komponente in Settings-Seite sichtbar.
- [ ] 3.3 i18n-Keys de/en für alle Texte, Tooltips und Fehlermeldungen ergänzen. Verifikation: kein fehlender Key in `de`/`en` (Tests bzw. `npm run lint`), Texte in beiden Sprachen vorhanden.
- [ ] 3.4 Frontend-Qualitätsgate: `cd frontend && npm run lint && npm test -- --watch=false --coverage && npm run build`. Verifikation: alle drei Befehle erfolgreich, Coverage ≥ 80 %.

## 4. Infrastruktur, Dokumentation & Abschluss

- [ ] 4.1 `frontend/nginx.conf` für Streaming unter `/api` bzw. `/api/mcp` anpassen (`proxy_http_version 1.1`, `proxy_buffering off`, `proxy_cache off`) und `docs/DEPLOYMENT.md` um MCP-Konfiguration (`MCP_ALLOWED_HOSTS`, `MCP_RATE_LIMIT_PER_MINUTE`, `INTERNAL_API_BASE_URL`, Proxy-Hinweis) ergänzen. Verifikation: Nginx-Konfigurationsdiff geprüft; `docker compose up --build -d` im lokalen Stack, `curl` auf `/api/mcp` liefert `401` ohne Token (nicht `404`/`502`).
- [ ] 4.2 ADR-0003 per Status/Nachtrag um den Hybrid-Ansatz (Streamable HTTP im Backend + stdio-Binary) erweitern oder neuen ADR anlegen; in `docs/adr/README.md` und `docs/arc42.md` verlinken und Architektur/Endpunkte aktualisieren. Verifikation: ADR-Datei vorhanden, Links in beiden Indizes korrekt.
- [ ] 4.3 README, `mcp/README.md`, `docs/Help.md` + `docs/Help.en.md` um HTTP-Endpunkt, Token-Anlage und Client-Konfiguration ergänzen; Help-Daten mit `node scripts/sync-help.js` synchronisieren. Verifikation: Doku-Abschnitte in beiden Sprachen vorhanden, `git diff --stat` zeigt synchronisierte Help-Dateien.
- [ ] 4.4 `docs/Release-Info.md` unter `## Unreleased` ergänzen und `node scripts/sync-release-info.js` ausführen. Verifikation: generierte Release-Info-Dateien enthalten den Eintrag.
- [ ] 4.5 Lokalen OrbStack-Stack aktualisieren (`docker compose up --build -d backend frontend` oder `docker compose restart frontend`), Backend `healthy`, Frontend-Bundle neu gebaut; Smoke-Test: Token in der Oberfläche anlegen, `/api/mcp` mit `initialize` per `curl` erreichen und Token widerrufen (`401`). Verifikation: `docker compose ps` gesund, Smoke-Test erfolgreich.

## 5. Review & Abschluss

- [ ] 5.1 Review gemäß `ticket-workflow` (inkl. `rust-best-practices`/`angular-developer`; Auth-/Endpunkt-Änderung = Effort `high`), Findings beheben und Tests erneut ausführen. Verifikation: Review-Ergebnisse im PR-Body dokumentiert, alle Quality Gates grün.
- [ ] 5.2 Alle Tests (Backend, MCP-Binary, Frontend) erneut ausführen und `git status` auf ungewollte Dateien prüfen. Verifikation: Testbefehle aus 2.8, 1.3 und 3.4 erfolgreich.

## Workflow follow-up

- Issue #441 mit dem PR schließen (`Closes #441`), PR gegen `develop`; Merge nur auf ausdrückliche Anweisung.
- OpenSpec-Change nach Merge in separatem PR archivieren (`./scripts/opsx.sh archive 441-embedded-mcp-server`) und `openspec/specs/` synchronisieren.
