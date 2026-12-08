# user-management Specification

## Purpose

Ermöglicht autorisierten Administratoren die Verwaltung von Benutzerkonten (Anlegen, Blockieren/Entsperren, Löschen, Passwort-Reset, Username- und Rollenwechsel) und stellt sicher, dass die öffentliche Selbst-Registrierung nur im Erststart möglich ist.

## Requirements

### Requirement: Erststart-Setup

Solange kein Benutzer existiert, MUST die Registrierung über `POST /api/users/register` erlaubt sein; der so angelegte erste Benutzer MUST die Admin-Rolle erhalten. Sobald mindestens ein Benutzer existiert, MUST die Registrierung mit `403` abgelehnt werden, sofern sie nicht explizit über `ALLOW_PUBLIC_REGISTRATION` freigeschaltet ist (nur Entwicklung/Tests; in Produktion aus). Ein öffentlicher Endpunkt `GET /api/users/setup-status` MUST melden, ob ein Erststart-Setup nötig ist.

#### Scenario: Erster Benutzer wird Admin
- **WHEN** bei leerer Benutzertabelle ein Benutzer über `register` angelegt wird
- **THEN** wird der Benutzer mit `is_admin = true` erstellt und `setup-status` meldet `needsSetup: false`

#### Scenario: Registrierung nach Erststart gesperrt
- **WHEN** bereits mindestens ein Benutzer existiert und `register` aufgerufen wird
- **THEN** antwortet das Backend mit `403` und legt keinen Benutzer an

### Requirement: Admin-Autorisierung

Alle Verwaltungs-Endpunkte (`GET/POST /api/users`, `PATCH /api/users/{id}`, Block/Unblock, Reset-Passwort, Löschen) MUST nur für Benutzer mit `is_admin = true` zugänglich sein. Nicht-Admins MUST mit `403` abgewiesen werden. Die Liste MUST niemals Passwörter oder Hashes ausliefern.

#### Scenario: Nicht-Admin wird abgewiesen
- **WHEN** ein angemeldeter Benutzer ohne Admin-Rolle die Benutzerliste abruft
- **THEN** antwortet das Backend mit `403`

#### Scenario: Admin erhält Benutzerliste
- **WHEN** ein Admin `GET /api/users` aufruft
- **THEN** erhält er alle Benutzer mit `id`, `username`, `is_admin`, `is_active` – ohne Passwortfelder

### Requirement: Benutzer anlegen

Ein Admin MUST neue Benutzer mit Username und Startpasswort anlegen können. Die bestehenden Validierungsregeln (Username ≥ 3 Zeichen, Passwort ≥ 8 Zeichen, eindeutiger Username) MUST gelten. Optional MUST die Rolle (`is_admin`) gesetzt werden können; neue Benutzer sind standardmäßig aktiv und Nicht-Admin.

#### Scenario: Benutzer anlegen
- **WHEN** ein Admin einen Benutzer mit gültigem Username und Passwort anlegt
- **THEN** antwortet das Backend mit `201`, der Benutzer ist aktiv und erscheint in der Liste

#### Scenario: Doppelter Username
- **WHEN** ein Admin einen bereits vergebenen Username anlegt
- **THEN** antwortet das Backend mit `409`

### Requirement: Blockieren und Entsperren

Ein Admin MUST einen Benutzer sperren (`is_active = false`) und wieder entsperren können. Ein gesperrter Benutzer MUST sich nicht anmelden können (`403` mit Sperrhinweis) und MUST bestehende Sessions verlieren, da jeder authentifizierte Request den Status prüft (`401`).

#### Scenario: Gesperrter Login
- **WHEN** sich ein gesperrter Benutzer anmelden will
- **THEN** antwortet das Backend mit `403` und es wird kein Token ausgegeben

#### Scenario: Session wird ungültig
- **WHEN** ein Benutzer nach dem Blockieren einen authentifizierten Request mit einem zuvor gültigen Token sendet
- **THEN** antwortet das Backend mit `401`

### Requirement: Passwort, Username und Rolle ändern

Ein Admin MUST das Passwort eines Benutzers ohne Angabe des alten Passworts zurücksetzen können. Ein Admin MUST den Username eines Benutzers ändern können (eindeutig, ≥ 3 Zeichen). Ein Admin MUST die Admin-Rolle setzen oder entziehen können.

#### Scenario: Passwort zurücksetzen
- **WHEN** ein Admin ein neues Passwort für einen Benutzer setzt
- **THEN** kann sich der Benutzer nur noch mit dem neuen Passwort anmelden

#### Scenario: Username ändern
- **WHEN** ein Admin den Username eines Benutzers auf einen freien, gültigen Wert ändert
- **THEN** wird der neue Username gespeichert; der alte ist danach frei

#### Scenario: Rolle ändern
- **WHEN** ein Admin die Admin-Rolle eines Benutzers setzt oder entzieht
- **THEN** ändert sich die Sichtbarkeit der Benutzerverwaltung für diesen Benutzer entsprechend

### Requirement: Benutzer endgültig löschen

Ein Admin MUST einen Benutzer nach Bestätigung durch Eingabe des exakten Usernames endgültig löschen können. Das Löschen MUST alle zugehörigen Daten entfernen (Sammlung, Hörsessions, Storage, Label-Photos, Wunschliste, AI-Connections, manuelle Records des Benutzers). Eine abweichende Bestätigung MUST mit `400` abgelehnt werden. Nicht-manuelle, von anderen geteilte `record_cache`-Einträge MUST erhalten bleiben.

#### Scenario: Löschen mit Bestätigung
- **WHEN** ein Admin einen Benutzer mit korrekt eingegebenem Username löscht
- **THEN** ist der Benutzer samt seiner Daten entfernt und die verbleibenden Benutzer unverändert

#### Scenario: Falsche Bestätigung
- **WHEN** die eingegebene Bestätigung nicht dem Username entspricht
- **THEN** antwortet das Backend mit `400` und löscht nichts

### Requirement: Schutzregeln

Ein Admin MUST sich weder selbst blockieren noch selbst löschen noch sich selbst die Admin-Rolle entziehen können. Der letzte verbleibende aktive Admin MUST weder blockiert noch gelöscht noch degradiert werden können; die Versuche MUST mit `409` abgelehnt werden.

#### Scenario: Selbst blockieren
- **WHEN** ein Admin versucht, sein eigenes Konto zu blockieren
- **THEN** antwortet das Backend mit `409` und der Status bleibt unverändert

#### Scenario: Letzten Admin entfernen
- **WHEN** ein Admin versucht, den letzten aktiven Admin zu löschen oder zu degradieren
- **THEN** antwortet das Backend mit `409`
