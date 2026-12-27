# Proposal: MCP-Server direkt im Backend bereitstellen (Streamable HTTP) (#441)

## Why

Der MCP-Server ist heute ein eigenständiges Rust-Binary, das jeder Client lokal installieren, starten und über Umgebungsvariablen mit Backend-URL und Zugangsdaten konfigurieren muss. Das erzeugt Versions-Drift zwischen App und Binary, eigene Release-Artefakte für drei Plattformen und funktioniert nur, wenn das Backend vom Client-Rechner erreichbar ist. Für Remote-Clients und mobile/Web-Assistenten ist das unpraktisch.

Wird der MCP-Server direkt im Backend als Streamable-HTTP-Endpunkt bereitgestellt, genügt eine URL plus persönliches Zugriffstoken – ohne lokale Installation und immer in der Version der laufenden App.

## What Changes

- **MCP über Streamable HTTP im Backend**: Das Backend mountet einen MCP-Endpunkt unter `/api/mcp` (rmcp Streamable-HTTP-Transport). MCP-Clients verbinden sich per URL mit `Authorization: Bearer <Token>`.
- **Persönliche MCP-Zugriffstokens**: Angemeldete Benutzer können in den Einstellungen mehrere benannte Tokens anlegen (Klartext einmalig sichtbar), auflisten und widerrufen. Gespeichert wird nur ein Hash; Tokens sind pro Benutzer gescopet, laufen nicht ab und verlieren bei Widerruf, Passwort-Reset, Blockierung oder Löschung des Kontos sofort ihre Gültigkeit. Maximal 10 aktive Tokens pro Konto.
- **Gemeinsame Tool-Implementierung**: Die bestehende Tool-, Resource- und Prompt-Logik aus `mcp/` wird in ein gemeinsames, transportunabhängiges Crate ausgelagert. Backend (HTTP) und das bestehende stdio-Binary nutzen exakt dieselbe Implementierung.
- **Stdio-Binary bleibt als dünner Wrapper**: Clients ohne Streamable-HTTP-Unterstützung starten weiterhin `vinyl-mcp-server` per stdio; Authentifizierung und Tool-Verhalten bleiben kompatibel.
- **Sicherheit & Betrieb**: Bearer-Token-Prüfung mit `401` bei fehlendem/ungültigem/widerrufenem Token, Rate-Limiting auf dem MCP-Endpunkt, `401` bei blockierten Konten, deaktivierte Proxy-Pufferung für Streaming-Antworten, klare Fehlerbehandlung ohne Token-Leak in Logs.
- **Einstellungen & Doku**: Neue Einstellungssektion „MCP-Zugriff“ mit Token-Verwaltung, Endpunkt-URL und Konfigurationsbeispiel; `docs/Help.md`/`Help.en.md`, README, `mcp/README.md`, ADR-0003-Ablösung bzw. -Nachtrag, `docs/arc42.md` und `docs/DEPLOYMENT.md` werden aktualisiert.
- **Keine Breaking Changes** an bestehenden REST-Endpunkten, MCP-Tools, dem JSON-Backup-Format oder der stdio-Konfiguration.

## Capabilities

### New Capabilities

- `mcp-access-tokens`: Persönliche Bearer-Tokens für den MCP-Zugriff (Anlegen mit einmaliger Anzeige, Auflisten, Widerrufen, Sicherheitsregeln, Einstellungen-UI).

### Modified Capabilities

- `mcp`: Zusätzlicher Streamable-HTTP-Endpunkt `/api/mcp` im Backend mit Token-Authentifizierung; gemeinsame Tool-Implementierung für HTTP und stdio; unveränderte Tool-, Resource- und Prompt-Semantik.

## Impact

- **Backend:** Neues MCP-Modul/Crate-Anbindung, Route `/api/mcp` (Streamable HTTP), MCP-Token-Middleware, Migration `21_add_mcp_tokens.sql` (`mcp_token`), neue Endpunkte unter `/api/users/me/mcp-tokens`, Rate-Limiting, Ausnahme vom Standard-Request-Timeout für Streaming.
- **MCP:** Gemeinsame Library `backend/crates/vinyl-mcp` (Server, Tools, Resources, Prompts, API-Client); Backend bindet sie direkt ein, `mcp/` wird dünner stdio-Wrapper; Abhängigkeit `rmcp` mit Feature `transport-streamable-http-server` im Backend.
- **Frontend:** Neue Einstellungskarte „MCP-Zugriff“ (Token anlegen/auflisten/widerrufen, URL- und Konfigurationshinweis), i18n de/en, Tests.
- **Infrastruktur:** `frontend/nginx.conf` (Streaming/SSE für `/api/mcp`, `proxy_buffering off`), Proxy-Hinweise in `docs/DEPLOYMENT.md`; neue optionale Variablen `MCP_ALLOWED_HOSTS`, `MCP_RATE_LIMIT_PER_MINUTE`, `MCP_AUTH_RATE_LIMIT_PER_MINUTE`, `INTERNAL_API_BASE_URL` werden in den Compose-Dateien und `.env.example` durchgereicht/dokumentiert.
- **Dokumentation:** README, `mcp/README.md`, `docs/Help.md`/`Help.en.md`, `docs/DEPLOYMENT.md`, `docs/arc42.md`, ADR (Nachtrag zu ADR-0003 oder neuer ADR), `docs/Release-Info.md`.
- **Nicht im Umfang:** OAuth 2.1/Dynamic Client Registration, Entfernen der stdio-Binaries/Release-Assets, Umbau der Tools auf direkte Backend-Service-Aufrufe (weiterhin REST-Client).
