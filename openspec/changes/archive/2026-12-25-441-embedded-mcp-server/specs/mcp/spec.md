# Spec Delta

## MODIFIED Requirements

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

## ADDED Requirements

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
