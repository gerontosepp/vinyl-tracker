# Design: Admin-Benutzerverwaltung

## Context

Siehe `proposal.md` für Motivation und `specs/` für das Verhalten. Ausgangslage:

- `app_user` (`backend/migrations/1_initial_schema.sql`) hat weder `is_admin` noch `is_active`.
- `AppUser` (`backend/src/models/user.rs`) und `CurrentUser` (`backend/src/auth/middleware.rs`) sowie viele Tests laden die Spalten **explizit**; jede neue Spalte muss dort nachgezogen werden.
- Das JWT trägt nur `sub` (Username) – aber `CurrentUser` lädt den `AppUser` **pro Request** neu. Ein Status-/Rollencheck braucht daher keinen JWT-Umbau.
- Datenbesitz läuft ausschließlich über `user_id`/`owner_id`. FK-Verhalten:
  - `ON DELETE CASCADE`: `storage_type`, `storage_unit`, `label_photo`, `manual_record_alias`, `want_to_have_item`, `ai_connection`.
  - **Ohne** Cascade: `collection_item.user_id`, `listen_event.user_id`, `record_cache.owner_id` (manuelle Records).
  - `record_genres.record_id` ohne Cascade; `label_photo.record_id` `ON DELETE SET NULL`.
- Migrationen sind unveränderlich (sqlx-Checksummen); neue Migrationen werden additiv ergänzt.

## Goals / Non-Goals

**Goals:**

- Rollen- und Statusmodell mit klaren Schutzregeln, das ohne JWT-Umbau sofort greift.
- Ein sicherer Erststart-Pfad, der bestehende Installationen nicht aussperrt.
- Ein sauberes, testbares endgültiges Löschen ohne verwaiste Zeilen und ohne Fremdschlüssel-Fehler.
- Minimalinvasive Frontend-Integration in das bestehende Settings-Component.

**Non-Goals:**

- Feingranulare Rechte je Fachfunktion; es bleibt bei Admin/User.
- E-Mail-Versand, Einladungs-Tokens, 2FA, Passwort-Policy-Engine.
- Eine zweite Admin-Oberfläche außerhalb der Einstellungen.

## Decisions

### 1. Rollen als `is_admin`, Status als `is_active`

Zwei boolesche Spalten statt eines Rollen-Enums bzw. Status-Enums. Vorteil: kleinste Änderung, einfache Guards, klare Semantik. `is_active` trennt „gesperrt" sauber von „gelöscht" (Soft-State) und hält das Löschrecht unabhängig davon.

*Alternativen:* `role TEXT` (erweiterbar, aber heute unnötig) und `deleted_at` (Soft-Delete – vom Nutzer als **harte** Löschung entschieden).

### 2. Admin-Backfill für Bestandsinstallationen

Migration: `UPDATE app_user SET is_admin = TRUE WHERE id = (SELECT MIN(id) FROM app_user);` – der älteste Benutzer wird Admin, damit es nach dem Upgrade genau einen handlungsfähigen Admin gibt. Auf leerer Datenbank ist das ein No-op; der Erststart-User wird ohnehin Admin.

### 3. Erststart-Gate statt öffentlicher Registrierung

`register` prüft `SELECT COUNT(*) FROM app_user` und antwortet bei `> 0` mit `403`, außer `ALLOW_PUBLIC_REGISTRATION` ist aktiv. Der erste Benutzer erhält `is_admin = true`. Ein öffentlicher `GET /api/users/setup-status` liefert `{ needsSetup: bool }`, damit der Login-Screen den Register-Link nur im Erststart zeigt. Der Schalter ist in Entwicklung/Tests standardmäßig aktiv (die Integrationstests erzeugen Nutzer über `/register`); die Produktions-Compose-Dateien setzen `APP_ENV=production` und `ALLOW_PUBLIC_REGISTRATION=false`, wodurch Produktion strikt erststart-only bleibt.

*Alternativen:* Env-Seed (`ADMIN_USERNAME`) – mehr Deployment-Konfiguration und Geheimnis-Handling; Invite-Token – zusätzliche Token-Verwaltung ohne Mailversand.

### 4. Statusprüfung im `CurrentUser`-Extractor

Der Extractor lehnt `is_active = false` mit `401` ab. Dadurch verlieren blockierte Benutzer laufende Sessions sofort (Token bleibt formal gültig, wird aber abgewiesen). Der Login-Endpunkt antwortet bei inaktiven Konten mit `403` und einer klaren „Konto gesperrt"-Meldung, damit der Grund sichtbar ist.

### 5. `AdminUser`-Extractor

Dünner Wrapper um `CurrentUser`, der zusätzlich `is_admin` prüft und sonst `403` liefert. Alle Verwaltungs-Endpunkte hängen daran; `GET /api/users/setup-status` bleibt öffentlich.

### 6. Schutzregeln im Service

- Selbstschutz: Ein Admin darf sich nicht selbst blockieren, löschen oder `is_admin` entziehen.
- Letzter Admin: Blockieren/Löschen/Demote des letzten aktiven Admins ist `409`.
- Diese Prüfungen laufen serverseitig (nicht nur in der UI) und werden per Integrationstest abgesichert.

### 7. Endgültiges Löschen: Migration + Transaktion

- Migration ergänzt `ON DELETE CASCADE` auf `fk_collection_item_user` und `fk_listen_event_user` (defensiv; die Service-Transaktion löscht sie ohnehin explizit).
- Der Lösch-Service (`delete_user`) läuft in **einer** Transaktion:
  1. `DELETE FROM collection_item WHERE user_id = $1`
  2. `DELETE FROM listen_event WHERE user_id = $1`
  3. Aufräumen manueller Records des Benutzers (`record_cache.owner_id = $1`): abhängige Zeilen anderer Nutzer entfernen (`want_to_have_item`, `collection_item`, `listen_event`, `record_genres` mit passendem `record_id`), dann `DELETE FROM record_cache WHERE owner_id = $1`. `label_photo.record_id` wird durch `ON DELETE SET NULL` entkoppelt; `manual_record_alias` kaskadiert.
  4. `DELETE FROM app_user WHERE id = $1` – kaskadiert Storage, Label-Photos, Wunschliste, AI-Connections, Aliase.
- Die Bestätigung (`confirmUsername == username`) wird vorher im Handler geprüft (`400` bei Abweichung). `record_cache` teilen sich alle Nutzer; fremde, nicht-manuelle Records bleiben unberührt.

### 8. Admin-Passwort-Reset ohne altes Passwort

Neuer Endpunkt `POST /api/users/{id}/reset-password { password }` (Admin) setzt einen neuen bcrypt-Hash. Der bestehende `POST /api/users/reset-password` (Selbst-Reset via altes Passwort oder Discogs-Token) bleibt unverändert.

### 9. API-Form

```
GET    /api/users/setup-status              (öffentlich)  -> { needsSetup }
GET    /api/users                           (admin)       -> UserAdminDto[]
POST   /api/users                           (admin)       -> 201 UserAdminDto   { username, password, isAdmin? }
PATCH  /api/users/{id}                      (admin)       -> UserAdminDto       { username?, isAdmin? }
POST   /api/users/{id}/block                (admin)       -> 204
POST   /api/users/{id}/unblock              (admin)       -> 204
POST   /api/users/{id}/reset-password       (admin)       -> 204               { password }
DELETE /api/users/{id}                      (admin)       -> 204               { confirmUsername }
```

`UserAdminDto` enthält `id, username, is_admin, is_active, created_at?` – niemals Passwort/Hash.

### 10. Frontend-Integration

Neue Standalone-Komponente `UserManagementComponent` unter `features/settings/components/user-management/`, eingebunden als Karte in der rechten Settings-Spalte und nur gerendert, wenn `auth.user()?.is_admin`. Aktionen mit Toast-Feedback; Löschen mit Tipp-Bestätigung. Der Login-Screen blendet den Register-Link aus, sobald `needsSetup` false ist; `/register` selbst bleibt für den Erststart erreichbar (Backend entscheidet).

## Risks

- **Aussperr-Gefahr:** Fehlerhafte Schutzregeln könnten alle Admins entfernen. Gegenmaßnahmen: serverseitige „letzter Admin"-Prüfung + Integrationstests.
- **Löschen teilt `record_cache`:** Falsche Reihenfolge kann an FKs scheitern. Gegenmaßnahme: explizite Transaktion (Decision 7) + Integrationstest, der einen Benutzer mit Sammlung, Hörsessions, manuellen Records und Wünschen löscht.
- **Spalten-Explizitheit:** Neue Spalten in vielen SQL-Statements vergessen → Laufzeitfehler. Gegenmaßnahme: `AppUser`-Mapping zentral, Tests decken Login/Session ab.
