# Tasks

## 1. Datenmodell & Konfiguration

- [x] 1.1 Migration `20_add_passkeys.sql`: `app_user.webauthn_user_id UUID NOT NULL DEFAULT gen_random_uuid()` (Unique, Backfill) und Tabelle `webauthn_credential` (`user_id` FK ON DELETE CASCADE, `credential_id` UNIQUE, `passkey JSONB`, `name`, `created_at`, `last_used_at`).
- [x] 1.2 `AppUser` und `app_user_columns!` um `webauthn_user_id` erweitern; Migrationstests für neue Spalten, Backfill und Cascade.
- [x] 1.3 Konfiguration `WEBAUTHN_RP_ID`, `WEBAUTHN_RP_ORIGIN` (kommagetrennt), `WEBAUTHN_RP_NAME` inkl. Validierung und `Webauthn`-Instanz in `AppState`.

## 2. Backend

- [x] 2.1 `webauthn-rs` (ohne Attestation, Feature `conditional-ui`) und `webauthn-rs-proto` einbinden; dev `webauthn-authenticator-rs` (`softpasskey`).
- [x] 2.2 `PasskeyChallengeStore` (Moka, einmalig, TTL 5 min) und `PasskeyService` für Registrierung (residentKey required, `excludeCredentials`, max. 20, Namensvalidierung) implementieren.
- [x] 2.3 Usernameless Login: `start_discoverable_authentication` mit leerer `allowCredentials`; `finish` identifiziert User-Handle/Credential, prüft Aktivstatus nach Verifikation, aktualisiert Zähler/Backup-Flags/`last_used_at` und gibt JWT + Cookie aus.
- [x] 2.4 Verwaltung: Liste, Löschen mit Passwort-Bestätigung (`400` bei falschem Passwort), Admin-Reset (`DELETE /api/users/{id}/passkeys`, nicht fürs eigene Konto).
- [x] 2.5 Routen unter `/api/users/passkeys/...` registrieren; Ceremonies unter das Auth-Rate-Limit legen.
- [x] 2.6 Integrationstests (`backend/tests/passkey_tests.rs`) für Roundtrip, Challenge-Einmaligkeit/Bindung, Namensvalidierung, Auth-Pflicht, Löschen mit Reauth, blockierten Login, Admin-Reset; `cargo test` grün.

## 3. Frontend

- [x] 3.1 `@simplewebauthn/browser` einbinden und `WebAuthnService`-Wrapper (`isSupported`, `authenticate`, `register`) anlegen.
- [x] 3.2 `AuthService.loginWithPasskey` und Passkey-Button im Login (nur bei Unterstützung) inkl. Fehlermeldungen; Komponententests.
- [x] 3.3 `PasskeySettingsComponent` (Liste, Hinzufügen mit Passwort, Entfernen mit Passwort-Bestätigung, Browser-Hinweis) in den Einstellungen einbinden; Tests.
- [x] 3.4 Benutzerverwaltung um „Passkeys zurücksetzen" für fremde Konten erweitern; Tests.
- [x] 3.5 i18n-Keys de/en; `npm run lint`, `npm test`, `npm run build` grün.

## 4. Dokumentation & Abschluss

- [x] 4.1 ADR-0028 „Passkeys (WebAuthn) für passwortlosen Login" anlegen, in `docs/adr/README.md` und `docs/arc42.md` verlinken, Persistenz-/Sicherheitsabschnitt ergänzen.
- [x] 4.2 README, `.env.example`, `docs/DEPLOYMENT.md` um WebAuthn-Konfiguration und Feature-Beschreibung erweitern.
- [x] 4.3 `docs/Help.md` + `docs/Help.en.md` um Passkey-Abschnitt/Erwähnung in den Einstellungen ergänzen; Help-Daten synchronisieren.
- [x] 4.4 `docs/Release-Info.md` unter `## Unreleased` ergänzen und Release-Info-Daten synchronisieren.
- [x] 4.5 Lokalen OrbStack-Stack aktualisieren (Backend-Rebuild, Frontend-Restart) und verifizieren.
