# ADR-0027: Rollen- und Statusmodell für die Benutzerverwaltung

* **Status:** Accepted
* **Datum:** 2026-12-08
* **Beteiligte:** Entwicklungsteam / Core Maintainer
* **Kontextbezug:** GitHub Issue [#419](https://github.com/gerontosepp/vinyl-tracker/issues/419), OpenSpec-Change `419-admin-user-management`

---

## Kontext & Problemstellung

Die Anwendung hatte eine offene Selbst-Registrierung über den Login-Screen und keinerlei Rollen. Jeder konnte ein Konto anlegen; niemand konnte Konten sperren, löschen oder verwalten. `app_user` besaß weder eine Rollen- noch eine Statusspalte, das JWT trug nur den Username, und es gab keinen administrativen Zugriffsschutz. Für einen kontrollierten Betrieb (Familie, Freundeskreis, private Instanz) fehlte jede administrative Kontrolle.

## Entscheidungstreiber

* **Kontrolle:** Nur autorisierte Personen sollen Konten anlegen/verwalten.
* **Sicherheit:** Gesperrte Konten dürfen weder neu anmelden noch bestehende Sessions fortsetzen.
* **Kein Aussperren:** Bestandsinstallationen müssen nach dem Upgrade einen handlungsfähigen Admin haben.
* **Einfachheit:** Kleinstmögliche Schema- und Code-Änderung; kein JWT-Umbau.
* **Bestehende Tests:** Die Integrationstests erzeugen Nutzer über `/register` und teilen eine Datenbank.

## Betrachtete Optionen

* **Option 1 – Rollen-Enum + Status-Enum.** Erweiterbar, aber für zwei Zustände überdimensioniert und mit mehr Migrations-/Mapping-Aufwand.
* **Option 2 – Zwei boolesche Spalten `is_admin` / `is_active`.** Minimal, klar, direkt im `CurrentUser`-Extractor prüfbar.
* **Option 3 – Admin per Umgebungsvariable.** Keine DB-Rolle, aber kein sauberes Selbstverwaltungsmodell und Deployment-Fehler riskant.

## Entscheidung

**Option 2.** `app_user` erhält `is_admin BOOLEAN NOT NULL DEFAULT FALSE` und `is_active BOOLEAN NOT NULL DEFAULT TRUE`.

* **Erststart-Gate:** `POST /api/users/register` ist nur erlaubt, solange kein Nutzer existiert (oder `ALLOW_PUBLIC_REGISTRATION` aktiv ist). Der erste Nutzer wird Admin. Der Login-Screen zeigt den Register-Link nur im Erststart (`GET /api/users/setup-status`).
* **Admin-Guarding:** Ein `AdminUser`-Extractor prüft `is_admin` serverseitig; alle Verwaltungs-Endpunkte hängen daran.
* **Sperren:** Der `CurrentUser`-Extractor weist `is_active = false` mit `401` ab; der Login antwortet nach korrektem Passwort mit `403`. Blockieren entzieht damit sofort alle laufenden Sessions.
* **Schutzregeln:** Serverseitig kein Selbst-Blockieren/-Löschen/-Degradieren und kein Entfernen des letzten aktiven Admins (`409`).
* **Backfill:** Die Migration macht den ältesten Nutzer zum Admin, damit Bestandsinstallationen nicht ausgesperrt werden.
* **Löschen:** Endgültig und transaktional (Sammlung, Hörsessions, Storage, Label-Photos, Wunschliste, AI-Connections, manuelle Records inkl. fremder Referenzen), bestätigt durch Eingabe des Usernamens.
* **Default-Konfiguration:** `ALLOW_PUBLIC_REGISTRATION` ist per Default in Entwicklung/Tests aktiv (die Integrationstests nutzen `/register`) und in Produktion geschlossen – die Produktions-Compose-Dateien setzen `APP_ENV=production` und `ALLOW_PUBLIC_REGISTRATION=false`.

## Konsequenzen

### Positive Effekte
* Kontrollierter Betrieb ohne externe Mail-Infrastruktur (Admins setzen Startpasswörter).
* Blockieren wirkt sofort, ohne JWT-Umbau oder Token-Blacklist – der Extractor lädt den Nutzer ohnehin pro Request.
* Bestandsinstallationen bleiben handlungsfähig (ältester Nutzer wird Admin).

### Nachteile & Risiken
* Der erste Admin ist der älteste Nutzer – bei Mehrbenutzer-Beständen muss ggf. nachträglich umverteilt werden.
* Ein zu `true` konfiguriertes `ALLOW_PUBLIC_REGISTRATION` öffnet die Registrierung; die Produktions-Compose setzt es daher explizit auf `false`.
* Das Löschen ist endgültig; die Bestätigung per Username und die Transaktion mildern Fehlbedienung, ersetzen aber kein Backup.
