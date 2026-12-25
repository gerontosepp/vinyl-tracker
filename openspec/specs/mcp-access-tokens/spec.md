# mcp-access-tokens Specification

## Purpose

Ermöglicht angemeldeten Benutzern, persönliche, widerrufbare Bearer-Tokens für den Zugriff auf den eingebetteten MCP-Endpunkt zu verwalten, ohne Passwort oder Sitzungstoken in MCP-Clients zu hinterlegen.

## Requirements

### Requirement: Token anlegen mit einmaliger Anzeige

Ein angemeldeter Benutzer MUST über `POST /api/users/me/mcp-tokens` mit einem Namen (getrimmt, 1–100 Zeichen) ein neues persönliches MCP-Token anlegen können. Die Antwort MUST das Token im Klartext genau einmal enthalten; der Server MUST nur einen Hash (SHA-256) und ein kurzes Anzeige-Präfix speichern. Pro Benutzer MUST die Anzahl aktiver Tokens auf 10 begrenzt sein; ein weiteres Anlegen MUST mit `409` abgelehnt werden. Das Klartext-Token MUST weder in Logs noch in späteren Antworten erscheinen.

#### Scenario: Token anlegen

- **WHEN** ein angemeldeter Benutzer `POST /api/users/me/mcp-tokens` mit `{ "name": "Claude Desktop" }` aufruft
- **THEN** antwortet das Backend mit `201` und liefert `id`, `name`, `prefix`, `createdAt` sowie das Klartext-Token einmalig zurück

#### Scenario: Leerer oder zu langer Name

- **WHEN** der Name leer oder nach Trimmen länger als 100 Zeichen ist
- **THEN** antwortet das Backend mit `400` und legt kein Token an

#### Scenario: Limit erreicht

- **WHEN** der Benutzer bereits 10 Tokens besitzt und ein weiteres anlegt
- **THEN** antwortet das Backend mit `409` und legt kein Token an

### Requirement: Tokens auflisten und widerrufen

Ein angemeldeter Benutzer MUST seine MCP-Tokens unter `GET /api/users/me/mcp-tokens` mit `id`, `name`, `prefix`, `createdAt` und `lastUsedAt` (ohne Token, Hash oder Klartext) auflisten können. Ein Token MUST über `DELETE /api/users/me/mcp-tokens/{id}` sofort widerrufbar sein (`204`); fremde oder unbekannte IDs MUST mit `404` abgelehnt werden. Nach Widerruf MUST die Verwendung des Tokens sofort mit `401` scheitern.

#### Scenario: Eigene Tokens auflisten

- **WHEN** ein Benutzer `GET /api/users/me/mcp-tokens` aufruft
- **THEN** erhält er seine Tokens mit Metadaten, aber ohne Token-Wert oder Hash

#### Scenario: Widerruf wirkt sofort

- **WHEN** ein Benutzer ein Token widerruft und anschließend `POST /api/mcp` mit diesem Token aufruft
- **THEN** antwortet das Backend mit `401`

#### Scenario: Fremdes Token widerrufen

- **WHEN** ein Benutzer `DELETE /api/users/me/mcp-tokens/{id}` für ein Token eines anderen Kontos aufruft
- **THEN** antwortet das Backend mit `404` und lässt das Token bestehen

### Requirement: Token-Widerruf bei Passwort-Reset

Ein erfolgreicher Passwort-Reset – sowohl die Selbstbedienung über `POST /api/users/reset-password` als auch der Admin-Reset über `POST /api/users/{id}/reset-password` – MUST alle bestehenden MCP-Tokens des betroffenen Benutzers widerrufen. Alte Tokens MUST danach mit `401` abgelehnt werden. Ein reiner Logout widerruft Tokens nicht, da Tokens unabhängig von Sitzungen sind.

#### Scenario: Selbstbedienungs-Reset widerruft Tokens

- **WHEN** ein Benutzer sein Passwort über `POST /api/users/reset-password` zurücksetzt und danach ein zuvor angelegtes MCP-Token gegen `/api/mcp` verwendet
- **THEN** antwortet das Backend mit `401` und das Token ist aus der Token-Liste entfernt

#### Scenario: Admin-Reset widerruft Tokens

- **WHEN** ein Admin das Passwort eines Benutzers über `POST /api/users/{id}/reset-password` zurücksetzt
- **THEN** sind alle MCP-Tokens dieses Benutzers widerrufen und deren Verwendung liefert `401`

### Requirement: Authentifizierung und Kontobindung

Ein MCP-Token MUST als `Authorization: Bearer <Token>` gegen `/api/mcp` authentifizieren und den Zugriff auf die Daten des zugehörigen Benutzers beschränken. Fehlende, ungültige oder widerrufene Tokens MUST mit `401` abgelehnt werden. Ein blockiertes oder gelöschtes Konto MUST mit seinem Token sofort abgewiesen werden (`401` bei Blockierung), auch wenn das Token nicht widerrufen wurde. Tokens dürfen keine Admin-Rechte übernehmen, sofern der Benutzer nicht Admin ist.

#### Scenario: Zugriff nur auf eigene Daten

- **WHEN** zwei Benutzer jeweils ein Token besitzen und mit ihrem Token `get_user_collection` aufrufen
- **THEN** erhält jeder ausschließlich seine eigene Sammlung

#### Scenario: Blockiertes Konto

- **WHEN** ein Admin den Benutzer blockiert und dieser sein bestehendes MCP-Token gegen `/api/mcp` verwendet
- **THEN** antwortet das Backend mit `401`

#### Scenario: Token ohne Bearer-Header

- **WHEN** `/api/mcp` ohne `Authorization`-Header oder mit ungültigem Token aufgerufen wird
- **THEN** antwortet das Backend mit `401` und öffnet keine MCP-Sitzung

### Requirement: Einstellungen für den MCP-Zugriff

Die Einstellungen MUST eine Sektion „MCP-Zugriff“ mit Token-Liste, Formular zum Anlegen (Name), Einmal-Anzeige des Klartext-Tokens mit Kopierfunktion sowie Widerruf (mit Bestätigung) enthalten. Die Sektion MUST die Endpunkt-URL (`/api/mcp`, absolut zur aktuellen Origin) und ein Konfigurationsbeispiel für den Bearer-Header anzeigen. Alle Texte MUST auf Deutsch und Englisch vorliegen. Die Einstellungen MUST den Token-Wert nach dem Schließen der Einmal-Anzeige nicht erneut anzeigen.

#### Scenario: Token in der Oberfläche anlegen

- **WHEN** der Nutzer in den Einstellungen ein Token anlegt
- **THEN** erscheint das Klartext-Token einmalig mit Kopierfunktion und das Token steht danach ohne Klartext in der Liste

#### Scenario: Token widerrufen

- **WHEN** der Nutzer in der Liste ein Token widerruft und die Bestätigung akzeptiert
- **THEN** verschwindet es aus der Liste und ist nicht mehr für den MCP-Zugriff gültig

#### Scenario: Hilfe auf Englisch

- **WHEN** die Sprache auf Englisch gestellt ist
- **THEN** sind alle Texte der Sektion und deren Fehlermeldungen auf Englisch
