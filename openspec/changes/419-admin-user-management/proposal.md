# Proposal: Admin-Benutzerverwaltung (#419)

## Why

Die Anwendung bietet heute eine offene Selbst-Registrierung über den Login-Screen (`/register`) und kennt keinerlei Rollen. Jeder kann ein Konto anlegen, und niemand kann Konten blockieren, löschen oder verwalten. Es gibt weder eine `role`- noch eine Status-Spalte in `app_user`, weder im JWT noch in den DTOs oder im Frontend. Für einen kontrollierten Betrieb (Familie, Freundeskreis, private Instanz) fehlt damit jede administrative Kontrolle.

## What Changes

- **Registrierung ist kein öffentlicher Weg mehr:** `POST /api/users/register` ist nur erlaubt, solange **kein** Benutzer existiert (Erststart-Setup). Der dabei angelegte erste Benutzer wird automatisch **Admin**. Der Login-Screen zeigt den Register-Link nur im Erststart.
- **Admin-Rolle:** neue Spalte `is_admin` in `app_user`; ein `AdminUser`-Guarding im Backend schützt alle Verwaltungs-Endpunkte. Bestehende Installationen erhalten den ältesten Benutzer als Admin (Migration).
- **Sperr-Status:** neue Spalte `is_active` (Default `true`). Blockierte Benutzer können sich nicht anmelden; laufende Sessions werden ungültig, weil der `CurrentUser`-Extractor den Status pro Request prüft.
- **Benutzerverwaltung in den Einstellungen** (nur für Admins sichtbar): Liste, Anlegen, Blockieren/Entsperren, Löschen, Passwort zurücksetzen, Username ändern, Rolle ändern.
- **Endgültiges Löschen** inklusive aller zugehörigen Daten mit Bestätigung durch Eingabe des Usernamens; die neuen Fremdschlüssel-Cascades und die Aufräum-Logik für manuelle Records werden über eine Migration und eine Transaktion abgesichert.
- **Schutzregeln:** Admins können sich nicht selbst blockieren/löschen/degradieren; der letzte Admin kann nicht blockiert/gelöscht/degradiert werden.

## Capabilities

### New Capabilities

- `user-management`: Rollen- und Statusverwaltung von Benutzern durch Admins (Liste, Anlegen, Blockieren/Entsperren, Löschen, Passwort-Reset, Username-Änderung, Rollenwechsel) inklusive Erststart-Setup und Schutzregeln.

### Modified Capabilities

- `mcp`: keine Änderung der Tool-Verträge. Hinweis: blockierte Benutzer verlieren auch den MCP-Zugriff, da er denselben JWT nutzt.

## Impact

- **Backend:** Migration `19_add_user_admin_and_active.sql` (`is_admin`, `is_active`, Admin-Backfill, Cascade für `collection_item`/`listen_event`); `AppUser` und alle expliziten SELECT/INSERT/RETURNING-Statements; neuer `AdminUser`-Extractor; neue Routen unter `/api/users` (list/create/patch/block/unblock/reset-password/delete) und öffentlicher `GET /api/users/setup-status`; `register` mit Erststart-Gate; Login/Session lehnen inaktive Konten ab; Lösch-Service mit Transaktion.
- **Frontend:** `User`-Interface und `UserResponseDto` um `is_admin`/`is_active`; `AuthService`/`ApiService`-Methoden; Login-Screen ohne Register-Link (außer Erststart); neue `UserManagementComponent` in den Einstellungen; `authGuard`/Admin-Sichtbarkeit; i18n de/en.
- **API:** Neue Endpunkte; `register` semantisch eingeschränkt.
- **Dokumentation:** ADR (Rollensicherheit), README, `docs/Help.md`/`docs/Help.en.md`, `docs/arc42.md`, `docs/Release-Info.md`, Delta-Spec.
- **Nicht im Umfang:** E-Mail-Einladungen (keine Mail-Infrastruktur), Passwort-Richtlinien über die Mindestlänge hinaus, Berechtigungsmatrix je Fachfunktion (nur Admin/User), Audit-Log in der DB, Zwei-Faktor-Authentifizierung.
