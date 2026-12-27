# Model Context Protocol Server (MCP)

## Purpose
Stellt einen nativen Model Context Protocol (MCP) Server in Rust bereit, über den KI-Assistenten (wie Claude Desktop, Google Antigravity, Cursor) semantische Aktionen und Abfragen auf der Vinyl-Sammlung, dem Hardware-Scanner und der Roon-Audioausgabe direkt ausführen können.

## Requirements

### Requirement: MCP Server-Architektur und Stdio-Transport

Der MCP-Server MUST dieselben MCP-Dienste über zwei Transporte bereitstellen: **Streamable HTTP** direkt im Backend unter `/api/mcp` und **stdio** über das eigenständige Binary `vinyl-mcp-server`. Beide Transporte MUST dieselbe Tool-, Resource- und Prompt-Implementierung nutzen; die Ausführung MUST weiterhin an die REST-API des Backends delegieren.

#### Scenario: Tool-Initialisierung über Stdio

- **WHEN** ein MCP-Client den Server über `stdio` startet und die `initialize`-Methode aufruft
- **THEN** meldet der Server seine Server-Informationen und deklarierten Fähigkeiten erfolgreich zurück.

#### Scenario: Tool-Initialisierung über Streamable HTTP

- **WHEN** ein MCP-Client `POST /api/mcp` mit gültigem Bearer-Token, `Accept: application/json, text/event-stream` und einer `initialize`-Anfrage aufruft
- **THEN** meldet der Server dieselben Server-Informationen und deklarierten Fähigkeiten wie über stdio zurück.

### Requirement: Server-Identität und Kommandozeilen-Optionen

Der Server MUST im `initialize`-Handshake als `serverInfo` den Namen `vinyl-mcp-server` und die Version der Anwendung (Release-Version von Backend und MCP) melden – nicht die Version des `rmcp`-Frameworks. Das Binary MUST zusätzlich `--version`/`-V` und `--help`/`-h` unterstützen und sich danach beenden, ohne den Stdio-Transport zu starten.

#### Scenario: Version ohne MCP-Handshake prüfen

- **WHEN** das Binary mit `--version` oder `-V` gestartet wird
- **THEN** schreibt es `vinyl-mcp-server <Version>` auf stdout und beendet sich erfolgreich.

#### Scenario: Nutzungshinweis anzeigen

- **WHEN** das Binary mit `--help` oder `-h` gestartet wird
- **THEN** schreibt es Nutzungshinweis und verfügbare Umgebungsvariablen auf stdout und beendet sich erfolgreich.

### Requirement: Bereitstellung registrierter MCP-Tools
Der Server stellt spezialisierte Tools für Sammlungsabfragen, Sammlungs-Management, Roon-Wiedergabe, Hardware-Scanning und Benutzerverwaltung bereit:
- Sammlungsabfragen (`get_user_collection`, `get_record_details`, `get_random_record`, `get_top_records`, `get_unplayed_records`, `get_recent_listens`, `get_genre_breakdown`, `get_collection_value`)
- Sammlungs-Management (`add_to_collection`, `remove_from_collection`, `update_record_condition`, `refresh_collection_prices`, `sync_collection`)
- Want-to-Have (`get_want_to_have`, `add_to_want_to_have`, `remove_from_want_to_have`)
- Wiedergabe & Tracking (`log_record_listen`, `reset_all_listens`, `play_record_on_roon`, `get_roon_zones`, `get_roon_status`)
- Barcode & Scanning (`scan_barcode`, `delete_scan`, `search_discogs`)
- Profil (`get_current_user`)

#### Scenario: Ausführung eines registrierten Tools
- **WHEN** der MCP-Client ein gültiges registriertes Tool mit passenden Parametern aufruft
- **THEN** führt der Server den entsprechenden Backend-Request aus und liefert das Ergebnis im standardisierten MCP-Tool-Format zurück.

### Requirement: Validierung und strukturierte Fehlerbehandlung
Jedes Tool definiert ein striktes JSON-Schema für Parameter. Fehler werden als strukturierte JSON-RPC Fehlerobjekte zurückgegeben.

#### Scenario: Validierungsfehler bei ungültigen Parametern
- **WHEN** ein Tool mit ungültigen Parametern aufgerufen wird
- **THEN** antwortet der Server mit einem standardisierten JSON-RPC Fehlercode und einer aussagekräftigen Fehlermeldung.

### Requirement: Sammlungs-Export über MCP Tool
Der MCP-Server bietet das Tool `export_collection`, um die vollständige Sammlung des Benutzers in den Formaten `json` oder `csv` zu exportieren.

#### Scenario: Export der Sammlung als JSON
- **GIVEN** der authentifizierte Benutzer hat Alben in der Sammlung
- **WHEN** der MCP-Client das Tool `export_collection` mit `format: "json"` aufruft
- **THEN** gibt der Server die exportierten Sammlungsdaten als JSON-Zeichenkette zurück.

#### Scenario: Export der Sammlung als CSV
- **GIVEN** der authentifizierte Benutzer hat Alben in der Sammlung
- **WHEN** der MCP-Client das Tool `export_collection` mit `format: "csv"` aufruft
- **THEN** gibt der Server die exportierten Sammlungsdaten im tabellarischen CSV-Format zurück.

### Requirement: Bereitstellung von MCP Resources
Der MCP-Server stellt strukturierte Kontextdaten über das `vinyl://`-URI-Schema als lesbare Ressourcen bereit:
- `vinyl://collection/summary`: Sammlungsübersicht (Anzahl Alben, Formatverteilung Vinyl vs. CD, ungespielte Platten).
- `vinyl://collection/value`: Aktueller Schätzwert der Sammlung (Minimum, Median, Maximum).
- `vinyl://stats/overview`: Hörstatistiken (Top-Platten, zuletzt gespielte Alben).

#### Scenario: Abruf der Sammlungsübersicht
- **WHEN** der MCP-Client die Ressource `vinyl://collection/summary` anfragt
- **THEN** liefert der Server die Zusammenfassung der Sammlung als strukturierte JSON-Ressource zurück.

#### Scenario: Abruf des Schätzwerts
- **WHEN** der MCP-Client die Ressource `vinyl://collection/value` anfragt
- **THEN** liefert der Server die Schätzwerte der Sammlung als Ressource zurück.

#### Scenario: Abruf der Hörstatistiken
- **WHEN** der MCP-Client die Ressource `vinyl://stats/overview` anfragt
- **THEN** liefert der Server die Übersicht der zuletzt gespielten und meistgehörten Alben zurück.

### Requirement: Bereitstellung von interaktiven MCP Prompts
Der MCP-Server stellt vordefinierte Prompt-Vorlagen für LLMs zur Verfügung:
- `recommend_record`: Prompt für Genre- und stimmungsbasierte Plattenempfehlungen aus der eigenen Sammlung.
- `grading_audit`: Prompt zur Identifikation von Alben mit fehlender Goldmine-Zustandsbewertung und geführten Vervollständigung.

#### Scenario: Aufruf des Plattenempfehlungs-Prompts
- **WHEN** der MCP-Client den Prompt `recommend_record` mit optionalen Parametern `genre` und `mood` abruft
- **THEN** generiert der Server eine strukturierte Prompt-Nachricht mit Anweisungen zur Sammlungsanalyse und Albenempfehlung.

#### Scenario: Aufruf des Grading-Audit-Prompts
- **WHEN** der MCP-Client den Prompt `grading_audit` abruft
- **THEN** generiert der Server eine strukturierte Prompt-Nachricht zur Überprüfung unbewerteter Alben.

### Requirement: API-Vertrag zwischen MCP-Server und Backend
Der MCP-Server MUST Backend-Antworten mit denselben Datentypen deserialisieren, mit denen das Backend sie serialisiert (gemeinsame Crate `vinyl-api-types`). Tool-Ergebnisse SHALL die vom Backend gelieferten Informationen vollständig wiedergeben.

#### Scenario: Ergebnis einer Sammlungs-Synchronisation
- **GIVEN** der authentifizierte Benutzer hat ein verbundenes Discogs-Konto
- **WHEN** der MCP-Client das Tool `sync_collection` aufruft und das Backend die Synchronisation erfolgreich abschließt
- **THEN** meldet der Server die Anzahl hinzugefügter, aktualisierter und entfernter Alben sowie die Gesamtzahl der Sammlung.

#### Scenario: Ergebnis nach dem Hinzufügen eines Albums
- **WHEN** der MCP-Client das Tool `add_to_collection` mit einer gültigen Discogs-Release-ID aufruft
- **THEN** bestätigt der Server das Hinzufügen und meldet das Ergebnis der anschließenden Synchronisation (hinzugefügt, aktualisiert, entfernt, gesamt).

#### Scenario: Meistgespielte Platten mit Wiedergabeanzahl
- **GIVEN** der Benutzer hat mindestens eine Platte gehört
- **WHEN** der MCP-Client das Tool `get_top_records` aufruft oder die Ressource `vinyl://stats/overview` anfragt
- **THEN** liefert der Server die meistgespielten Platten jeweils mit Titel, Künstler und Wiedergabeanzahl.

#### Scenario: Schätzwert der Sammlung
- **GIVEN** der Benutzer hat ein verbundenes Discogs-Konto
- **WHEN** der MCP-Client das Tool `get_collection_value` aufruft oder die Ressource `vinyl://collection/value` anfragt
- **THEN** liefert der Server Minimum, Median und Maximum jeweils mit Betrag und Währung.

#### Scenario: Barcode-Scan mit erkannter Platte
- **WHEN** der MCP-Client das Tool `scan_barcode` mit einem Barcode aufruft, der einer Platte der Sammlung zugeordnet ist
- **THEN** enthält das Ergebnis die erkannte Platte (Discogs-ID, Titel, Künstler).

#### Scenario: Barcode-Scan ohne Treffer in der Sammlung
- **WHEN** der MCP-Client das Tool `scan_barcode` mit einem Barcode aufruft, der nicht in der Sammlung ist, für den Discogs aber Releases kennt
- **THEN** enthält das Ergebnis die Discogs-Vorschläge, damit der Benutzer eines der Releases hinzufügen kann.

### Requirement: Meistgespielte Interpreten per MCP
Der MCP-Server MUST das Tool `get_top_artists` mit optionalem Zeitraum (`from`, `to` als `YYYY-MM-DD`) bereitstellen, das die Rangliste aus `GET /api/analytics/top-artists` mit Interpret, Hördurchgängen und Anzahl der Releases ausgibt.

#### Scenario: Wen höre ich am meisten?
- **WHEN** ein MCP-Client `get_top_artists` ohne Zeitraum aufruft
- **THEN** erhält er die Interpreten absteigend nach Hördurchgängen mit Anzahl der Hördurchgänge und Releases

### Requirement: Strukturierte Discogs-Suche
Das MCP-Tool `search_discogs` und `GET /api/discogs/search` MUST neben dem Freitext `query` die Filter `catno`, `label`, `artist`, `release_title`, `year`, `country` und `format` akzeptieren und an Discogs weiterreichen. Mindestens `query` oder ein Filter MUST gesetzt sein. Suchergebnisse MUST die Labels enthalten; `get_record_details` MUST die Identifiers (z. B. Matrix/Runout) und Notizen des Releases liefern, auch für Releases außerhalb der Sammlung.

#### Scenario: Suche nach Katalognummer und Label
- **WHEN** der MCP-Client `search_discogs` mit `catno: "SHVL 804"` und `label: "Harvest"` aufruft
- **THEN** sucht das Backend bei Discogs mit diesen Filtern und liefert passende Releases inklusive Labels

#### Scenario: Suche ohne Kriterien
- **WHEN** weder `query` noch ein Filter gesetzt ist
- **THEN** antwortet das Backend mit 400

### Requirement: Label-Inbox über MCP
Der MCP-Server MUST das Tool `get_label_inbox` (optional `limit`, Standard 5) bereitstellen, das offene Label-Fotos als Bild-Inhalt (`image/jpeg`) zusammen mit ihren IDs liefert. Die Fotos MUST auf höchstens 1024 px lange Kante verkleinert sein (Abruf mit `max_edge=1024`), um Bild-Tokens zu sparen. Außerdem MUST der Server `resolve_label_photo` (`id`, `status`, optional `discogs_id`) zum Abschließen bereitstellen.

#### Scenario: Inbox abrufen
- **WHEN** der Client `get_label_inbox` aufruft und zwei Fotos offen sind
- **THEN** enthält das Ergebnis einen Text-Block mit den IDs und zwei Bild-Blöcke

#### Scenario: Verkleinerte Fotos
- **WHEN** der Client `get_label_inbox` aufruft
- **THEN** fordert der MCP-Server jedes Bild mit `max_edge=1024` beim Backend an

#### Scenario: Foto abschließen
- **WHEN** der Client `resolve_label_photo` mit `status: "identified"` und einer Discogs-ID aufruft
- **THEN** ist das Foto nicht mehr in der Inbox

### Requirement: Prompts zur Label-Erkennung
Der MCP-Server MUST die Prompts `identify_record_from_label` und `process_label_inbox` bereitstellen. Beide MUST Claude anleiten, Label-Angaben zu lesen, strukturiert zu suchen, Kandidaten über `get_record_details` zu prüfen und erst nach Bestätigung des Nutzers `add_to_collection` bzw. `scan_barcode` aufzurufen.

#### Scenario: Prompt abrufen
- **WHEN** der Client den Prompt `identify_record_from_label` abruft
- **THEN** enthält er die Anweisung, vor dem Hinzufügen die Bestätigung des Nutzers einzuholen

### Requirement: Manuelle Platte per MCP anlegen
Der MCP-Server MUST das Tool `create_manual_record` bereitstellen, das eine manuelle Platte mit denselben Feldern und Pflichtfeldern wie die App anlegt (Pflicht: `artist`, `title`, `format`) und die neue Platte inklusive ihrer ID liefert. Ein Cover lässt sich über MCP nicht hochladen.

#### Scenario: Platte anlegen
- **WHEN** der Client `create_manual_record` mit Künstler, Titel und Format aufruft
- **THEN** existiert die Platte als manuelle Platte in der Sammlung und das Ergebnis enthält ihre negative ID

#### Scenario: Pflichtfeld fehlt
- **WHEN** der Titel fehlt
- **THEN** liefert das Tool einen Validierungsfehler und legt nichts an

### Requirement: Manuelle Platte per MCP prüfen
Der MCP-Server MUST das Tool `check_manual_record` (`id`) bereitstellen, das dieselben Kandidaten wie „Bei Discogs prüfen“ in der App liefert, jeweils mit der Angabe, ob der Release schon in der Sammlung ist. Das Tool MUST nichts verändern.

#### Scenario: Kandidaten abrufen
- **WHEN** der Client `check_manual_record` für eine manuelle Platte aufruft
- **THEN** enthält das Ergebnis die Discogs-Kandidaten mit Release-ID, Titel, Label, Katalognummer, Jahr und der Kennzeichnung „bereits in der Sammlung“

### Requirement: Manuelle Platte per MCP übernehmen
Der MCP-Server MUST das Tool `take_over_manual_record` (`id`, `release_id`, optional `mode`: `new_copy` (Standard) oder `merge`, bei `merge` optional `target_instance_id`) bereitstellen. Die Tool-Beschreibung MUST festhalten, dass es nur nach ausdrücklicher Bestätigung des Nutzers aufgerufen werden darf. Das Verhalten MUST der Übernahme in der App entsprechen.

#### Scenario: Übernahme per MCP
- **WHEN** der Client nach Bestätigung des Nutzers `take_over_manual_record` mit einer Release-ID aufruft
- **THEN** ist die Platte eine Discogs-Platte mit unveränderter Hör-Historie und das Ergebnis enthält die neue Exemplar-ID

#### Scenario: Zusammenführen ohne eindeutiges Ziel
- **WHEN** `mode: "merge"` ohne `target_instance_id` aufgerufen wird und der Release mehrfach in der Sammlung ist
- **THEN** liefert das Tool einen Fehler, der die möglichen Exemplar-IDs nennt, und verändert nichts

### Requirement: Want-to-Have per MCP
Der MCP-Server MUST die Tools `get_want_to_have`, `add_to_want_to_have` (`discogs_id`) und `remove_from_want_to_have` (`id`, die Listen-ID) bereitstellen und dafür die REST-Endpunkte `/api/want-to-have` nutzen. `get_want_to_have` MUST pro Eintrag Listen-ID, Discogs-ID, Titel, Künstler, Jahr, Format, Genres und `created_at` (UTC) liefern. Antwortet das Backend beim Vormerken mit 409 (bereits im Bestand oder vorgemerkt), MUST das Tool einen Fehler mit der verständlichen Meldung des Backends liefern. Die Tools MUST die Sammlung nicht verändern; ein eigenes Tool zum Übernehmen in den Bestand gibt es nicht (dafür `add_to_collection`).

#### Scenario: Liste lesen
- **WHEN** der Client `get_want_to_have` aufruft
- **THEN** enthält das Ergebnis die vorgemerkten Platten mit Listen-ID, Discogs-ID, Titel, Künstler und `created_at`

#### Scenario: Platte vormerken
- **WHEN** der Client `add_to_want_to_have` mit einer unbekannten Discogs-ID aufruft
- **THEN** meldet das Tool den neuen Eintrag mit Titel, Künstler und Listen-ID

#### Scenario: Duplikat
- **WHEN** der Client `add_to_want_to_have` für eine Platte aufruft, die schon im Bestand oder auf der Liste ist
- **THEN** liefert das Tool einen Fehler „Not added to Want-to-Have: …“ mit der Backend-Meldung und legt keinen Eintrag an

#### Scenario: Eintrag entfernen
- **WHEN** der Client `remove_from_want_to_have` mit einer vorhandenen Listen-ID aufruft
- **THEN** ist der Eintrag entfernt und die Sammlung unverändert

### Requirement: Bezugsquellen per MCP
Der MCP-Server MUST das Tool `get_want_to_have_sources` (`id`, die Listen-ID; optional `release_id`) bereitstellen und dafür `GET /api/want-to-have/{id}/sources` bzw. `…/sources/{release_id}/stats` nutzen. Ohne `release_id` MUST das Tool die Versionsliste mit Marktplatz-Kennzahlen (soweit geladen) und den Shop-Suchlinks liefern, mit `release_id` die Kennzahlen dieser Version. Die Tool-Beschreibung MUST darauf hinweisen, dass Kennzahlen nur für die ersten Versionen vorliegen und das Discogs-Limit schont. Backend-Fehler (404, 429, 400) MUST als verständliche Fehlermeldung des Tools erscheinen.

#### Scenario: Überblick
- **WHEN** der Client `get_want_to_have_sources` mit einer Listen-ID aufruft
- **THEN** enthält das Ergebnis die Versionen (vorgemerkte mit `is_wanted`) und die Shop-Links

#### Scenario: Kennzahlen einer Version
- **WHEN** der Client zusätzlich eine `release_id` aus der Versionsliste übergibt
- **THEN** liefert das Tool günstigsten Preis und Anzahl Angebote dieser Version

#### Scenario: Unbekannter Eintrag
- **WHEN** die Listen-ID unbekannt ist
- **THEN** liefert das Tool einen Fehler mit dem Backend-Status 404

### Requirement: Streamable-HTTP-Endpunkt im Backend

Das Backend MUST unter `/api/mcp` einen MCP-konformen Streamable-HTTP-Endpunkt ohne serverseitige Sessions (JSON-RPC über `POST`, optionale SSE-Antworten) bereitstellen. Der Endpunkt MUST ausschließlich mit einem gültigen persönlichen MCP-Token (`Authorization: Bearer <Token>`) nutzbar sein; fehlende oder ungültige Tokens MUST mit `401` abgelehnt werden. Die Route MUST über das bestehende Frontend-Nginx unter `/api` erreichbar sein und Streaming-Antworten ohne Pufferung durchlassen.

#### Scenario: MCP über URL verbinden

- **WHEN** ein MCP-Client sich mit `https://<domain>/api/mcp` und einem gültigen Bearer-Token verbindet
- **THEN** kann er einen vollständigen MCP-Handshake durchführen und Tools aufrufen, ohne lokales Binary

#### Scenario: Unauthentifizierter Aufruf

- **WHEN** `POST /api/mcp` ohne gültiges Token aufgerufen wird
- **THEN** antwortet das Backend mit `401` und führt kein Tool aus

#### Scenario: Streaming durch den Proxy

- **WHEN** ein Tool eine lange Antwort liefert, die der Server als SSE-Stream sendet
- **THEN** erreichen die Ereignisse den Client ungepuffert über `/api/mcp`

### Requirement: Tool-, Resource- und Prompt-Parität

Der HTTP-Endpunkt MUST alle über stdio verfügbaren registrierten Tools, Resources (`vinyl://…`) und Prompts anbieten und dieselben Parameter, JSON-Schemata, Ergebnisse und strukturierten Fehler liefern. Die Tool-Semantik MUST unabhängig vom Transport identisch sein; Änderungen an Tools MUST in beiden Transporten wirksam werden.

#### Scenario: Tool über HTTP

- **WHEN** ein Client `get_user_collection` über `/api/mcp` aufruft
- **THEN** erhält er dasselbe Ergebnisformat wie über das stdio-Binary

#### Scenario: Validierungsfehler über HTTP

- **WHEN** ein Client ein Tool mit ungültigen Parametern über `/api/mcp` aufruft
- **THEN** antwortet der Server mit demselben strukturierten JSON-RPC-Fehler wie über stdio

#### Scenario: Ressourcen und Prompts über HTTP

- **WHEN** ein Client die Ressource `vinyl://collection/summary` oder den Prompt `recommend_record` über `/api/mcp` anfragt
- **THEN** liefert der Server die gleichen Inhalte wie über stdio

### Requirement: Rate-Limiting und Schutz des MCP-Endpunkts

Der MCP-Endpunkt MUST pro Benutzer bzw. Token rate-limitiert sein; Überschreitungen MUST mit `429` beantwortet werden, ohne ein Tool auszuführen. Tool-Aufrufe MUST nicht durch das Standard-Request-Timeout abgebrochen werden, solange der MCP-Transport aktiv ist. Das Klartext-Token MUST nicht in Logs, Fehlermeldungen oder Tool-Antworten erscheinen. Blockierte Konten MUST über bestehende Tokens sofort abgewiesen werden.

#### Scenario: Rate-Limit überschritten

- **WHEN** ein Client das Rate-Limit für `/api/mcp` überschreitet
- **THEN** antwortet das Backend mit `429` und führt den angefragten Tool-Aufruf nicht aus

#### Scenario: Lange Tool-Ausführung

- **WHEN** ein Tool wie `sync_collection` länger als das Standard-Request-Timeout läuft
- **THEN** bricht das Backend die MCP-Anfrage nicht wegen des Standard-Timeouts ab

#### Scenario: Kein Token in Logs

- **WHEN** ein MCP-Aufruf protokolliert oder mit einem Fehler beantwortet wird
- **THEN** enthält weder das Log noch die Antwort das Klartext-Token

### Requirement: Pre-Auth-Rate-Limit pro Client-IP

Vor der Token-Authentifizierung MUST die Anzahl der `/api/mcp`-Versuche pro Client-IP begrenzt sein (`MCP_AUTH_RATE_LIMIT_PER_MINUTE`), damit ungültige oder fehlende Tokens keine unbegrenzten Token-Datenbankabfragen auslösen. Überschreitungen MUST mit `429` beantwortet werden, ohne die Token-Tabelle abzufragen.

#### Scenario: Viele ungültige Tokens von einer IP

- **WHEN** ein Client das Pre-Auth-Limit dieser IP mit ungültigen oder fehlenden Tokens überschreitet
- **THEN** antwortet das Backend mit `429`, ohne den Token-Lookup auszuführen
