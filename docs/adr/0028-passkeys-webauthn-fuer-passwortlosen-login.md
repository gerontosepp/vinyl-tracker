# ADR-0028: Passkeys (WebAuthn) für passwortlosen Login

* **Status:** Accepted
* **Datum:** 2026-12-19
* **Beteiligte:** Entwickler / Betreiber
* **Kontextbezug:** [GitHub Issue #429](https://github.com/gerontosepp/vinyl-tracker/issues/429)

---

## Kontext & Problemstellung

Die Anmeldung erfolgt bislang ausschließlich mit Benutzername und Passwort. Passwörter sind anfällig für Phishing und Wiederverwendung und auf Mobilgeräten umständlich. Gewünscht ist ein bequemer, sicherer Login, der ohne externe Anbieter (Google/Apple) und ohne E-Mail-Infrastruktur auskommt.

Rahmenbedingungen:
- Self-hosted, in der Regel eine Backend-Instanz; lokale Entwicklung über `https://localhost:5173`, Produktion über eine HTTPS-Domain hinter Reverse Proxy.
- Benutzerkonten sind einfach (kein E-Mail-Feld, kein SMTP); das Passwort-Login muss als Rückfallweg erhalten bleiben.
- MCP-Clients authentifizieren sich per Benutzername/Passwort bzw. Token und sollen unverändert weiterfunktionieren.

## Entscheidungstreiber

* Sicherheit (Phishing-Resistenz, keine Geheimnisse auf dem Server außer öffentlichen Schlüsseln)
* Benutzerfreundlichkeit (Face ID / Touch ID / Windows Hello / Sicherheitsschlüssel)
* Datensouveränität und Betriebsaufwand (keine Drittanbieter-Konten, keine Zusatzkosten)
* Kompatibilität mit bestehendem Passwort-Login und MCP

## Betrachtete Optionen

* **Option 1: TOTP-2FA** – zweiter Faktor, ersetzt das Passwort nicht; eigenes Ticket.
* **Option 2: OAuth/OIDC (Google/Apple)** – Fremdanbieter, Account-Linking, Apple-Developer-Programm und Client-Secret-Rotation; als eigenes Ticket abgelehnt.
* **Option 3: Passkeys (WebAuthn)** – Gerätegebundene oder synchronisierte Credentials, WebAuthn-Standard, keine Fremdkonten.
* **Option 4: Passkeys nur als zweiter Faktor** – geringerer Komfortgewinn, komplexere Kombination mit Passwort.

## Entscheidung

Umsetzung von **Option 3** mit der Rust-Bibliothek `webauthn-rs` 0.6.3 (ohne Attestation, Feature `conditional-ui`), Frontend mit `@simplewebauthn/browser` hinter einem eigenen `WebAuthnService`-Wrapper.

Mit dem Nutzer abgestimmt:
1. **Entdeckbare Passkeys** (`residentKey: required`): Der Login-Screen bietet „Sign in with passkey" ohne Username-Eingabe an; das Backend stellt die Login-Challenge mit leerer `allowCredentials` aus. Die Registrierung erzwingt residente Credentials und schließt bestehende Passkeys aus.
2. **Primäre Anmeldung**: Der Passkey ersetzt die Passworteingabe; das Passwort bleibt als Fallback bestehen. Kein Passkey als Zweitfaktor neben dem Passwort.
3. **Reauth**: Hinzufügen und Entfernen von Passkeys in den Einstellungen verlangen eine erneute Passwort-Bestätigung. Ein Fehlschlag liefert `400`, damit der Frontend-Interceptor die Session nicht verwirft.

Technische Festlegungen:
- `app_user.webauthn_user_id UUID` (Default `gen_random_uuid()`): zufälliger, unveränderlicher WebAuthn-User-Handle ohne personenbezogene Daten.
- `webauthn_credential` speichert Credential-ID, serialisierten `Passkey` (öffentlicher Schlüssel, Zähler, Backup-Flags) als JSONB, Namen und Zeitstempel; ON DELETE CASCADE.
- Challenge-Zustand (`PasskeyRegistration` / `DiscoverableAuthentication`) bleibt serverseitig in einem Moka-Speicher (TTL 5 Minuten, max. 10.000 Einträge) und wird beim Abschluss einmalig entnommen.
- Der blockierte Kontostatus wird erst nach gültiger Assertion geprüft (`403`), Passkey-Fehler liefern generisch `401`.
- Admin-Reset (`DELETE /api/users/{id}/passkeys`) dient dem Bereinigen verwaister Passkeys und ist für das eigene Konto gesperrt, um die Reauth-Anforderung nicht zu umgehen.
- Konfiguration über `WEBAUTHN_RP_ID`, `WEBAUTHN_RP_ORIGIN` (kommagetrennt, erster Eintrag primär) und `WEBAUTHN_RP_NAME`.

## Konsequenzen

### Positive Effekte
* Bequemer, phishing-resistenter Login auf allen Plattformen ohne externe Abhängigkeiten oder Kosten.
* Private Schlüssel verlassen das Gerät nie; der Server speichert nur öffentliche Schlüssel.
* Passwort-Login, MCP und bestehende Konten bleiben unverändert nutzbar; kein Sperrrisiko bei Passkey-Verlust.
* Klare, testbare Zeremonien inkl. Software-Authenticator-Integrationstests; neue Abhängigkeit ohne C-Compiler (passt zu den Multi-Arch-Builds).

### Nachteile & Risiken
* Produktion benötigt korrekt gesetzte `WEBAUTHN_RP_ID`/`WEBAUTHN_RP_ORIGIN` (HTTPS-Domain, kein IP-Literal). Fehlkonfiguration lässt nur die Passkey-Nutzung scheitern; die App bleibt per Passwort nutzbar.
* Der Challenge-Speicher ist prozessgebunden; mehrere Backend-Instanzen bräuchten einen gemeinsamen Store (aktuell Einzelinstanz).
* `webauthn-rs` steht unter MPL-2.0 (mit dem Projekt vereinbar).
