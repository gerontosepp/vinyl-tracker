# Tasks

## 1. Datenmodell & Migration

- [x] 1.1 Migration `19_add_user_admin_and_active.sql` anlegen: `app_user.is_admin BOOLEAN NOT NULL DEFAULT FALSE`, `app_user.is_active BOOLEAN NOT NULL DEFAULT TRUE`, Admin-Backfill für den ältesten Benutzer (`MIN(id)`), und `ON DELETE CASCADE` auf `fk_collection_item_user` und `fk_listen_event_user` (Constraints per `DROP`/`ADD`). Migrationstest verifizieren.
- [x] 1.2 `AppUser` (`backend/src/models/user.rs`) um `is_admin`, `is_active` erweitern und **alle** expliziten SELECT/INSERT/RETURNING-Statements anpassen (`user_service.rs`, `auth/middleware.rs`, Test-Fixtures). `cargo check` grün.

## 2. Auth & Guards

- [x] 2.1 `CurrentUser`-Extractor: inaktive Konten mit `401` abweisen; `is_active` aus dem geladenen `AppUser` prüfen.
- [x] 2.2 `AdminUser`-Extractor (Wrapper um `CurrentUser`, `403` bei fehlender Admin-Rolle) implementieren; Unit-/Routentest für Admin vs. Nicht-Admin.
- [x] 2.3 `login` lehnt inaktive Konten mit `403` und klarer Meldung ab; Integrationstest.

## 3. Erststart-Setup

- [x] 3.1 `register` hinter ein Erststart-Gate legen (`COUNT(*) > 0 → 403`); erster Benutzer erhält `is_admin = true`. Integrationstests für Erststart und gesperrte Registrierung.
- [x] 3.2 Öffentlichen `GET /api/users/setup-status` (`{ needsSetup }`) implementieren; Test für leere und befüllte Tabelle.

## 4. Admin-CRUD & Schutzregeln

- [x] 4.1 DTO `UserAdminDto` (`id, username, is_admin, is_active`, kein Passwort) und Request-DTOs in `vinyl-api-types` ergänzen.
- [x] 4.2 `GET /api/users` (Liste) mit `AdminUser`-Guard; Test: nie Passwortfelder.
- [x] 4.3 `POST /api/users` (Anlegen, Validierung wie `register`, optional `is_admin`), `409` bei Duplikat; Tests.
- [x] 4.4 `PATCH /api/users/{id}` (Username und/oder Rolle), Validierung/`409`; Tests.
- [x] 4.5 `POST /api/users/{id}/block` und `/unblock`; Tests inkl. gesperrtem Login.
- [x] 4.6 `POST /api/users/{id}/reset-password` (ohne altes Passwort); Test Login mit neuem Passwort.
- [x] 4.7 `DELETE /api/users/{id}` mit `confirmUsername`-Prüfung (`400`) und transaktionalem Lösch-Service (Sammlung, Hörsessions, manuelle Records inkl. abhängiger Zeilen anderer Nutzer, `record_genres`; Rest via FK-Cascade). Integrationstest mit vollem Datenbestand; Schutzregeln (Selbst, letzter Admin) mit `409`.
- [x] 4.8 Routen unter `/api/users` registrieren (getrennt von `/api/users/me`), ProblemDetail-Fehler; Routen-Integrationstests.

## 5. Frontend

- [x] 5.1 `User`-Interface (`core/types/index.ts`) um `is_admin`, `is_active` ergänzen; `ApiService`-Methoden (setup-status, list, create, patch, block, unblock, reset-password, delete) mit Vitest-Tests.
- [x] 5.2 Login-Screen: Register-Link nur bei `needsSetup`; `AuthService` um `setupStatus()` ergänzen; Tests.
- [x] 5.3 `UserManagementComponent` (`features/settings/components/user-management/`): Liste, Anlegen, Blockieren/Entsperren, Löschen (Tipp-Bestätigung), Passwort-Reset, Username-/Rollenwechsel mit Toast-Feedback; Komponententests für alle Aktionen und Fehlerfälle (inkl. Selbst-/Letzter-Admin-Verhalten serverseitig).
- [x] 5.4 Karte in `SettingsComponent` einbinden, nur sichtbar bei `is_admin`; i18n-Keys de/en in `LanguageService`; `npm test` und `npm run build` grün.
- [x] 5.5 Admin-Sichtbarkeit/Guard im Frontend absichern (keine Verwaltungs-Karte für Nicht-Admins); Tests.

## 6. Dokumentation & Abschluss

- [x] 6.1 ADR „Rollen- und Statusmodell / Erststart-Setup" anlegen, in `docs/arc42.md` verlinken und Architektur/DB-Schema aktualisieren.
- [x] 6.2 `README.md`, `docs/Help.md`, `docs/Help.en.md`, `docs/Release-Info.md` aktualisieren; `node scripts/sync-help.js` und `node scripts/sync-release-info.js` ausführen.
- [x] 6.3 Qualitätsgate: `cargo fmt --check`, `cargo test`, `cargo clippy --all-targets -- -D warnings`, `npm test -- --watch=false --coverage` (Coverage ≥ 80 %), `npm run build`, `docker compose up --build -d backend` und frontend-Log prüfen.
