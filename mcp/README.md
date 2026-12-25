# Vinyl Tracker MCP Server 🎵 (Rust)

Ein hochperformanter **Model Context Protocol (MCP) Server** in Rust, der die Dienste des **Vinyl Tracker Backends** vollständig für MCP-fähige KI-Assistenten bereitstellt.

Der Server ist **direkt im Backend eingebettet**: HTTP-fähige MCP-Clients verbinden sich per **Streamable HTTP** mit `https://<domain>/api/mcp` und einem persönlichen Token aus **Einstellungen → MCP-Zugriff** (Tokens werden nur einmal angezeigt und bei Passwort-Reset widerrufen). Das Binary `vinyl-mcp-server` in diesem Verzeichnis bleibt als dünner **stdio-Wrapper** für Clients ohne HTTP-Unterstützung erhalten. Beide Transporte nutzen dieselbe Implementierung im Shared Crate `backend/crates/vinyl-mcp`; die Ausführung delegiert weiterhin über die REST-API an das Backend (Rust/Axum), sodass Validierungs-, Synchronisations- (Discogs API) und Caching-Mechanismen nicht dupliziert werden.

---

## ⚡ Highlights

- **Offizielles Rust MCP SDK:** Basiert auf `rmcp` (v3.17) mit vollem Streamable-HTTP- und stdio-Transport.
- **Persönliche Tokens & stdio-Kompatibilität:** Im Backend authentifiziert ein Bearer-Token (pro Benutzer, widerrufbar) den HTTP-Endpunkt; das stdio-Binary unterstützt weiterhin Login via Benutzername/Passwort oder JWT-Bearer.
- **Kompakt & Null-Overhead:** Native Binärdatei (~10 MB), startet in Millisekunden und benötigt keine Runtime-Interpreter (Python/Node).
- **Saubere Standard-I/O-Trennung:** Protokoll-Nachrichten laufen strikt über `stdout`, strukturierte Logs und Fehlermeldungen über `stderr`.
- **Ressourcen & Prompts:** Unterstützt MCP-Ressourcen (`vinyl://`) und interaktive LLM-Prompts (Empfehlungen & Grading-Audits).

---

## 📋 Bereitgestellte MCP-Tools

| Tool-Name | Beschreibung | Parameter |
| :--- | :--- | :--- |
| `get_user_collection` | Ruft die persönliche Vinyl-Sammlung ab, mit berechnetem Lagerplatz (`storage`) bei konfigurierten Regalen | `page` (int), `per_page` (int), `sort` (`artist`, `listens`, `addedAt`), `sort_order` (`asc`, `desc`), `min_plays` (int), `search` (str), `storage_unit` (Regal-ID oder `unplaced`, optional), `compartment` (int, optional) |
| `sync_collection` | Startet den bidirektionalen Abgleich mit Discogs | *keine* |
| `add_to_collection` | Fügt ein Album via Discogs-Release-ID zur Sammlung hinzu, gleicht ab und nennt den Lagerplatz samt nötiger Verschiebungen | `release_id` (int) |
| `remove_from_collection` | Entfernt ein Album aus der Sammlung und von Discogs | `release_id` (int), `instance_id` (int, optional) |
| `get_want_to_have` | Ruft die Want-to-Have-Liste ab (Listen-`id`, `discogs_id`, Titel, Künstler, Jahr, Format, Genres, `created_at` in UTC), neueste zuerst | *keine* |
| `add_to_want_to_have` | Merkt ein Album per Discogs-Release-ID vor (nicht in der Sammlung); Meldung, wenn es schon im Bestand oder auf der Liste ist (409) | `discogs_id` (int) |
| `remove_from_want_to_have` | Entfernt einen Eintrag von der Want-to-Have-Liste (Sammlung bleibt unberührt) | `id` (int, Listen-ID aus `get_want_to_have`) |
| `scan_barcode` | Protokolliert ein Hör-Event via Barcode oder QR-Code | `barcode` (str, z. B. `discogs-id:12345` oder UPC/EAN) |
| `log_record_listen` | Protokolliert ein Hör-Event direkt per Record-ID oder Release-ID | `id` (int) |
| `delete_scan` | Löscht ein einzelnes Hör-Event | `id` (int) |
| `reset_all_listens` | Setzt alle Hör-Events des Nutzers zurück | *keine* |
| `get_recent_listens` | Historie der zuletzt gehörten Platten | `from` (YYYY-MM-DD), `to` (YYYY-MM-DD) |
| `get_top_records` | Meistgehörte Alben im Zeitraum | `from` (YYYY-MM-DD), `to` (YYYY-MM-DD) |
| `get_top_artists` | Meistgehörte Interpreten im Zeitraum mit Anzahl der gehörten Releases | `from` (YYYY-MM-DD), `to` (YYYY-MM-DD) |
| `get_collection_value` | Schätzwert der Sammlung von Discogs (min, med, max) | *keine* |
| `get_genre_breakdown` | Verteilung der Genres in der Sammlung | *keine* |
| `get_current_user` | Profilinformationen des eingeloggten Nutzers | *keine* |
| `get_random_record` | Zufällige Plattenempfehlung mit Genre- und Ungespielt-Filter | `genre` (str, optional), `unplayed_only` (bool, default `false`) |
| `get_unplayed_records` | Ungespielte Platten der Sammlung ("Shelf of Shame") | `page` (int), `per_page` (int) |
| `get_record_details` | Vollständige Album-Details mit Tracklist, Formaten, Labels, Identifiers (Matrix/Runout, Label Code) & Play-History – auch für Releases außerhalb der Sammlung | `id` (int, interne Record-ID oder Discogs-Release-ID) |
| `search_discogs` | Globale Discogs-Datenbanksuche, als Freitext und/oder strukturiert (für Platten ohne Barcode am besten `catno` + `label`) | `query` (str, optional), `catno`, `label`, `artist`, `release_title`, `year`, `country`, `format` (str, optional), `type` (str, optional), `page` (int), `per_page` (int) |
| `get_roon_zones` | Ruft aktive Roon-Audiozonen und Ausgaberäume ab | *keine* |
| `get_roon_status` | Prüft Verbindungs- und Pairing-Status des lokalen Roon Cores | *keine* |
| `play_record_on_roon` | Startet direkte Wiedergabe ('Play Now') eines Albums auf einem konfigurierten Roon Core | `artist` (str), `title` (str), `zone_id` (str, optional) |
| `update_record_condition` | Aktualisiert die Goldmine-Zustandseinstufung (Media/Sleeve) einer Platte | `id` (int), `media_condition` (str, optional), `sleeve_condition` (str, optional) |
| `refresh_collection_prices` | Aktualisiert Discogs-Marktpreise (Min, Median) der Sammlung | `only_missing` (bool, optional, default `true`) |
| `export_collection` | Exportiert die komplette Nutzersammlung als strukturierte Daten | `format` (`json` oder `csv`) |
| `get_record_placement` | Lagerplatz einer Platte: Regal, Fach (Zeile/Spalte) und Nachbarn | `discogs_id` (int) |
| `get_storage_layout` | Regal-Übersicht je Medium mit Füllstand und Künstlerbereich pro Fach | *keine* |
| `get_label_inbox` | Offene Label-Fotos aus der App als Bilder (älteste zuerst, auf max. 1024 px Kantenlänge verkleinert) samt IDs | `limit` (int, optional, Standard: 5, max. 10) |
| `resolve_label_photo` | Schließt ein Label-Foto ab (`identified` mit Discogs-Release-ID, `failed` oder zurück auf `pending`) | `id` (int), `status` (str), `discogs_id` (int, optional) |
| `create_manual_record` | Legt eine Platte ohne Discogs-Eintrag manuell an (negative ID) und liefert den Regalplatz; ohne Cover | `artist`, `title`, `format` (`LP`, `Double LP`, `CD`, `Double CD`), optional `year`, `label`, `catno`, `country`, `barcode`, `genres`, `media_condition`, `sleeve_condition`, `notes`, `value` |
| `check_manual_record` | Sucht den Discogs-Release einer manuellen Platte (Barcode, Katalognummer + Label, Künstler + Titel); markiert bereits vorhandene Exemplare, ändert nichts | `id` (int, negativ) |
| `take_over_manual_record` | Macht eine manuelle Platte nach **Bestätigung des Nutzers** zur Discogs-Platte – als neues Exemplar oder zusammengeführt mit einem vorhandenen; Hör-Historie und Regalplatz bleiben, alte QR-Etiketten funktionieren weiter | `id` (int), `release_id` (int), `mode` (`new_copy` oder `merge`, optional), `target_instance_id` (int, optional) |

> **Schlanke Antworten:** `get_user_collection` und `get_unplayed_records` liefern kompaktes JSON ohne Cover-Thumbnail (`basic_information.thumb`) und ohne das Discogs-`notes`-Array, das nur die Goldmine-Zustände wiederholt. Für reine Zählwerte genügt `per_page=1` (Feld `pagination.items`) oder die Ressource `vinyl://collection/summary`.

---

## 📦 Bereitgestellte MCP-Ressourcen

| URI | Name | MIME-Type | Beschreibung |
| :--- | :--- | :--- | :--- |
| `vinyl://collection/summary` | `collection_summary` | `application/json` | Gesamtübersicht der Sammlung (Gesamtzahl, Vinyl vs. CD, ungespielte Alben, Genreverteilung) |
| `vinyl://collection/value` | `collection_value` | `application/json` | Schätzwerte der Sammlung nach Discogs-Marktplatz (Minimum, Median, Maximum) |
| `vinyl://stats/overview` | `stats_overview` | `application/json` | Zusammenfassung der Hörstatistiken (Top-Platten und jüngste Hör-Events) |

---

## 💡 Bereitgestellte MCP-Prompts

| Prompt-Name | Beschreibung | Argumente |
| :--- | :--- | :--- |
| `recommend_record` | Kuratierte Empfehlungsvorlage für Vinyl-Alben basierend auf Genre und Stimmung | `genre` (str, optional), `mood` (str, optional) |
| `grading_audit` | Interaktive Prüfung und Einstufung unbewerteter Alben nach Goldmine-Standard | `limit` (int, optional, Standard: 10) |
| `identify_record_from_label` | Erkennt eine Platte (z. B. ältere Pressung ohne Barcode) anhand eines angehängten Label-Fotos und fügt sie nach Bestätigung hinzu oder loggt ein Hören | `action` (`add`, `listen` oder `ask`, optional, Standard: `ask`) |
| `process_label_inbox` | Arbeitet die in der App fotografierten Labels ab: erkennen, Bestätigungsliste, hinzufügen, Fotos abschließen | `limit` (int, optional, Standard: 5) |

---

## 🛠️ Installation & Bauen

### Option A: Fertige Binärdatei herunterladen (Kein Rust erforderlich)
Ab jedem Release stehen vorkompilierte Archive direkt unter **GitHub Releases** bereit:
* **Linux (x86_64):** `vinyl-mcp-server-linux-x86_64.tar.gz` (ideal für Proxmox, Ubuntu, Debian)
* **macOS (Apple Silicon):** `vinyl-mcp-server-macos-aarch64.tar.gz` (für M1/M2/M3/M4 Macs)
* **Windows (x86_64):** `vinyl-mcp-server-windows-x86_64.zip` (enthält `vinyl-mcp-server.exe`)

Einfach entpacken und den Pfad in deiner `mcp_config.json` eintragen. Auf macOS beim Aktualisieren die alte Datei erst löschen und dann die neue kopieren (`rm` + `cp`), sonst beendet macOS den Prozess beim Start.

### Option B: Aus dem Quellcode bauen
#### Voraussetzungen
- **Rust Toolchain:** Version 1.88+ (z. B. via `rustup` oder Homebrew `brew install rust`)
- **Vinyl Tracker Backend:** Laufendes Rust/Axum-Backend (z. B. via Docker `docker compose up -d` oder lokal auf Port 8080) **aus derselben Version** wie der MCP-Server – beide nutzen die gemeinsamen API-Typen aus `backend/crates/vinyl-api-types`, daher muss der vollständige Repo-Checkout zum Bauen vorhanden sein

### 1. Repository-Verzeichnis aufrufen
```bash
cd mcp
```

### 2. Tests ausführen
```bash
cargo test
```

### 3. Release-Binärdatei kompilieren
```bash
cargo build --release
```
Die erzeugte Binärdatei liegt anschließend unter:
```
./target/release/vinyl-mcp-server
```

---

## 🏷️ Version prüfen

```bash
vinyl-mcp-server --version   # z. B. "vinyl-mcp-server 1.13.0"
```

Die Version stammt aus `mcp/Cargo.toml` und wird auch im MCP-`initialize`-Handshake als
`serverInfo` gemeldet (`name: "vinyl-mcp-server"`, `version: "<Cargo.toml>"`).

---

## 🌐 Streamable HTTP (empfohlen)

1. In der App unter **Einstellungen → MCP-Zugriff** ein Token anlegen und kopieren (wird nur einmal angezeigt).
2. MCP-Client konfigurieren:

```json
{
  "mcpServers": {
    "vinyl-tracker": {
      "type": "http",
      "url": "https://vinyl.example.com/api/mcp",
      "headers": {
        "Authorization": "Bearer vtm_dein_token"
      }
    }
  }
}
```

Der Endpunkt arbeitet zustandslos und akzeptiert `Authorization: Bearer <Token>`; fehlende, ungültige oder widerrufene Tokens liefern `401`, Überschreitungen des Limits (`MCP_RATE_LIMIT_PER_MINUTE`) `429`. Bei einem Passwort-Reset werden alle Tokens des Benutzers widerrufen. Hosts werden über `MCP_ALLOWED_HOSTS` bzw. automatisch aus `WEBAUTHN_RP_ID`/`CORS_ALLOWED_ORIGINS` geprüft.

## ⚙️ Konfiguration (Umgebungsvariablen, stdio)

Der Server liest Konfigurationswerte aus Umgebungsvariablen oder einer optionalen `.env`-Datei:

| Variable | Beschreibung | Standardwert |
| :--- | :--- | :--- |
| `VINYL_API_URL` | URL des Vinyl Tracker Backends | `http://localhost:8080` |
| `VINYL_USERNAME` | Benutzername für automatischen Login | *(optional)* |
| `VINYL_PASSWORD` | Passwort für automatischen Login | *(optional)* |
| `VINYL_AUTH_TOKEN` | Alternativ: direkter JWT Bearer Token | *(optional)* |

> **Hinweis zur Authentifizierung:** Wenn `VINYL_USERNAME` und `VINYL_PASSWORD` konfiguriert sind, führt der MCP-Server beim Start automatisch einen Login gegen `/api/users/login` durch, speichert das Session-Token im Speicher und erneuert es bei Bedarf.
>
> Antwortet das Backend auf eine Anfrage mit `401`, loggt sich der Server einmal neu ein und wiederholt die Anfrage. Parallele Tool-Aufrufe teilen sich dabei denselben Login.

---

## 🔌 Einbindung in KI-Tools

Jeder MCP-Client mit stdio-Transport kann den Server einbinden. Die folgenden Abschnitte zeigen Beispiele.

### 1. Antigravity IDE
Füge den Server in deine globale oder Workspace-spezifische MCP-Konfiguration ein (z. B. `~/.gemini/antigravity-ide/mcp_config.json` oder `~/.gemini/config/mcp_config.json`):

```json
{
  "mcpServers": {
    "vinyl-tracker": {
      "command": "/path/to/vinyl-tracker/mcp/target/release/vinyl-mcp-server",
      "env": {
        "VINYL_API_URL": "http://localhost:8080",
        "VINYL_USERNAME": "dein_benutzername",
        "VINYL_PASSWORD": "dein_passwort"
      }
    }
  }
}
```

### 2. MCP-Clients mit JSON-Konfiguration
Viele Clients lesen eine JSON-Datei mit `mcpServers`. Bei Claude Desktop liegt sie unter `~/Library/Application Support/Claude/claude_desktop_config.json` (macOS) bzw. `%APPDATA%\Claude\claude_desktop_config.json` (Windows); andere Clients nutzen einen eigenen Pfad (siehe deren Dokumentation):

```json
{
  "mcpServers": {
    "vinyl-tracker": {
      "command": "/path/to/vinyl-tracker/mcp/target/release/vinyl-mcp-server",
      "env": {
        "VINYL_API_URL": "http://localhost:8080",
        "VINYL_USERNAME": "dein_benutzername",
        "VINYL_PASSWORD": "dein_passwort"
      }
    }
  }
}
```

Unter Windows zeigt `command` auf die `.exe`; Backslashes im JSON doppelt schreiben, z. B. `"command": "C:\\Tools\\vinyl-mcp-server.exe"`.

### 3. Cursor / VS Code (Cline / Roo-Code)
In den MCP-Einstellungen der jeweiligen Erweiterung hinzufügen:
- **Command:** `/path/to/vinyl-tracker/mcp/target/release/vinyl-mcp-server`
- **Env:**
  - `VINYL_API_URL`: `http://localhost:8080`
  - `VINYL_USERNAME`: `dein_benutzername`
  - `VINYL_PASSWORD`: `dein_passwort`

---

## 🚀 Direkter Funktionstest (Terminal)

Du kannst die Tools und das MCP-Protokoll direkt über die Befehlszeile testen:

```bash
# Initialisierung und Tool-Liste abfragen
printf '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"test","version":"1.0"}}}\n{"jsonrpc":"2.0","method":"notifications/initialized"}\n{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n' | ./target/release/vinyl-mcp-server
```
