# ADR-0029: Eingebetteter MCP-Server mit Streamable HTTP und persönlichen Tokens

* **Status:** Accepted
* **Datum:** 2026-12-25
* **Beteiligte:** Entwicklungsteam / Core Maintainer
* **Kontextbezug:** GitHub Issue [#441](https://github.com/gerontosepp/vinyl-tracker/issues/441), ergänzt [ADR-0003](0003-nativer-rust-mcp-server-mit-rmcp.md)

---

## Kontext & Problemstellung

Der MCP-Server war bisher ein eigenständiges Binary (`mcp/`), das jeder Client lokal installieren und per stdio starten musste. Das erzeugte Versions-Drift zwischen App und Binary, eigene Release-Artefakte für drei Plattformen und funktionierte nicht für Clients ohne lokalen Prozess (z. B. mobile oder Web-Assistenten) oder außerhalb des eigenen Rechners.

Gleichzeitig sollen die bestehenden MCP-Tools, Resources und Prompts unverändert bleiben und keine zweite Implementierung entstehen. Ein öffentlich erreichbarer MCP-Endpunkt braucht zudem eine Authentifizierung, die sich pro Benutzer widerrufen lässt, ohne Passwörter in Client-Konfigurationen zu hinterlegen.

## Entscheidungstreiber

* **Einmalige Tool-Implementierung** für alle Transporte (keine Drift zwischen HTTP und stdio).
* **Keine lokale Installation nötig** für HTTP-fähige MCP-Clients; erreichbar über die bestehende HTTPS-Domain und den Nginx.
* **Sichere Authentifizierung** mit widerrufbaren, pro Konto gescopeten Tokens, ohne die bestehende REST-Authentifizierung zu vermischen.
* **Betriebsstabilität** ohne serverseitige Session-Zustände und ohne Kollision mit der TLS-/Multi-Arch-Strategie des Backends (ADR-0024).

## Betrachtete Optionen

* **Option 1: MCP-Logik als Shared Crate + Streamable HTTP im Backend + stdio-Binary als Wrapper (Gewählt)**
  * Gemeinsame Library `backend/crates/vinyl-mcp`, die Backend und `mcp/` nutzen.
  * `/api/mcp` spricht stateless Streamable HTTP (`rmcp`, `json_response` bevorzugt, SSE-Fallback).
  * Authentifizierung über persönliche MCP-Tokens (`mcp_token`, nur SHA-256-Hash gespeichert) als Bearer-Header; intern wird pro Anfrage ein kurzlebiges JWT für den REST-Loopback erzeugt.
  * *Vorteile:* ein Tool-Code, Remote-Nutzung ohne Binary, sofortiger Widerruf, keine Session-Store-Komplexität.
  * *Nachteile:* intern ein zusätzlicher Loopback-REST-Aufruf pro Tool-Aufruf; HTTP-fähiger Client benötigt Token-Konfiguration.

* **Option 2: MCP-Server nur als Remote-Proxy/Bridge an das bestehende Binary**
  * *Nachteile:* weiterhin Binary-Deployment, komplexere Fehlerbehandlung, keine echte Einbettung.

* **Option 3: MCP-Tools direkt auf Backend-Services umbauen**
  * *Nachteile:* großer Refactor aller Tools; als späteres Optimierungsthema zurückgestellt.

## Entscheidung

Option 1 wird umgesetzt:

* **Transport:** `/api/mcp` im Backend (stateless Streamable HTTP, `NeverSessionManager`). Jede Anfrage wird authentifiziert; `Host`-Header-Prüfung über `MCP_ALLOWED_HOSTS` (Default: localhost, Loopback sowie Hosts aus `WEBAUTHN_RP_ID` und `CORS_ALLOWED_ORIGINS`).
* **Authentifizierung:** Persönliche Tokens im Format `vtm_<43 base64url Zeichen>` aus 32 Zufallsbytes, gehasht in `mcp_token` (Migration 21). Anlegen (max. 10 pro Konto, atomar per Advisory-Lock), Auflisten (nur Metadaten), Widerrufen; Klartext nur einmal bei Anlegen. Tokens werden bei Widerruf, Blockierung, Kontolöschung und jedem Passwort-Reset (Selbstbedienung und Admin) ungültig. Der Endpunkt ist pro Benutzer rate-limitiert (`MCP_RATE_LIMIT_PER_MINUTE`, Default 60) und zusätzlich vor der Token-Prüfung per Client-IP (`MCP_AUTH_RATE_LIMIT_PER_MINUTE`, Default 120).
* **Tool-Ausführung:** Middleware legt `McpRequestContext` mit internem Kurzzeit-JWT (TTL `max(300 s, long_request_timeout_secs + 60 s)`) und gepooltem `reqwest::Client` in die Request-Extensions; die Tool-Handler beziehen daraus ihren `VinylApiClient` (REST-Loopback, `INTERNAL_API_BASE_URL`, Default `http://127.0.0.1:<PORT>`). Beim stdio-Transport bleibt der statisch konfigurierte Client Fallback.
* **TLS:** `vinyl-mcp` nutzt `reqwest` mit `default-features = false` (`json`, `query`, `rustls-no-provider`); der `ring`-Provider-Helfer (ADR-0024) lebt im Shared Crate, damit die Cargo-Feature-Unifikation im Backend-Workspace kein `aws-lc-rs` einschleust.
* **stdio-Kompatibilität:** `mcp/` bleibt als dünner Wrapper mit den bisherigen Umgebungsvariablen und CLI-Optionen erhalten.
* **Betrieb:** Nginx leitet `/api/mcp` ohne Response-Buffering weiter; die Route ist vom Standard-Request-Timeout ausgenommen.

## Konsequenzen

### Positive Effekte
* Ein Tool-/Resource-/Prompt-Bestand für HTTP und stdio; Paritätstests sichern die Registrierung ab.
* MCP-Clients brauchen nur URL + Token; kein Binary, keine Versions-Drift.
* Tokens sind gehasht, einzeln widerrufbar und an Kontostatus/Passwort-Reset gekoppelt.
* Stateless HTTP übersteht Backend-Neustarts und vermeidet Cross-User-Session-Risiken.

### Nachteile & Risiken
* Interne Tool-Aufrufe gehen per Loopback über die REST-API (geringe Latenz, kann später durch direkte Service-Aufrufe ersetzt werden).
* Tokens laufen nicht ab; als Kompensation werden sie bei Passwort-Reset, Blockierung und Löschung widerrufen.
* Ein vorgeschalteter Reverse Proxy muss Streaming für `/api/mcp` zulassen.
* `mcp/` und `backend/` pflegen weiterhin eigene Lockfiles; der Release-Prozess muss die Versionen synchron bumpen.
