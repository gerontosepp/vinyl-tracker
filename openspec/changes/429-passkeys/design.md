# Design: Passkeys (WebAuthn) (#429)

## Ziele

- Bequemer, phishing-resistenter Login ohne Fremdanbieter.
- Passwort bleibt als Rückfallweg; keine Aussperrung durch Passkey-Verlust.
- Alle WebAuthn-Zeremonien werden serverseitig validiert (Challenge, Origin, RP-ID, Signatur, User-Handle, Zähler).

## Entscheidungen (mit Nutzer abgestimmt)

1. **Entdeckbare Passkeys (usernameless)**: `start_discoverable_authentication` liefert `allowCredentials = []`; beim Registrieren wird `residentKey: required` + `requireResidentKey: true` erzwungen.
2. **Primäre Anmeldung**: Passkey ersetzt die Passworteingabe, ist aber kein zweiter Faktor neben dem Passwort.
3. **Reauth per Passwort**: Hinzufügen und Entfernen von Passkeys verlangen das aktuelle Passwort.

## Backend

- **Bibliothek**: `webauthn-rs` 0.6.3 ohne `attestation`, mit Feature `conditional-ui` (liefert die Discoverable-Ceremony-Typen). `webauthn-rs-proto` für `ResidentKeyRequirement`.
- **Konfiguration**: `WEBAUTHN_RP_ID` (Default `localhost`), `WEBAUTHN_RP_ORIGIN` (kommagetrennt, erster Eintrag primär; Default `https://localhost:5173`), `WEBAUTHN_RP_NAME` (Default `Vinyl Tracker`). `Config::validate` prüft den Aufbau per `build_webauthn`, `AppState` hält die fertige `Webauthn`-Instanz.
- **Datenmodell** (Migration 20):
  - `app_user.webauthn_user_id UUID NOT NULL DEFAULT gen_random_uuid()` mit Unique-Constraint; Backfill für bestehende Benutzer. Der Handle ist zufällig und enthält keine personenbezogenen Daten.
  - `webauthn_credential` (`id`, `user_id` FK ON DELETE CASCADE, `credential_id BYTEA UNIQUE`, `passkey JSONB`, `name`, `created_at`, `last_used_at`).
- **Challenge-Speicher**: `PasskeyChallengeStore` (Moka-Cache, max. 10.000 Einträge, TTL 300 s). Die Challenge-ID ist eine zufällige UUID; der Zustand (`PasskeyRegistration`/`DiscoverableAuthentication`) bleibt ausschließlich serverseitig und wird beim Abschluss einmalig entnommen. Die ID wird erst nach der Ceremony nicht mehr akzeptiert.
- **Registrierung**: `POST /api/users/passkeys/register/start` (auth + Passwort) erzeugt Challenge mit `excludeCredentials` aller eigenen Passkeys und erzwingt residente Credentials; max. 20 Passkeys pro Konto. `POST .../finish` validiert die Attestation, prüft die User-Bindung der Challenge, speichert den Passkey und lehnt doppelte Credential-IDs mit `409` ab. Name optional (Default „Passkey", max. 100 Zeichen).
- **Login**: `POST /api/users/passkeys/login/start` (öffentlich, rate-limited) erzeugt eine discoverable Challenge. `POST .../finish` identifiziert Benutzer-Handle und Credential-ID aus der Assertion, lädt nur den passenden Passkey, verifiziert Signatur/Challenge/Origin, prüft `is_active` erst nach erfolgreicher Verifikation (403 mit Sperrhinweis), aktualisiert Zähler/Backup-Flags und `last_used_at` und stellt wie der Passwort-Login JWT + HttpOnly-Cookie aus.
- **Verwaltung**: `GET /api/users/passkeys` (nur Metadaten), `DELETE /api/users/passkeys/{id}` (Passwort-Bestätigung), `DELETE /api/users/{id}/passkeys` (nur Admin, nicht für das eigene Konto). Fehler bei der Reauth liefern `400` statt `401`, damit der Frontend-Interceptor die laufende Session nicht verwirft.
- **Rate-Limit**: Start/Finish von Login und Registrierung liegen auf dem bestehenden auth-rate-limited Subrouter pro Client-IP.

## Frontend

- **`WebAuthnService`**: dünner Angular-Wrapper um `@simplewebauthn/browser` (`isSupported`, `authenticate`, `register`), damit Tests einen Stub injizieren können.
- **`AuthService.loginWithPasskey`**: startet Challenge → `navigator.credentials`-Aufruf via Service → `finish` → Token speichern, User setzen, optionaler Discogs-Sync.
- **LoginComponent**: Passkey-Button unterhalb des Formulars, nur wenn `isSupported()`; Fehlerabbildung (Abbruch → „cancelled", 403 → Backend-Detail, 429 → Rate-Limit, sonst generisch).
- **`PasskeySettingsComponent`**: Karte in den Einstellungen mit Liste, Hinzufügen-Formular (Name, Passwort) und Entfernen mit Inline-Passwortbestätigung; Datumsformat über `Intl.DateTimeFormat` in der aktiven Sprache.
- **Benutzerverwaltung**: Aktion „Passkeys zurücksetzen" nur bei fremden Konten; Toast mit Anzahl oder Hinweis „keine Passkeys".

## Sicherheit & Datenschutz

- Passkey enthält nur öffentlichen Schlüssel und Zähler; Secrets (Private Key) verlassen das Gerät nie.
- Challenge einmalig, 5 Minuten gültig, im Server-RAM; User-Handle zufällig (UUIDv4).
- Keine User-Enumeration in Login-Fehlern (`401 Passkey login failed` ohne Detail); blockierte Konten erhalten den Sperrhinweis erst nach gültiger Assertion.
- Reauth per Passwort für Hinzufügen/Entfernen; Admin-Reset nur für fremde Konten.
- WebAuthn benötigt Secure Context: lokal `https://localhost:5173`, Produktion eine HTTPS-Domain ohne IP-Literal (RP-ID muss zur Domain passen).

## Alternativen

- **OAuth/OIDC (Google/Apple)**: externe Abhängigkeit, Developer-Programm-Kosten, Account-Linking-Aufwand; als separates Ticket abgelehnt.
- **Passkey als Zweitfaktor neben Passwort**: aufwändigere Login-Ceremony, später zusammen mit TOTP-2FA.
- **Passkeys per MCP**: nicht nötig, MCP nutzt Benutzername/Passwort bzw. später PAT.

## Nachteile & Risiken

- Einrichtung erfordert korrekte `WEBAUTHN_RP_ID`/`WEBAUTHN_RP_ORIGIN` in Produktion; falsche Werte lassen nur die Passkey-Registrierung scheitern (klarer Fehler, App bleibt per Passwort nutzbar).
- Challenge-Zustand ist instanzgebunden (RAM); bei mehreren Backend-Instanzen bräuchte es einen gemeinsamen Store (aktuell Einzelinstanz).
- Passkey-Verlust ist unkritisch, da das Passwort-Login erhalten bleibt; Admin-Reset dient der Bereinigung verwaister Passkeys.
