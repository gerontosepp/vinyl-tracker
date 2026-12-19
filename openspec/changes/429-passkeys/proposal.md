# Proposal: Passkeys (WebAuthn) als Login-Option (#429)

## Why

Die Anmeldung erfolgt heute ausschließlich mit Username und Passwort. Passwörter sind phishbar, werden wiederverwendet und sind auf Mobilgeräten unpraktisch. Passkeys (WebAuthn/FIDO2) bieten eine bequeme, phishing-resistente Anmeldung über Face ID, Touch ID, Windows Hello oder Sicherheitsschlüssel – ohne Fremdanbieter wie Google oder Apple und ohne zusätzliche Konten.

## What Changes

- **Entdeckbare Passkeys (usernameless)**: Der Login-Screen bietet „Sign in with passkey" (sofern der Browser WebAuthn unterstützt). Der Browser wählt einen zur Domain passenden Passkey; das Backend stellt den Challenge ohne `allowCredentials` aus.
- **Registrierung in den Einstellungen**: Angemeldete Benutzer können in der neuen Karte **Passkeys** mehrere Passkeys (Name z. B. „MacBook") registrieren. Hinzufügen verlangt eine erneute **Passwort-Bestätigung**.
- **Entfernen mit Reauth**: Das Entfernen eines Passkeys verlangt ebenfalls die Eingabe des aktuellen Passworts. Der letzte Passkey ist entfernbar, weil das Passwort-Login als Rückfallweg bestehen bleibt.
- **Admin-Reset**: Admins können in der Benutzerverwaltung die Passkeys eines anderen Benutzers zurücksetzen (z. B. bei verlorenem Gerät). Für das eigene Konto ist dieser Weg gesperrt (Schutz der Reauth-Anforderung).
- **Datenmodell & Sicherheit**: Pro Benutzer eine unveränderliche zufällige WebAuthn-User-Handle (`app_user.webauthn_user_id`), Passkeys in `webauthn_credential` (Passkey inkl. öffentlichem Schlüssel und Zähler, JSONB). Challenge-Zustände liegen nur serverseitig im Speicher (einmalig, 5 Minuten TTL). Zähler/Backup-Flags werden nach jedem Login aktualisiert; blockierte Benutzer werden auch nach erfolgreicher Assertion abgewiesen.
- **Kein Bruch bestehender Logins**: Username/Passwort-Login, MCP-Login und alle bestehenden Endpunkte bleiben unverändert.

## Capabilities

### New Capabilities

- `passkeys`: Registrierung, Verwaltung, usernameless Login per WebAuthn-Passkey, Admin-Reset und Schutzregeln.

## Impact

- **Backend:** Migration `20_add_passkeys.sql` (`app_user.webauthn_user_id`, Tabelle `webauthn_credential`); `AppUser`-Modell/-Spaltenliste; neue Konfiguration `WEBAUTHN_RP_ID`, `WEBAUTHN_RP_ORIGIN`, `WEBAUTHN_RP_NAME`; `PasskeyService`, `PasskeyChallengeStore`, `Webauthn` in `AppState`; neue Routen unter `/api/users/passkeys/...` und `DELETE /api/users/{id}/passkeys`; Rate-Limiting der Ceremonies; neue Abhängigkeiten `webauthn-rs` (+ `webauthn-rs-proto`, dev `webauthn-authenticator-rs`).
- **Frontend:** `@simplewebauthn/browser` + `WebAuthnService`; Passkey-Button im Login; neue `PasskeySettingsComponent` in den Einstellungen; „Passkeys zurücksetzen" in der Benutzerverwaltung; i18n de/en.
- **Dokumentation:** ADR-0028, README, `.env.example`, `docs/DEPLOYMENT.md`, `docs/Help.md`/`Help.en.md`, `docs/arc42.md`, `docs/Release-Info.md`, Delta-Spec.
- **Nicht im Umfang:** Passkey als Zweitfaktor neben dem Passwort (TOTP-2FA ist separates Ticket), OAuth/OIDC-Login (Google/Apple, separates Ticket), passwortlose Neuanlage/Erststart-Registrierung per Passkey, MCP-Änderungen.
