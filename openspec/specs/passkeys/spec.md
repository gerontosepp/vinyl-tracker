# passkeys Specification

## Purpose

Ermöglicht angemeldeten Benutzern, entdeckbare Passkeys (WebAuthn/FIDO2) zu registrieren und sich damit ohne Passwort anzumelden. Das Passwort-Login bleibt als Rückfallweg erhalten; Hinzufügen und Entfernen verlangen eine Passwort-Bestätigung.

## Requirements

### Requirement: Passkey registrieren

Ein angemeldeter Benutzer MUST nach Bestätigung seines aktuellen Passworts einen Passkey anlegen können. Die Registrierungsoptionen MUST eine entdeckbare (residente) Credential verlangen und bestehende Passkeys des Benutzers ausschließen. Der Passkey MUST serverseitig validiert und mit Name (Default „Passkey", max. 100 Zeichen) gespeichert werden; doppelte Credential-IDs MUST mit `409` abgelehnt werden. Pro Konto MUST die Anzahl auf 20 begrenzt sein.

#### Scenario: Registrierung mit Passwort-Bestätigung
- **WHEN** ein angemeldeter Benutzer `POST /api/users/passkeys/register/start` mit korrektem Passwort aufruft und die Ceremony über `POST /api/users/passkeys/register/finish` abschließt
- **THEN** wird der Passkey gespeichert und `GET /api/users/passkeys` listet ihn mit `id`, `name`, `createdAt` (ohne Schlüsselmaterial)

#### Scenario: Falsches Passwort
- **WHEN** das eingegebene Passwort beim Start falsch ist
- **THEN** antwortet das Backend mit `400` und die bestehende Session bleibt gültig

#### Scenario: Challenge ist einmalig und benutzergebunden
- **WHEN** ein anderer Benutzer oder ein erneuter Finishing-Aufruf dieselbe Challenge-ID verwendet
- **THEN** antwortet das Backend mit `401` bzw. `400`

### Requirement: Usernameless Passkey-Login

Der Login MUST per entdeckbarem Passkey ohne vorherige Username-Eingabe möglich sein. Die Login-Challenge MUST keine `allowCredentials` vorbelegen. Nach erfolgreicher Assertion MUST das Backend ein reguläres Session-Token samt HttpOnly-Cookie ausgeben, das dieselben authentifizierten Endpunkte wie ein Passwort-Login nutzt. Blockierte Konten MUST nach gültiger Assertion mit `403` abgewiesen werden.

#### Scenario: Erfolgreicher Passkey-Login
- **WHEN** ein Benutzer `POST /api/users/passkeys/login/start` aufruft und eine gültige Assertion an `POST /api/users/passkeys/login/finish` sendet
- **THEN** erhält er `200` mit `UserResponseDto`, Token und `Set-Cookie`; `GET /api/users/me` mit dem Token funktioniert

#### Scenario: Replay einer Login-Challenge
- **WHEN** dieselbe Login-Antwort ein zweites Mal an `login/finish` gesendet wird
- **THEN** antwortet das Backend mit `401`

#### Scenario: Gesperrtes Konto
- **WHEN** ein blockierter Benutzer eine gültige Passkey-Assertion sendet
- **THEN** antwortet das Backend mit `403` (Kontodeaktiviert) und setzt kein Cookie

### Requirement: Passkey entfernen und Admin-Reset

Ein Benutzer MUST einen eigenen Passkey nach Bestätigung seines Passworts entfernen können; ein falsches Passwort MUST mit `400` abgelehnt werden. Ein Admin MUST die Passkeys eines anderen Benutzers ohne Passwort zurücksetzen können; Nicht-Admins MUST `403` erhalten, und das eigene Konto MUST der Admin-Route verweigert werden (`400`).

#### Scenario: Eigenen Passkey entfernen
- **WHEN** ein Benutzer `DELETE /api/users/passkeys/{id}` mit korrektem Passwort aufruft
- **THEN** antwortet das Backend mit `204` und der Passkey kann nicht mehr zum Login verwendet werden

#### Scenario: Admin setzt Passkeys zurück
- **WHEN** ein Admin `DELETE /api/users/{id}/passkeys` für einen anderen Benutzer aufruft
- **THEN** antwortet das Backend mit `200` und `{ "removed": n }`; die Passkeys des Benutzers sind gelöscht

### Requirement: Oberfläche und Übersetzungen

Der Login-Screen MUST einen Passkey-Button anzeigen, wenn der Browser WebAuthn unterstützt. Die Einstellungen MUST eine Passkey-Karte mit Liste, Hinzufügen (Name + Passwort) und Entfernen (Passwort-Bestätigung) enthalten; die Benutzerverwaltung MUST die Admin-Aktion „Passkeys zurücksetzen" für fremde Konten anbieten. Alle Texte MUST auf Deutsch und Englisch vorliegen.

#### Scenario: Browser ohne WebAuthn
- **WHEN** der Browser WebAuthn nicht unterstützt
- **THEN** wird im Login kein Passkey-Button und in den Einstellungen ein Hinweis statt des Formulars angezeigt
