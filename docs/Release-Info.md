# Release-Info

Übersicht der Änderungen und Meilensteine des Projekts **Vinyl Tracker**.

> [!NOTE]
> Mit Version **v0.2.1** wurde das Versionsschema re-baselined (vorherige Versionen trugen historisch `v1.x` / `v2.x`-Bezeichnungen), um den Beta-Charakter des Projekts zu kennzeichnen; die alten Git-Tags heißen inzwischen `legacy/v1.x` / `legacy/v2.x`. Mit **v1.0.0** endet die Beta-Phase: REST-API, MCP-Tools und das JSON-Backup-Format (`format_version: 3`) ändern sich ab jetzt nur noch abwärtskompatibel, inkompatible Änderungen erst mit v2.0.0.

---

## Unreleased

## v1.17.0 (2026-12-27)

- **MCP-Server direkt im Backend (`#441`)**: Der MCP-Server läuft jetzt eingebettet im Backend als **Streamable HTTP** unter `/api/mcp` – KI-Assistenten verbinden sich per URL mit einem persönlichen Token aus **Einstellungen → MCP-Zugriff**, ohne lokales Binary. Tokens werden nur gehasht gespeichert, einmalig angezeigt, pro Konto auf 10 begrenzt und bei Widerruf, Blockierung, Löschung sowie jedem Passwort-Reset sofort ungültig; der Endpunkt ist pro Benutzer rate-limitiert (`MCP_RATE_LIMIT_PER_MINUTE`) und zusätzlich vor der Token-Prüfung per Client-IP begrenzt (`MCP_AUTH_RATE_LIMIT_PER_MINUTE`), außerdem prüft er den `Host`-Header (`MCP_ALLOWED_HOSTS`, Default aus `WEBAUTHN_RP_ID`/`CORS_ALLOWED_ORIGINS`). Tool-, Resource- und Prompt-Logik liegt einmalig im Shared Crate `backend/crates/vinyl-mcp`; das `vinyl-mcp-server`-Binary bleibt als dünner stdio-Wrapper für Clients ohne HTTP-Unterstützung.
- **Betrieb & Upgrade (`#441`)**: Neue Migration `21_add_mcp_tokens.sql` (`mcp_token`, läuft automatisch beim Start), optionale Variablen `MCP_ALLOWED_HOSTS`, `MCP_RATE_LIMIT_PER_MINUTE`, `MCP_AUTH_RATE_LIMIT_PER_MINUTE` und `INTERNAL_API_BASE_URL` (in allen Compose-Dateien und `.env.example` durchgereicht), Nginx-Streaming ohne Pufferung für `/api/mcp`, `rmcp` 3.17 im MCP-Stack sowie ADR-0029. Keine Breaking Changes an REST-API, MCP-Tools, JSON-Backup (`format_version: 6`) oder stdio-Konfigurationen.

## v1.16.0 (2026-12-22)

- **Label-Inbox nutzt den verfügbaren Platz (`#437`)**: Die Label-Inbox verwendet jetzt das breite App-Layout statt `max-w-4xl`; die Karten verteilen sich ab `xl` auf zwei Spalten und die Vorschlagstexte profitieren vom gewonnenen Platz. Kleinere Bildschirme bleiben einspaltig.
- **Seitenbereich aus der Sammlungs-Kopfzeile entfernt (`#435`)**: Die Anzeige „201–250 von 665" neben der Pagination entfällt. Seitenzahl (`2 / 14`), „pro Seite"-Auswahl und Blättern-Buttons bleiben unverändert; der nicht mehr genutzte Übersetzungs-Key `collection.rangeOf` ist entfernt.
- **Sticky-Suchleiste in der Sammlung (`#433`)**: Kopfzeile und Leiste mit den Suchkriterien (Suche, Kategorie, Filter, Sortierung, Pagination) bilden jetzt einen gemeinsamen sticky Block unterhalb der festen Top-Menüleiste. Bisher hing die Suchleiste bei `top-0` hinter der Top-Menüleiste fest und verschwand beim Scrollen der Liste; Filter- und Sortier-Popover bleiben ohne Clipping bedienbar.
- **Passkeys (WebAuthn, `#429`)**: Passwortloser Login mit Face ID, Touch ID, Windows Hello oder Sicherheitsschlüssel. Der Login-Screen bietet „Sign in with passkey" (entdeckbare Passkeys, ohne Username-Eingabe); das Passwort-Login bleibt als Rückfallweg. In **Einstellungen → Passkeys** lassen sich bis zu 20 Passkeys anlegen und entfernen – Hinzufügen und Entfernen verlangen eine erneute Passwort-Bestätigung. Admins können die Passkeys anderer Benutzer in der Benutzerverwaltung zurücksetzen. Neue Migration (`20_add_passkeys.sql`), Konfiguration über `WEBAUTHN_RP_ID`/`WEBAUTHN_RP_ORIGIN`/`WEBAUTHN_RP_NAME` (Produktion: eigene HTTPS-Domain), neue Abhängigkeiten `webauthn-rs` und `@simplewebauthn/browser`, ADR-0028.
- **Härtung der Benutzerverwaltung (`#424`)**: Follow-up zum Code-Review. (1) Der „letzte Admin"-Schutz ist jetzt atomar – `update_user`, `set_active` und `delete_user` serialisieren Prüfung und Schreibvorgang über einen PostgreSQL-Advisory-Lock in einer Transaktion, sodass zwei Admins sich nicht mehr gleichzeitig gegenseitig degradieren/blockieren können. (2) Die Erststart-Registrierung ist ebenfalls atomar (Advisory-Lock), sodass zwei parallele Erst-Registrierungen nicht beide Admin werden. (3) `UserResponseDto.isAdmin`/`isActive` sind `#[serde(default)]` – ein neueres MCP-Binary bleibt mit einem älteren Backend kompatibel. (4) Der Login zeigt bei gesperrten Konten (HTTP 403) den Backend-Grund statt einer generischen Meldung.

## v1.15.0 (2026-12-08)

- **Admin-Benutzerverwaltung (`#419`)**: Die offene Selbst-Registrierung am Login-Screen ist entfernt. Stattdessen verwalten Administratoren Benutzer in den **Einstellungen** (Karte „Benutzerverwaltung", nur für Admins sichtbar): Anlegen mit Startpasswort, Blockieren/Entsperren, Passwort zurücksetzen, Username ändern, Rolle (Admin/User) wechseln und endgültiges Löschen inklusive aller Daten (Bestätigung durch Eingabe des Usernamens). Der Login-Screen bietet die Registrierung nur noch im **Erststart** an; der erste Benutzer wird automatisch Admin, bestehende Installationen erhalten den ältesten Benutzer als Admin. Gesperrte Konten können sich nicht anmelden und verlieren laufende Sessions sofort. Schutzregeln verhindern das Selbst-Blockieren/-Löschen/-Degradieren und das Entfernen des letzten Admins. Backend: neue Spalten `is_admin`/`is_active`, `AdminUser`-Guard, Admin-Endpunkte unter `/api/users`. Registrierung ist in Produktion geschlossen (`ALLOW_PUBLIC_REGISTRATION=false`, gesetzt in den Produktions-Compose-Dateien), in Entwicklung/Tests offen.

- **Dependency-Updates (`#417`)**: Alle kompatiblen Abhängigkeiten aktualisiert. **Frontend**: Angular 22.3.x, `tailwindcss`/postcss 4.3.5, `jsdom` 31.0.1, `vitest`/coverage 5.1.2, `@playwright/test` 1.65.2, `@lucide/angular` 1.88.0, `html5-qrcode` 2.3.9, `typescript-eslint` 8.75.0 (`typescript` bleibt bewusst auf 6.0.3, Angular 22 gibt TS 7 noch nicht frei). **Backend/MCP**: `cargo update` – u. a. `sqlx` 0.9.1, `hyper` 1.13.1, `http` 1.6.0, `rustls` 0.23.48, `uuid`, `serde_json` u. v. m. (nur Lock-Updates, keine Breaking-Änderungen). Die `ring`-TLS-Provider-Funktion in `backend/src/tls.rs` wird ggf. als deprecated gemeldet – sie bleibt bewusst erhalten (ADR-0024), die Aufrufstelle trägt ein erklärendes `#[allow(deprecated)]`. Tests, Lint, Clippy, Production-Builds und `docker compose build` sind grün.

## v1.14.0 (2026-12-07)

- **Test-Fix: jsdom 31 URL-Mock (`#413`)**: `jsdom` 31 macht `URL.createObjectURL`/`URL.revokeObjectURL` read-only. Die Vitest-Specs für das Manual-Record-Formular und die Label-Inbox haben diese statischen Methoden direkt überschrieben und schlugen bei der Anmeldung im Frontend-CI fehl. Beide Specs nutzen jetzt das im Projekt etablierte `Object.defineProperty(URL, …, { configurable: true, value })`-Muster (wie `settings.component.spec.ts`). Alle 765 Tests sind wieder grün.

- **Template-Barrierefreiheit für klickbare Container (`#405`)**: Alle 30 ESLint-Warnungen (`click-events-have-key-events` / `interactive-supports-focus`) sind beseitigt. Klickbare Overlay-Backdrops (Modal, Filter-Popover, Zone-Dropdown, Cover-Lightbox, Foto-Lightbox, More-Sheet, Command-Palette, Manual-Form, Print-Dialog) sind dekorativ – das Schließen läuft über X-Buttons, Cancel oder **Escape** (ergänzt für Print-Dialog und More-Sheet; Zone-Dropdown in den Escape-Pfad aufgenommen). Checkbox-Zeilen (Genre, Hörstatus) nutzen jetzt das native Label/Checkbox-Verhalten, die Pressungs-Auswahl im Scanner ist ein echtes `<button>`. ESLint meldet 0 Warnungen/0 Errors; Tests (765) und Build sind grün.

- **ChangeDetection auf OnPush (`#406`)**: Alle 30 Komponenten mit `ChangeDetectionStrategy.Eager` sind auf `ChangeDetectionStrategy.OnPush` umgestellt (Layout, Widgets, Dialoge, Features). Die Komponenten und Services nutzen durchgängig Signale, alle Zonen-Timer (Scanner, Result-Reset, Now-Playing-Fortschritt) aktualisieren Signal-State – damit rendert Angular bei Signal-Änderungen auch außerhalb der Zone korrekt neu. Die ESLint-Regel `prefer-on-push-component-change-detection` meldet keine Warnung mehr; Tests (765), Lint (0 Errors) und Build sind grün.

- **Feature-Coverage erreicht die 80 %-Schwelle (`#407`)**: `frontend/angular.json` schloss `src/app/features/**/*` pauschal von der Coverage-Messung aus. Der Ausschluss ist entfernt – Features, Services, Guards und Layout-Komponenten werden jetzt vollständig gemessen, mit Funktionstests in allen Feature-Bereichen (Settings, Shelf-View, Toolbar, Dashboard u. a.), einem Guard-Spec und API-Endpoint-Tests. Verbleibender Ausschluss nur noch `barcode-scanner/**`: die Kamerakomponente (`html5-qrcode`, HTTPS-Kontext) ist in jsdom nicht sinnvoll testbar.

- **ESLint im Frontend (`#404`)**: `npm run lint` prüft ab jetzt TypeScript, Inline-Templates und Barrierefreiheitsregeln (flat config in `frontend/eslint.config.mjs`), und der CI-Frontend-Job führt den Check vor den Tests aus. `any` und `console.log` sind aus dem Produktivcode verschwunden; Fehlermeldungen nutzen die gemeinsamen Helfer `getErrorMessage`/`getErrorStatus`/`getErrorDetail`. Die damals als Warnungen sichtbaren Backlogs (ChangeDetection auf OnPush, klickbare Container ohne Tastaturpfad) sind in `#406` und `#405` inzwischen abgearbeitet – `npm run lint` meldet 0 Warnungen.

- **Frontend-Port auf 8082 geändert**: Der externe Host-Port des Frontend-Containers ist in den Produktions-Decoys (`docker-compose.prod.yml`, `docker-compose.registry.yml`) von `80` auf `8082` verschoben (Container-intern weiterhin nginx auf Port 80).

---

## v1.13.0 (2026-11-23)

- **MCP-Server meldet eigenen Namen und Version**: Der MCP-Server gab im `initialize`-Handshake bisher `rmcp 3.5.0` als Identität an, also die Version des Frameworks statt der Anwendung. Jetzt meldet er `vinyl-mcp-server` mit der Version aus `mcp/Cargo.toml`; MCP-Clients zeigen damit die installierte Version der Anwendung an. Zusätzlich kennt das Binary `--version` (kurz `-V`) und `--help` (kurz `-h`), sodass sich die installierte Version ohne MCP-Handshake prüfen lässt. Keine Änderung an den Tools oder deinen Daten.

- **KI-Anbieter flexibel konfigurieren (`#393`)**: Die Label-Erkennung ist nicht mehr an OpenRouter gebunden. Unter **Einstellungen → Label-Erkennung (KI-Anbieter)** lassen sich mehrere Verbindungen anlegen – OpenRouter, OpenAI, Anthropic, Google Gemini, Groq, Mistral, DeepSeek, Together, Fireworks, Ollama, LM Studio, Azure OpenAI oder ein eigener OpenAI-kompatibler Endpunkt. Pro Verbindung gibt es Base-URL, Modell, verschlüsselten API-Key und Authentifizierung; eine Verbindung ist Standard. Ein Test-Button prüft die Verbindung, die Modellliste lässt sich optional laden. Bestehende OpenRouter-Keys und -Modelle werden beim Update automatisch übernommen; ohne Standard-Verbindung bleibt der MCP-Weg unverändert.

- **Dokumentation: KI-Assistenten statt Claude in Hilfe und UI-Texten**: Hilfe-Seite (`/help`), MCP-Dokumentation und die Hinweise zur Label-Inbox sprechen jetzt von MCP-fähigen KI-Assistenten statt von Claude. Konkrete Modellnamen sind aus Doku und UI entfernt; die Einstellungen nennen nur noch die Anforderung (Bild-Eingabe, Tool-Calling). Im Modellfeld bleibt der technische Standard als Vorschlag stehen. Keine funktionale Änderung.

---

## v1.12.0 (2026-11-12)

- **Scan-Widget auf jeder Seite (`#380`)**: Nach einem Scan, der ein Hören erfasst, bleibt die aktuelle Ansicht offen und die Platte erscheint unten rechts als Widget mit Cover, Titel und Künstler. Es blendet sich nach der eingestellten Anzeigedauer aus, pausiert bei Hover/Fokus/Touch, lässt sich per X schließen und öffnet per Klick die Detailansicht. Auf dem Scanner-Bildschirm bleibt die bisherige Karte; Identify Mode und Discogs-Treffer verhalten sich unverändert.

- **Aufgeräumte Sammlungs-Toolbar (`#378`)**: Suche, Kategorie, Filter, Sortierung und Blättern passen auf dem Desktop in eine Zeile; auf dem Handy bleibt die Leiste kompakt. Jahr, Quelle, Lagerplatz, Genre und Hörstatus liegen gebündelt im **Filter-Popover** (mit Anzahl aktiver Filter und Zurücksetzen), aktive Filter bleiben als entfernbare Chips sichtbar. Die separate Schaltfläche „Seite auswählen“ entfällt zugunsten der Checkbox in der Tabellenkopfzeile, der Discogs-Status wandert in die Popover-Fußzeile (Fehler bleiben als roter Punkt sichtbar), und der Sortiername kommt ohne „(aufsteigend)“ aus – die Richtung zeigt der Pfeil.

- **MCP-Server: schnellere und schlankere Antworten**: Lehnt das Backend ein abgelaufenes Token ab (401), loggt sich der Server einmal neu ein und wiederholt den Aufruf; parallele Aufrufe teilen sich einen Login. `get_user_collection` und `get_unplayed_records` liefern kompaktes JSON ohne Cover-Thumbnail und ohne das `notes`-Array (rund ein Drittel weniger Nutzlast), und die Ressource `vinyl://collection/summary` holt ihre fünf Kennzahlen parallel statt nacheinander.

---

## v1.11.0 (2026-11-11)

- **Feature: Neue Navigation mit Rail, Befehlspalette und einheitlichem Menü (`#371`)**: Die Navigation kommt jetzt aus einer einzigen Konfiguration, sodass Seitenleiste, untere Leiste (Handy) und Befehlspalette immer dieselben Ziele in derselben Reihenfolge zeigen: Start, Sammlung, Regale, Want-to-Have, Scannen, Label-Inbox, Einstellungen – Hilfe sitzt fest am unteren Rand. **⌘B** klappt die Leiste ein und aus, **⌘K** öffnet die Befehlspalette zum Springen und für globale Aktionen. Scannen ist ein normaler Menüpunkt (mobil weiterhin der schwebende Knopf); das Sortieren einer Regal-Reihe bleibt dem Handy vorbehalten. Die Sammlung nutzt außerdem eine durchgehende Scroll-Fläche mit feststehender Werkzeugleiste, und Regale sind direkt über `/collection?view=shelves` verlinkbar.

---

## v1.10.0 (2026-11-10)

- **Feature: Anzeigedauer nach dem Scannen einstellbar (`#366`)**: Wie lange die gescannte Platte („Jetzt aufgelegt!“) nach einem Listen-Event sichtbar bleibt, lässt sich jetzt unter **Einstellungen → Barcode & QR Scanner** zwischen 5 und 120 Sekunden einstellen (Standard 30). Die Einstellung gilt pro Gerät für Hardware-, Kamera- und manuelle Scans.

- **Fix: Anmeldung über die Cookie-Session wird auch ohne localStorage-Token erkannt**: Die App prüfte die Sitzung beim Start nur, wenn ein Token im localStorage lag. Ging der localStorage verloren (z. B. durch iOS-PWA-Speicherbereinigung), blieb eine gültige HttpOnly-Cookie-Session ungenutzt und die Anmeldeseite erschien. Jetzt wird die Sitzung immer über `GET /users/me` geprüft; ein erwartetes 401 dieses Start-Checks erzeugt keinen „Sitzung abgelaufen“-Hinweis und keine Weiterleitung.
- **Fix: Beträge und Zahlen folgen dem Sprachwechsel**: Nach dem Umschalten zwischen Deutsch und Englisch blieben Zahlen- und Preisformate bis zum Neuladen in der alten Locale (z. B. `1.234,50 €` statt `€1,234.50`). Preise in der Sammlung und im Detail, der Sammlungswert und die Min-/Max-Werte auf dem Dashboard nutzen jetzt sofort das Format der gewählten Sprache.
- **Fix: Zwei Pressungen desselben Albums in „Meistgespielt“ getrennt anzeigen**: Hatten zwei Platten denselben Titel und Interpreten (z. B. Erstpressung und Reissue), verwendete die Rangliste denselben internen Schlüssel für beide Zeilen. Jetzt hat jeder Eintrag einen eindeutigen Schlüssel und beide Pressungen erscheinen als eigene Zeilen.
- **Fix: Scanner verarbeitet beim erneuten Öffnen nicht noch einmal den letzten Scan**: Nach einem Scan blieb der Auftrag im Scanner-Dienst gespeichert. Wurde der Scanner geschlossen und wieder geöffnet, lief der letzte Code erneut durch und erzeugte ein zweites Hör-Ereignis (Play-Count und Statistiken zählten doppelt). Jetzt wird jeder Scan-Auftrag genau einmal verarbeitet.
- **Fix: Detailansicht zeigt bei schnellem Wechsel immer die geöffnete Platte**: Wurde eine Platte geöffnet, die Ansicht geschlossen und sofort eine andere Platte geöffnet, konnte die verspätete Antwort der ersten Platte die Ansicht der zweiten überschreiben. Zustand ändern, Sortier-String speichern oder „Aus Sammlung entfernen“ hätten dann die falsche Platte getroffen. Jetzt wird die laufende Anfrage beim Schließen beendet, verspätete Antworten (auch auf Zustands- und Sortier-Änderungen) werden verworfen, und eine offene Löschbestätigung gehört immer zur angezeigten Platte.

---

## v1.9.2 (2026-11-07)

- **Fix: Gescannte Platte verschwindet nach 30 Sekunden (`#351`)**: Wenn ein Barcode-Scan ein Hören erfasst hatte, blieb die Platte („Jetzt aufgelegt!“) auf dem Scan-Bildschirm stehen, bis du die Seite neu geladen oder „Nächste Platte scannen“ geklickt hast. Jetzt wird sie 30 Sekunden angezeigt, danach erscheint wieder der normale Scan-Bildschirm. Scannst du in dieser Zeit die nächste Platte, ersetzt sie die Anzeige und die 30 Sekunden beginnen neu. Treffer, bei denen du etwas auswählen musst, und Fehlermeldungen bleiben stehen.
- **Fix: „Wert“ passt nach dem Preis-Refresh zum Zustand der Platte (`#349`)**: Der Preis-Refresh nahm bisher für jede Platte fest den Preisvorschlag für VG+ (sonst NM oder G+), unabhängig vom Zustand, den du eingetragen hast. Jetzt gilt wie schon beim Laden und beim Ändern des Zustands der Discogs-Preisvorschlag für den Medium-Zustand der Platte (z. B. NM). Besitzt du eine Platte mehrfach in verschiedenen Zuständen, bestimmt das beste Exemplar den Wert. Hinweis: Discogs liefert über die API keinen Durchschnitts-Angebotspreis und keine Verkaufshistorie, der Preisvorschlag pro Zustand ist der nächste verfügbare Wert. Nach dem nächsten **Preise aktualisieren** gelten die neuen Werte.

---

## v1.9.1 (2026-11-06)

- **Dependency-Update Frontend-Werkzeuge `zone.js` 0.16 und `jsdom` 31 (`#332`)**: `zone.js` (von Angular für die Änderungserkennung genutzt) wurde von 0.15 auf 0.16 und `jsdom` (simuliert den Browser in den Unit-Tests) von 30 auf 31 aktualisiert. An der App und deinen Daten ändert sich nichts. Alle 585 Frontend-Tests laufen unverändert durch, die Testabdeckung liegt weiter über 94 %. `typescript` bleibt bewusst auf 6.0: Angular 22 gibt TypeScript 7 noch nicht frei. Das Update ist in `#345` vorgemerkt.
- **Fix: Verbindung zur Datenbank ohne Konfiguration nutzt `127.0.0.1` (`#340`)**: Ist weder `DATABASE_URL` noch `POSTGRES_HOST` gesetzt, verbindet sich das Backend jetzt mit `127.0.0.1` statt mit `localhost`. `localhost` wird zuerst über IPv6 (`::1`) aufgelöst, und ein Verbindungsaufbau dorthin hing unter Docker Desktop auf macOS gelegentlich, bis der Timeout griff. Das ist sehr wahrscheinlich die Ursache eines lokal sporadisch fehlschlagenden Tests. Für den Docker-Betrieb und überall, wo `DATABASE_URL` oder `POSTGRES_HOST` gesetzt ist, ändert sich nichts. Wer das Backend ohne diese Variablen betreibt (z. B. Proxmox/LXC) und eine PostgreSQL hat, die nur auf IPv6 (`::1`) oder einem Socket lauscht, muss `POSTGRES_HOST` jetzt ausdrücklich setzen.
- **Dependency-Update Datenbanktreiber `sqlx` 0.9 (`#327`)**: Der Treiber für die PostgreSQL-Datenbank wurde von 0.8 auf 0.9 aktualisiert. An deinen Daten ändert sich nichts: Die Datenbank-Migrationen laufen unverändert weiter (die gespeicherten Prüfsummen aller 17 Migrationen bleiben identisch), niemand muss etwas tun. Die neue Version verlangt, dass jede dynamisch zusammengesetzte Abfrage ausdrücklich als sicher bestätigt wird; alle 12 betroffenen Stellen wurden einzeln geprüft: Nutzereingaben fließen nur über Platzhalter in die Abfragen.
- **Dependency-Update Verschlüsselung und Passwort-Hashing (`#326`)**: Die Bibliotheken für die Verschlüsselung deines Discogs-Tokens (`aes-gcm`, `pbkdf2`, `hmac`, `sha2`), die Zufallszahlen (`rand`) und das Passwort-Hashing (`bcrypt`) wurden auf die aktuellen Hauptversionen gehoben. Das gespeicherte Format ändert sich nicht: Bereits verschlüsselte Tokens und bestehende Passwörter bleiben gültig, niemand muss sich neu anmelden oder das Discogs-Token neu eingeben. Neue Tests mit Daten aus der Zeit vor dem Update sichern das ab.
- **Dependency-Update `reqwest` 0.13 (`#328`)**: Die HTTP-Bibliothek, mit der das Backend Discogs, den KI-Assistenten (OpenRouter) und den Bild-Proxy anspricht, wurde von 0.12 auf 0.13 aktualisiert. Die TLS-Verschlüsselung läuft weiter über `ring`. Neu: Die Zertifikate der Gegenstellen werden jetzt über den Zertifikatsspeicher des Systems geprüft statt über mitgelieferte Zertifikate. Das Docker-Image bringt `ca-certificates` mit; wer das Backend ohne unser Image betreibt (z. B. Proxmox/LXC), muss das Paket installiert haben, sonst scheitern Verbindungen zu Discogs und zum KI-Assistenten. Eigene Firmenzertifikate (TLS-inspizierender Proxy) werden dadurch auch erkannt. Sonst keine Änderung am Verhalten der App.
- **Dependency-Update `jsonwebtoken` 11 (`#329`)**: Die Bibliothek, die deine Anmeldung (Login-Token) prüft, wurde von Version 9 auf 11 aktualisiert. Das Token-Format bleibt unverändert, bestehende Sitzungen bleiben gültig und niemand muss sich neu anmelden. Abgelaufene, manipulierte und anders signierte Tokens werden weiterhin abgelehnt, das ist jetzt per Tests abgesichert.
- **Dependency-Update `tower-http` 0.7 (`#330`)**: Die HTTP-Middleware-Bibliothek für CORS und Request-Tracing im Backend wurde von 0.6 auf 0.7 aktualisiert. Keine Änderung am Verhalten.
- **Dependency-Update `lopdf` 0.47 (`#331`)**: Die Test-Bibliothek, mit der die erzeugten QR-Code-PDFs geprüft werden, wurde von 0.44 auf 0.47 aktualisiert. Nur Dev-Dependency, keine Änderung am Verhalten der App.
- **Dependency-Updates (`#324`)**: Patch- und Minor-Updates eingespielt: Angular 22.2.x, Vitest 5.1, Playwright 1.64.1, Tailwind CSS 4.3.4, PostCSS, Lucide-Icons und `tslib` im Frontend sowie die kompatiblen Rust-Crates (u. a. `tokio` 1.54, `rustls-webpki`, `uuid`) in Backend und MCP-Server. Keine Änderung am Verhalten.

---

## v1.9.0 (2026-11-05)

- **Bezugsquellen für Want-to-Have (`#319`)**: In den Details einer vorgemerkten Platte zeigt der neue, aufklappbare Abschnitt **Bezugsquellen** alle Vinyl-Versionen der Platte (Erstpressung, Reissues, Länder …) mit dem günstigsten Discogs-Preis und der Anzahl Angebote; deine vorgemerkte Version ist hervorgehoben. Dazu gibt es Suchlinks zu Discogs, eBay, Amazon, JPC und HHV. Preise lädst du bei Bedarf pro Version nach, das schont das Discogs-Limit. Auch der KI-Assistent kann die Bezugsquellen abfragen (`get_want_to_have_sources`).
- **Want-to-Have per MCP (`#317`)**: Ein KI-Assistent kann die Want-to-Have-Liste jetzt lesen und pflegen: `get_want_to_have`, `add_to_want_to_have` (Discogs-Release-ID) und `remove_from_want_to_have` (Listen-ID). Ist eine Platte schon im Bestand oder auf der Liste, kommt eine verständliche Meldung statt eines Doppeleintrags. Empfehlungen landen so nicht mehr versehentlich in der Sammlung. Roon-Wiedergabe loggt weiterhin kein Hören.

---

## v1.8.0 (2026-11-04)

- **Want-to-Have im Backup (`#313`)**: Das JSON-Backup (`format_version: 6`) enthält jetzt die Want-to-Have-Liste und stellt sie beim Wiederherstellen samt ursprünglichem Zeitpunkt wieder her. Platten, die bereits in der Sammlung oder auf der Liste sind, werden übersprungen. Ältere Backups lassen sich weiterhin einspielen.
- **Want-to-Have (`#310`)**: Per Label-Erkennung oder Scan gefundene Platten lassen sich in einem neuen Bereich **Want-to-Have** vormerken und dort über Roon anhören, ohne sie in die Sammlung aufzunehmen. Die Details zeigen Cover, Tracklist, Format und Genres, aber keinen Wert, keine Plays, keinen Lagerplatz, keinen Zustand und keine Sortierung; Roon-Wiedergabe wird nicht als Hören geloggt. Mit **In Bestand übernehmen** wandert die Platte in die Sammlung, mit **Aus Want-to-Have entfernen** verschwindet sie. Doppelte Einträge werden verhindert.

---

## v1.7.0 (2026-10-30)

- **Entwicklungsprozess abgesichert (`#304`)**: Ein Claude-Hook verhindert Änderungen und Commits direkt auf `develop`/`main`, prüft das Branch-Namensschema und verlangt `Closes #<Issue>` beim Anlegen eines PR. Ein neues PR-Template mit Checkliste und der CI-Job „Ticket workflow“ prüfen Branchname, Issue-Verweis und Review-Abschnitt. Kein Einfluss auf die App.
- **Startansicht: Reihenfolge getauscht, „Kürzlich gehört“ gekürzt (`#301`)**: „Kürzlich gehört“ steht jetzt über „Meist gespielt“ und zeigt standardmäßig nur die letzten 10 Platten; weitere erscheinen per „Mehr anzeigen“ (wie bei „Meist gespielt“). Der Datumsfilter steht rechts in der Kopfzeile von „Kürzlich gehört“ und gilt für beide Listen.

---

## v1.6.0 (2026-10-30)

- **Avatar-Badge aus der Menüleiste entfernt (`#297`)**: Der runde Badge mit dem Anfangsbuchstaben des Benutzernamens hatte keine Funktion und ist am Desktop und am Handy weg. Am Desktop bleiben Benutzername und Version, am Handy nur die Version neben dem Logo.
- **Identify-Modus im Scanner und Cover in voller Auflösung (`#294`)**: Mit dem Schalter **Identify-Modus** auf der Scan-Seite zeigt ein Scan die Platte aus deiner Sammlung in der Detailansicht (Regalplatz, Zustand, Preis), ohne sie als gehört zu erfassen; danach ist der Scanner sofort wieder bereit. Platten außerhalb der Sammlung laufen wie bisher durch Discogs-Suche und Übernahme. Ein Klick auf das Cover in der Detailansicht zeigt es in voller Auflösung (Klick oder Esc schließt). API: `POST /api/scan` nimmt das optionale Feld `identify` (Standard `false`), `RecordDetailDto` liefert `cover_url`.
- **Fix: Genres werden nicht mehr doppelt gespeichert (`#285`)**: Scans, Discogs-Sync, Übernahme und Wiederherstellung konnten dasselbe Genre einer Platte mehrfach ablegen, besonders bei gleichzeitigen Zugriffen. Eine neue Migration entfernt vorhandene Duplikate und macht Genre pro Platte eindeutig; die Schreiber sind wiederholbar und blockieren sich bei gleichzeitigen Zugriffen nicht gegenseitig. Die Migration läuft beim Start automatisch.

---

## v1.5.0 (2026-10-29)

- **Plus/Minus im Sortiermodus (`#283`)**: Zeile und Spalte des Startfachs lassen sich mit **+** und **−** verstellen. Das hilft am Handy, wenn die Bildschirmtastatur fehlt, weil ein Bluetooth-Scanner verbunden ist (iOS hält ihn für eine Hardware-Tastatur). Die Eingabe per Tastatur bleibt möglich.
- **Fix: Hinweis bei nicht erkanntem Scan (`#271`)**: Wird ein Hardware-Scan nicht erkannt (z. B. weil der Scanner am Handy zu langsam sendet), erscheint außerhalb von Eingabefeldern der Hinweis „Scan nicht erkannt. Bitte erneut scannen.“ statt stiller Funkstille.
- **Fix: Genres immer alphabetisch (`#278`)**: Die Genres einer Platte werden in Sammlung, Details und Export in fester, alphabetischer Reihenfolge geliefert statt in der zufälligen Reihenfolge der Datenbank. Die Reihenfolge der Genres in der API-Antwort ändert sich dadurch gegenüber der Anzeige in Discogs.
- **Security: Roon-Pairing-Token nicht mehr im Log (`#275`)**: Das Backend schreibt das Roon-Pairing-Token nicht mehr ins Log, sondern nur noch, dass das Pairing bestätigt wurde. **Hinweis:** Logs älterer Versionen können das Token noch enthalten – gib sie nicht weiter und lösche sie bei Bedarf; wer ganz sichergehen will, koppelt die Erweiterung in Roon neu.
- **Mehr Backend-Logs (`#273`, `#277`)**: Das Backend protokolliert jetzt sicherheits- und betriebsrelevante Ereignisse: fehlgeschlagene Logins und Passwort-Resets (Benutzername, Client-IP), das Auth-Rate-Limit, ungültige Token, erfolgreiche Logins und Registrierungen, den Scan-Ablauf, Export und Restore (Format, Anzahl, Größe, Dauer), Label-Foto-Upload, -Statuswechsel und -Löschen sowie das Löschen einzelner Scans und das Zurücksetzen aller Listens. Der OpenRouter-Client loggt Fehlerantworten sowie Modell, Dauer und Token-Verbrauch je Aufruf (`debug`). Passwörter, Tokens und API-Keys werden nie geloggt; Details stehen im Log-Level `debug`, den du über `RUST_LOG` steuerst.

---

## v1.4.1 (2026-10-25)

- **Kleinere Label-Fotos für Claude (`#251`)**: `get_label_inbox` liefert die Label-Fotos auf höchstens 1024 px Kantenlänge verkleinert, das spart Tokens im Chat. Dafür akzeptiert `GET /api/label-photos/{id}/image` den optionalen Parameter `max_edge` (64–4096); ohne ihn kommt weiterhin das Original.
- **Detailansicht am Handy (`#258`)**: Das untere Menü überdeckt „Auf Discogs öffnen“ und die weiteren Angaben am Ende der Detailansicht nicht mehr. Das vergrößerte Label-Foto in der Label-Inbox liegt ebenfalls über dem Menü.
---

## v1.4.0 (2026-10-25)

- **Manuelle Platten bei Discogs übernehmen (`#243`)**: Gibt es eine manuell angelegte Platte inzwischen bei Discogs, findet **Bei Discogs prüfen** in der Detailansicht den Release (Barcode, Katalognummer + Label, Künstler + Titel). Nach deiner Bestätigung wird sie zur Discogs-Platte – Hör-Historie, Regalplatz, Zustände und Sortier-String bleiben, Cover und Wert kommen von Discogs. Ist der Release schon in der Sammlung, wählst du zwischen zweitem Exemplar und Zusammenführen. Gedruckte QR-Etiketten („Manuell #n“) funktionieren weiter. **Bei Discogs eintragen** öffnet das Discogs-Formular und kopiert die Angaben. Neue MCP-Tools: `create_manual_record`, `check_manual_record`, `take_over_manual_record`. Das JSON-Backup (`format_version: 5`) enthält die alten IDs übernommener Platten; Backups der Versionen 3 und 4 bleiben lesbar.
- **Platten ohne Discogs-Eintrag (`#242`)**: Platten und CDs, die es bei Discogs nicht gibt, lassen sich jetzt **manuell anlegen** – in der Sammlung, in der Label-Inbox bei einem Foto ohne Treffer (mit den vom Label gelesenen Angaben und dem Foto als Cover) oder im Scanner, wenn ein Barcode nicht gefunden wird. Mit Cover, eigenem Wert, Zustand und Regalplatz; gekennzeichnet als **Manuell**, filterbar nach Quelle und in der Detailansicht bearbeitbar. Der Discogs-Abgleich lässt sie unverändert, Barcode und QR-Etikett („Manuell #n“) erfassen das Hören. Das JSON-Backup (`format_version: 4`) enthält sie samt Cover.
- **Hilfe in der App (`#247`)**: Neue Seite **Hilfe** (Seitenleiste, am Handy ?-Symbol oben) erklärt alle Funktionen – mit Inhaltsverzeichnis und Suche. Ein **?** auf Scan, Sammlung, Regalen, Label-Inbox, Sortiermodus und Einstellungen springt direkt zum passenden Abschnitt. Symbole und Buttons erklären sich per Tooltip (Mauszeiger, Tastatur-Fokus oder langes Drücken am Handy).
- **MCP-Server für Windows (`#245`)**: Jedes Release enthält zusätzlich `vinyl-mcp-server-windows-x86_64.zip` mit `vinyl-mcp-server.exe` für Claude Desktop/Code unter Windows; Einrichtung in `mcp/README.md`.

---

## v1.3.0 (2026-10-24)

- **Fix: Fotos in der Label-Inbox wieder sichtbar (`#238`)**: Einen Tag nach der Anmeldung zeigte die Label-Inbox statt der Fotos nur noch schwarze Flächen – das Bild wurde ohne Anmeldedaten geladen, sobald das Anmelde-Cookie abgelaufen war. Die Fotos werden jetzt wie alle anderen Daten mit dem Login-Token geladen.
- **Plattenerkennung direkt in der App (`#235`)**: Mit einem eigenen [OpenRouter](https://openrouter.ai)-API-Key (Einstellungen → **Label-Erkennung**) erkennt die App fotografierte Labels selbst. Nach dem Foto schlägt die Label-Inbox die passende Pressung mit Cover, Katalognummer, Sicherheit, Begründung und Alternativen vor; **Hinzufügen** übernimmt sie in die Sammlung und zeigt den Regalplatz, **Nur abschließen** markiert das Foto. Das Modell ist frei wählbar (Bild-Eingabe und Tool-Calling nötig) und kann nur suchen, nie selbst etwas ändern. Ohne Key bleibt der Weg über den MCP-Prompt.
---

## v1.2.1 (2026-10-23)

- **Stabilere Label-Inbox (`#227`)**: Kann die Label-Inbox nicht geladen werden, zeigt sie den Fehler direkt an und bietet **Erneut versuchen** an. Löschen-Buttons und der Inbox-Zähler sind für Screenreader eindeutig beschriftet.
- **Schnellere Foto-Uploads (`#229`)**: Das Verkleinern hochgeladener Label-Fotos läuft getrennt vom übrigen Server und bremst parallele Anfragen nicht mehr aus; die Album-Details kommen mit einer Datenbankabfrage weniger aus.

---

## v1.2.0 (2026-10-22)

- **LP mit Bonus-CD als LP erkennen (`#223`)**: Releases mit Vinyl und beiliegender CD (z. B. *The Flaming Lips – With A Little Help From My Fwends*) wurden als CD eingestuft und im CD-Regal einsortiert. Sobald ein Release Vinyl enthält, gilt es jetzt als LP bzw. Doppel-LP; der nächste Discogs-Sync korrigiert bestehende Einträge.
- **Aktuelle Daten nach Gerätewechsel (`#220`)**: Kommt die App nach mindestens 30 Sekunden im Hintergrund wieder nach vorn, laden Sammlung und Dashboard ihre Daten neu – Änderungen von einem anderen Gerät (z. B. eine am Mac gelöschte Platte) erscheinen so ohne Neustart der App.
- **Label-Inbox in der App bearbeiten (`#218`)**: Ein Tipp auf den Inbox-Zähler der Scan-Seite öffnet die Label-Inbox. Sie zeigt die wartenden Fotos mit Aufnahmedatum; einzelne Fotos oder alle offenen lassen sich löschen (`DELETE /api/label-photos?status=pending`).

---

## v1.1.0 (2026-10-22)

- **Eigene Sortierung pro Platte (`#213`)**: In der Album-Detailansicht lässt sich unter **Sortierung** ein eigener Sortier-String eingeben, der statt des Künstlers für die Reihenfolge in der Sammlung und im Regal gilt – z. B. *Les Paul* unter **L** oder ein Soloalbum neben der Band. Ein leeres Feld bzw. **Zurücksetzen** stellt die automatische Sortierung wieder her. Der Wert gilt für alle Exemplare und ist im JSON-Backup enthalten.
- **Artikel bei der Künstlersortierung (`#211`)**: Neben „The“ werden jetzt auch „A“, „An“, „Der“, „Die“, „Das“, „Le“, „La“ und „Les“ ignoriert – *Die Sterne* steht unter **S**, *A Flock of Seagulls* unter **F**. Das gilt für die Sammlungsansicht und die Regalbelegung; betroffene Platten können dadurch ihr Fach wechseln.
- **Platten ohne Barcode per Label-Foto erkennen (`#208`)**: Auf der Scan-Seite lässt sich das Label einer Platte fotografieren. Das Foto landet verkleinert und ohne Standortdaten in der Label-Inbox, ein Zähler zeigt die offenen Fotos. In Claude Desktop oder Claude Code erkennt Claude die Platten über den MCP-Prompt `process_label_inbox` mit dem eigenen Claude-Abo, zeigt eine Bestätigungsliste und fügt die bestätigten Platten hinzu. Einzelne Fotos gehen auch direkt mit dem Prompt `identify_record_from_label`.
- **Discogs-Suche nach Katalognummer und Label**: `GET /api/discogs/search` und das MCP-Tool `search_discogs` suchen zusätzlich strukturiert nach `catno`, `label`, `artist`, `release_title`, `year`, `country` und `format`. Die Album-Details enthalten die Identifiers des Releases (Matrix/Runout, Label Code, Rechtegesellschaft).

---

## v1.0.0 (2026-10-21)

- **Erste stabile Version**: Vinyl Tracker verlässt die Beta-Phase. REST-API, MCP-Tools und JSON-Backup (`format_version: 3`) ändern sich ab jetzt nur noch abwärtskompatibel.
- **Geprüft für den Dauerbetrieb**: Update-Hinweis für installierte Apps im echten Betrieb getestet, JSON-Backup auf einer frischen Instanz vollständig wiederhergestellt, Erreichbarkeit per IPv4 und IPv6.
- **Doku**: Vergleich JSON-Backup und Datenbank-Dump (inkl. Sicherung der `.env` für den verschlüsselten Discogs-Token) sowie Betrieb an IPv6-only-Anschlüssen mit IPv4-Proxy in `docs/DEPLOYMENT.md` (`#198`).

---

## v0.14.0 (2026-10-21)

- **Handy: Filter der Sammlung einklappbar (`#194`)**: Am Handy sind Filter, Sortierung und Seitengröße der Sammlung standardmäßig eingeklappt; oben bleiben Suche, eine kompakte Seitenumschaltung und ein Filter-Button mit der Anzahl aktiver Filter. Der Zustand wird im Browser gemerkt.

---

## v0.13.0 (2026-10-21)

- **Handy: Sortieren in der unteren Leiste (`#187`)**: Der Sortier-Modus startet über ein eigenes Kallax-Icon in der unteren Leiste statt über den Button auf der Startseite. Der Scan-Button ist jetzt ein Eintrag wie Start, Sammlung und Profil, gleich groß und im selben Stil.

- **Fix: Neue Version kommt zuverlässig an (`#185`)**: Ist nach einem Update eine neue Version bereit, zeigt die App oben den Hinweis „Eine neue Version ist verfügbar“ mit „Neu laden“. Geprüft wird beim Zurückkehren in die App, ein defekter Service-Worker-Cache lädt automatisch neu. nginx speichert nur noch gehashte Dateien dauerhaft, `index.html`, Service Worker und Icons werden bei jedem Aufruf geprüft.

- **Fix: Homescreen-Icons im neuen Design (`#183`)**: Die PWA-Icons und ein neues `apple-touch-icon` zeigen die rote Platte des Favicons auf dunklem Grund. Bereits installierte Homescreen-Apps übernehmen das Icon erst nach erneutem Hinzufügen.

- **Fix: Eigenes Favicon (`#180`)**: Der Browser-Tab zeigt statt des Angular-Icons eine rote Platte mit weiß-blauem Label im Stil des App-Logos (`favicon.svg`, `favicon.ico` als Fallback). Kopfzeile, Login und Registrierung zeigen dasselbe Logo.

- **Feature: Meistgespielte Interpreten (`#178`)**:
  - **Zweiter Tab**: Der Block „Meistgespielt“ auf der Startseite wechselt zwischen „Alben“ und „Interpreten“; der Zeitraum-Filter gilt für beide.
  - **Rangliste**: Die 10 meistgehörten Interpreten mit Anzahl der Hördurchgänge und gehörten Alben, als Bild eine kleine Collage aus ihren meistgehörten Covern.
  - **Ein Klick** auf einen Interpreten öffnet die Sammlung mit der Suche nach ihm.
  - **API & MCP**: `GET /api/analytics/top-artists`, neues MCP-Tool `get_top_artists`.

---

## v0.12.0 (2026-10-21)

- **Feature: Sortier-Modus auf dem Handy (`#172`)**:
  - **Platte für Platte**: Auf der Startseite (nur am Handy, sobald Regale angelegt sind) startet „Sammlung sortieren“ einen Vollbild-Modus. Du wählst Regal und Startfach (Zeile:Spalte), dann zeigt der Screen nur Cover, Titel, Interpret, das Fach und die Position im Fach („12 / 70“).
  - **Neues Fach**: Gehört die nächste Platte in ein anderes Fach, wird das Fach deutlich hervorgehoben. Am Regalende geht es nahtlos im nächsten Regal weiter, danach folgen die Platten ohne Platz.
  - **Bedienung**: großes „Weiter“, dazu „Zurück“ und „Beenden“; der Bildschirm bleibt beim Sortieren an.
  - **API**: `GET /api/storage/sequence?media=` liefert alle Exemplare eines Mediums in Regal-Reihenfolge mit Lagerplatz und Cover.

- **Feature: Lagerung in Regalen (`#41`, Teil 2)**:
  - **Nach Lagerplatz filtern**: In der Sammlung gibt es den Filter „Lagerplatz“ (Regal, Fach oder „Ohne Platz“). Ein Klick auf ein Fach in der Regal-Übersicht öffnet die Liste mit genau diesen Platten.
  - **Inventurliste**: Neue Druckvorlage, nach Regal und Fach gruppiert, mit Ankreuzfeld je Platte und „Ohne Platz“ am Ende. Der Lagerplatz-Filter gilt auch beim Drucken.
  - **MCP**: Neue Tools `get_record_placement` (wohin gehört die Platte?) und `get_storage_layout` (Regal-Übersicht); `get_user_collection` filtert nach Lagerplatz, `add_to_collection` nennt den Platz und die nötigen Verschiebungen.
  - **Backup**: Das JSON-Backup enthält Lagertypen, Regale und Fachgrenzen (`format_version: 3`). Beim Wiederherstellen werden fehlende Regale ergänzt, vorhandene bleiben unverändert.
  - **API**: `GET /api/collection` mit `storage_unit` (Regal-ID oder `unplaced`) und `compartment`; Druckvorlage `inventory`.

- **Feature: Lagerung in Regalen (`#41`, Teil 1)**:
  - **Regale beschreiben**: In der Sammlung gibt es neben der Liste die Ansicht „Regale“. Dort legst du Lagertypen (Fach-Raster und Discs pro Fach, Vorlagen für IKEA Kallax mit 70 Platten und das IKEA-CD-Regal mit 11 CDs pro Fach) und deine Regale in ihrer Reihenfolge an.
  - **Gleichmäßig verteilt**: Die Sammlung (Künstler A–Z) wird gleichmäßig auf alle Fächer aller Regale verteilt, jedes Fach behält Luft. Doppel-LPs und Boxen belegen so viele Plätze, wie sie Discs haben.
  - **Einsortieren ohne Kettenreaktion**: Neue Platten – per App oder Discogs-Sync – kommen in das Fach, in das sie alphabetisch gehören. Nur wenn ein Fach voll ist, wandern einzelne Platten ins nächste Fach mit Platz.
  - **Wohin damit?**: Nach dem Hinzufügen zeigt der Tracker Regal, Fach (Zeile/Spalte), die Nachbarn und welche Platten umgestellt werden müssen. Tabelle, mobile Liste und Detailansicht zeigen den Lagerplatz.
  - **Übersicht**: Jedes Regal als Raster mit Füllstand und Künstlerbereich je Fach; „Neu verteilen“ mit Vorschau, wie viele Platten das Fach wechseln.
  - **API**: Neue Endpunkte unter `/api/storage` (Lagertypen, Regale, Übersicht, Neu verteilen, Platzierung); `storage` in Sammlung und Platten-Details, `placement` beim Hinzufügen. Migration `10` (neue Tabellen, `record_cache.disc_count`).

- **Feature: Detailansicht vom Dashboard aus (`#166`)**:
  - **Ein Klick genügt**: Einträge in „Zuletzt gehört“ und „Meistgespielte Alben“ öffnen dieselbe Detailansicht wie in der Sammlung – mit Tracklist, Zuständen, Marktwert, Hörverlauf, „Gehört“, „Auf Roon abspielen“ und „Aus Sammlung entfernen“.
  - **Aktuelle Listen**: Nach einem erfassten Hördurchgang, einer Zustandsänderung oder dem Entfernen werden die Dashboard-Listen beim Schließen neu geladen.
  - **Escape schließt die Detailansicht** (auch in der Sammlung); ein offener Lösch-Dialog wird zuerst geschlossen.
  - **API**: `GET /api/analytics/top` liefert zusätzlich die `discogsId` jeder Platte.

- **UX: Kompaktere Mobil-Ansicht (`#165`)**:
  - **Startseite**: „Zuletzt gehört“ ist auf dem Handy eine kompakte Liste mit kleinen Covern wie „Meistgespielte Alben“ (statt großer Kacheln); Abstände von Karten und Spalten sind kleiner. Der Lösch-Button ist auf Touch-Geräten jetzt sichtbar (bisher nur per Hover).
  - **Versionsnummer** erscheint auf dem Handy neben dem Logo.
  - **Sammlung**: Auf dem Handy kompakte Zeilen mit kleinem Cover, Künstler, Jahr, Format, Zustand, Wert und Anzahl Hördurchgänge statt zweispaltiger Kacheln; weniger Rand in Kopfzeile und Liste.
  - Desktop-Ansichten bleiben unverändert.

- **Design: Farbschema „Vinyl“ und Theme ab dem App-Start (`#164`)**:
  - **Theme greift sofort**: Hell, Dunkel oder System gilt jetzt ab dem ersten Laden auf jeder Seite. Bisher wurde es erst beim Öffnen von „Profil“ angewendet – die App wechselte dann scheinbar grundlos ins dunkle Design. Ein kleines Skript setzt das Theme schon vor dem App-Start, damit dunkle Systeme nicht kurz hell aufblitzen.
  - **Warmes dunkles Design**: Braunschwarz statt Dunkelblau für Hintergründe, Karten und Rahmen.
  - **Bernstein als Akzentfarbe** in beiden Modi statt Himmelblau; Texte und Links im hellen Modus in dunklerem Ton (mind. 4,5:1 Kontrast). Auch Login, Registrierung und Scanner nutzen jetzt die Akzentfarbe.
  - **Browserleiste**: `theme-color` passend zum hellen bzw. dunklen Design.

---

## v0.11.0 (2026-10-20)

- **Fix: Große JSON-Backups lassen sich in Produktion einspielen (`#160`)**:
  - **Upload-Limit angehoben**: Der nginx im Frontend-Container ließ für `/api` nur 1 MB zu und lehnte größere Backups mit `413` ab, bevor das Backend sie sah. Er erlaubt jetzt wie das Backend 25 MB (`client_max_body_size 25m`).
  - **Reverse Proxy**: `DEPLOYMENT.md` beschreibt, wie ein vorgeschalteter Proxy (z. B. Nginx Proxy Manager) auf dasselbe Limit gesetzt wird.

- **Feature: Druck-Modul mit Avery-Etiketten und Scan-Liste (`#157`, `#56`)**:
  - **Ein Druck-Dialog für alles**: In der Sammlung druckst du die markierten Platten oder alles, was die aktuellen Filter zeigen; in den Einstellungen die ganze Sammlung. Auswählbar sind Vorlage, Umfang und bei Etiketten das Start-Etikett (`POST /api/print`).
  - **Avery-Etiketten 70 × 37 mm**: 24 QR-Etiketten pro A4-Bogen (Avery Zweckform 6605 / 3474), ohne Überschrift, mit Titel, Künstler und Discogs-ID. Angebrochene Bögen lassen sich ab Etikett 1–24 weiterverwenden.
  - **Keine Etiketten für CDs aus Versehen**: Enthält der Umfang CDs, nennt der Dialog ihre Anzahl und lässt sie beim Etikettendruck standardmäßig aus – die Auswahl muss dafür nicht geändert werden. CDs werden nur gedruckt, wenn „Auch die CDs drucken“ gewählt ist.
  - **Scan-Liste**: Tabelle mit einem QR-Code pro Platte (Künstler, Titel, Jahr, Format, ID) – Hörvorgänge direkt von der Liste scannen; Seitenzahlen und Spaltenköpfe auf jeder Seite.
  - **QR-Karten**: Das bisherige Layout (9 Karten pro Seite) bleibt als Vorlage erhalten.
  - **Hinweis**: Im PDF-Viewer mit 100 % bzw. „Tatsächliche Größe“ drucken. Die Endpunkte `/api/collection/qr-codes/all` und `/selected` entfallen; das Frontend nutzt `POST /api/print`.

- **Feature: Sammlung aus JSON-Backup wiederherstellen (`#102`)**:
  - **Backup einspielen**: In den Einstellungen unter *Datenverwaltung* lässt sich ein JSON-Backup über „Backup wiederherstellen (.json)“ auswählen; nach einer Bestätigung mit der Anzahl der Platten wird es eingespielt (`POST /api/collection/restore`).
  - **Zusammenführen statt Überschreiben**: Es wird nichts gelöscht, und auch mehrfaches Einspielen erzeugt keine Duplikate. Zustände aus dem Backup überschreiben vorhandene Werte, fehlende bleiben erhalten; Platten-Metadaten werden nur ergänzt.
  - **Hör-Historie im Backup**: Das JSON-Backup enthält jetzt pro Platte alle Hör-Zeitstempel (`listen_history`, `format_version: 2`) und stellt damit auch Hörzähler und Statistiken wieder her. Ältere Backups stellen Sammlung und Zustände wieder her, aber keine Hörzähler; ein Hinweis meldet das.
  - **Sicher**: Ungültige Dateien werden mit einer verständlichen Fehlermeldung abgelehnt; die Wiederherstellung läuft in einer Transaktion (alles oder nichts).

- **DevOps: Claude-Code-Setup fürs Projekt (`#153`)**:
  - **Projektleitfaden beim Start geladen**: Neue `CLAUDE.md` im Root bindet `docs/CLAUDE.md` ein.
  - **Projekt-Skills verfügbar**: `.claude/skills/` verweist auf alle Skills in `.agent/skills/` und `.agents/skills/`; `ticket-workflow` und `release-management` beschreiben den aktuellen Ablauf über PRs, Merge nur auf Zuruf und automatische Releases.
  - **Release-Daten automatisch aktuell**: Ein Hook erzeugt `release-info.data.ts` und `release-info.json` nach jeder Änderung an `docs/Release-Info.md` neu.
  - **Projekt-Berechtigungen**: Routine-Befehle für Issues, PRs, CI und Tests sind freigegeben; Wiederherstellung, Deployment und Löschen von Releases fragen nach; Befehle, die Docker-Volumes (und damit die Datenbank) löschen, sind gesperrt.

- **Fix: Kein leerer Abschnitt „Unreleased“ in den Versionshinweisen (`#151`)**:
  - **Aufgeräumte Liste**: Der Abschnitt „Unreleased – In Entwicklung“ erscheint nur noch, wenn er Änderungen enthält – direkt nach einem Release ist er ausgeblendet, auch bei der Suche.

- **Aufgeräumte Seitenleiste (`#148`)**:
  - **Kein doppelter Einstieg mehr**: Das Zahnrad unten in der Desktop-Seitenleiste entfällt; die Einstellungen öffnen sich wie bisher über den Eintrag „Profil“. Die mobile Ansicht bleibt unverändert.
  - **Scanner-Test unter „Profil“**: Ein Test-Scan auf der Einstellungsseite bleibt jetzt auch unter `/profile` auf der Seite, statt zum Dashboard zu springen.

---

## v0.10.1 (2026-10-19)

- **Fix: Formatierung in den Versionshinweisen (`#145`)**:
  - **Lesbare Hervorhebungen**: Fett, kursiv und Code aus der Release-Info werden im Tab „Versionshinweise“ formatiert dargestellt statt als `**`- und Backtick-Zeichen; Links erscheinen mit ihrem Text.
  - **Sicher ohne HTML**: Neue Pipe `inlineMarkdown` zerlegt den Text in Abschnitte, die das Template als Elemente rendert – kein `innerHTML`, keine neue Abhängigkeit.

- **Fix: Versionsanzeige im Tab „Versionshinweise“ (`#143`)**:
  - **Korrekte Version**: Das Badge im Einstellungs-Tab „Versionshinweise“ zeigte seit v0.8.0 eine veraltete Version.
  - **Eine Quelle für alle Versionsanzeigen**: Kopfleiste, Login, Registrierung und Versionshinweise lesen `APP_VERSION`, das `scripts/sync-release-info.js` aus `frontend/package.json` erzeugt; `release.sh` ersetzt keine Versionen mehr in Komponenten. Ein Unit-Test prüft, dass `APP_VERSION` zur `package.json` passt.

---

## v0.10.0 (2026-10-19)

- **Betrieb: Datenbank-Backup-Skript (`scripts/backup_db.sh`, `#139`)**:
  - **Geprüfte Backups**: `pg_dump` im Custom-Format aus dem laufenden PostgreSQL-Container, Prüfung per `pg_restore --list` auf alle Kerntabellen, atomares Schreiben (keine halben Dateien).
  - **Aufbewahrung**: Backups älter als 14 Tage werden automatisch gelöscht (`BACKUP_RETENTION_DAYS`); geeignet für nächtliche Cron-Jobs.
  - **Wiederherstellung**: `--restore <datei>` mit Sicherheitsabfrage, stoppt das Backend vorher.
  - **Automatisch vor Updates**: `deploy_proxmox.sh` sichert die Datenbank vor jedem Update und bricht bei einem fehlgeschlagenen Backup ab (`SKIP_DB_BACKUP=1` zum Überspringen); die Fallback-`.env` des Skripts setzt `CORS_ALLOW_CREDENTIALS=true`.

- **Dokumentation an den aktuellen Stand angeglichen (`#137`)**:
  - **Agent-Skills korrigiert**: Migrations-Skill nutzt die sqlx-Namenskonvention (`10_…sql` statt `V10__…`), Dependency-, Pipeline- und Ticket-Skills nennen Angular 22, Vitest und kein `--legacy-peer-deps` mehr.
  - **arc42 für das Rust-Backend neu gefasst**: Bausteinsicht (Routes/Services/Clients), Sicherheit, Validierung, Fehlerbehandlung, Logging und Delivery ohne Spring-/Java-Altlasten.
  - **Vollständige Konfigurationsreferenz** aller Backend-Umgebungsvariablen im README; `CORS_ALLOW_CREDENTIALS` einheitlich `true`.
  - **Deployment-Anleitung**: Hinweise zu `TRUSTED_PROXIES` hinter Reverse Proxies, aktueller Runner-Aufbau (Hetzner, ARM64), wirkungslose Spring-Variablen entfernt.
  - **Versionen**: MCP-Server auf `0.9.0` angeglichen, `release.sh` hebt künftig alle Cargo-Manifeste an; CI testet gegen PostgreSQL 16 wie die Compose-Dateien.

- **Frontend: Unit-Tests mit Vitest statt Karma/Jasmine (`#134`)**:
  - **Neuer Test-Runner**: Angular-Builder `@angular/build:unit-test` mit Vitest und `jsdom` – Unit-Tests laufen ohne Browser; alle 227 Tests migriert ([ADR-0018](adr/0018-frontend-unit-tests-mit-vitest.md)).
  - **Coverage-Gate unverändert streng**: ≥ 80 % für Statements, Branches, Functions und Lines, jetzt direkt in `angular.json` konfiguriert.
  - **Saubere Abhängigkeiten**: `--legacy-peer-deps` aus Dockerfile und CI entfernt; Karma-/Jasmine-Pakete entfernt; die CI installiert für Unit-Tests keinen Chrome mehr.

- **MCP Server: Gemeinsame API-Typen mit dem Backend – fünf Tools repariert (`#131`)**:
  - **Behobene Fehler**: `sync_collection` und `add_to_collection` meldeten trotz erfolgreichem Sync einen Fehler; `get_top_records`, `get_collection_value` sowie die Ressourcen `vinyl://stats/overview` und `vinyl://collection/value` schlugen beim Einlesen der Backend-Antwort fehl; `scan_barcode` verlor die erkannte Platte und die Discogs-Vorschläge.
  - **Neue Crate `vinyl-api-types`** (`backend/crates/vinyl-api-types`): Backend und MCP-Server nutzen dieselben Request-/Response-Typen; Vertragstests schreiben das JSON-Format der API fest. Das API-Format selbst bleibt unverändert.
  - **Vertragstests im MCP-Server** gegen einen Mock-Backend-Server mit echten Backend-Antworten.
  - ⚠️ **MCP-Binary und Backend müssen aus derselben Version stammen.**

- **Backend: Datenbank-Migrationen mit `sqlx::migrate` (`#128`)**:
  - **Ein DB-Stack statt zwei**: Migrationen laufen über `sqlx::migrate` und den bestehenden Connection-Pool; `refinery` und `tokio-postgres` entfallen ([ADR-0017](adr/0017-datenbank-migrationen-mit-sqlx-migrate.md)).
  - **Automatische Übernahme bestehender Datenbanken**: Beim ersten Start wird der Stand aus `refinery_schema_history`, `flyway_schema_history` oder per Schema-Erkennung nach `_sqlx_migrations` übernommen – ohne bereits angewendete Migrationen erneut auszuführen. Die Alt-Tabellen bleiben erhalten.
  - **Schutz vor parallelen Läufen**: Migrationen laufen unter PostgreSQL-Advisory-Lock.
  - **Neue Dateinamen**: `backend/migrations/<n>_<name>.sql` (statt `V<n>__<name>.sql`).
  - ⚠️ **Vor dem Update empfohlen**: Datenbank-Backup per `pg_dump`.

- **CI-Sicherheit: Actions auf Commit-SHAs gepinnt & Dependabot (`#125`)**:
  - **Lieferketten-Schutz**: Alle GitHub Actions in `ci.yml` und `release.yml` sind auf vollständige Commit-SHAs gepinnt (Release-Tag als Kommentar). Ein umgehängter Tag kann so keinen fremden Code mehr auf den Self-hosted-Runnern ausführen.
  - **Automatische Updates**: Dependabot (`.github/dependabot.yml`) schlägt wöchentlich gruppierte Action-Updates gegen `develop` vor.

- **Backend-Robustheit: Request-Timeouts & Graceful Shutdown (`#123`)**:
  - **Zweistufige Request-Timeouts**: Standard-Anfragen werden nach `REQUEST_TIMEOUT_SECS` (Default 30 s) abgebrochen, lang laufende Operationen (Discogs-Sync, Preis-Refresh, Export, QR-PDF) erst nach `LONG_REQUEST_TIMEOUT_SECS` (Default 300 s, abgestimmt auf nginx). Überschreitungen liefern HTTP 503 als `ProblemDetail`.
  - **Graceful Shutdown**: Bei `SIGTERM`/`Ctrl+C` nimmt das Backend keine neuen Verbindungen mehr an und beendet laufende Anfragen sauber; `stop_grace_period: 30s` in den Produktions-Compose-Dateien.

- **Security: Fälschungssicheres Auth-Rate-Limiting & gehärtete Produktions-Ports (`#121`)**:
  - **Keine Umgehung per Header-Spoofing mehr**: `X-Forwarded-For` / `X-Real-IP` werden nur noch ausgewertet, wenn die Anfrage von einem vertrauenswürdigen Proxy (`TRUSTED_PROXIES`, CIDR-Liste) stammt. `X-Forwarded-For` wird von rechts nach links ausgewertet, vom Client vorangestellte Adressen werden ignoriert ([ADR-0016](adr/0016-vertrauenswuerdige-proxies-fuer-client-ip-ermittlung.md)).
  - **Eigenes Kontingent pro Client**: Das Backend ermittelt die TCP-Peer-Adresse (`ConnectInfo`), statt alle Anfragen ohne Forwarding-Header einem gemeinsamen `127.0.0.1`-Bucket zuzuordnen.
  - **Backend & Datenbank nur noch lokal erreichbar**: In `docker-compose.prod.yml` und `docker-compose.registry.yml` sind Port `8080` und `5432` nur noch auf `127.0.0.1` gebunden; externer Zugriff ausschließlich über nginx.

- **Roon Multi-Room Audio: Dynamische Zonenauswahl beim Abspielen (`#67`)**:
  - **Interaktiver Zonen-Split-Button**: Der Abspiel-Button im Record-Detail-Modal bietet nun ein Dropdown zur Auswahl aller im Roon Core aktiven Audiozonen (z. B. Wohnzimmer, Büro, Kopfhörer) inklusive aktuellem Wiedergabestatus.
  - **Intelligente Vorbelegung & Session-Memory**: Automatische Vorauswahl der in den Benutzereinstellungen hinterlegten Standard-Zone sowie temporäres Merken der zuletzt gewählten Zone in der Browser-Sitzung (`sessionStorage`).
  - **Backend-Routing**: Zuverlässige Weiterleitung der gewählten `zone_id` an `POST /api/roon/play` mit nahtlosem Fallback auf die Standard-Zone.
  - **Vollständige Lokalisierung**: Alle neuen UI-Elemente und Meldungen sind in Deutsch und Englisch verfügbar (`LanguageService`).

- **MCP Server: Unterstützung für Ressourcen (`vinyl://`), Prompts und Sammlungs-Export (`#108`)**:
  - **Tool `export_collection`**: Neues MCP-Tool für KI-Assistenten zum Exportieren der kompletten Vinyl- und CD-Sammlung im strukturierten Format (`json` oder `csv`).
  - **MCP-Ressourcen (`vinyl://`)**:
    - `vinyl://collection/summary`: Aggregierte Kennzahlen zu Gesamtbestand, Formatverteilung (Vinyl vs. CD), ungespielten Alben und Top-Genres.
    - `vinyl://collection/value`: Schätzwerte des Sammlungsmarktwerts (Minimum, Median, Maximum) via Discogs Marketplace.
    - `vinyl://stats/overview`: Überblick über jüngste Hör-Events und meistgespielte Alben.
  - **MCP-Prompts**:
    - `recommend_record`: Interaktive Prompt-Vorlage zur kuratierten Albenempfehlung basierend auf Wunsch-Genre und Stimmung.
    - `grading_audit`: Geführter Workflow zur Überprüfung und Einstufung unbewerteter Alben nach Goldmine-Kriterien (Mint bis Poor).
  - **Protokoll-Fähigkeiten**: Volle Deklaration der Server-Capabilities für Tools, Resources und Prompts via `rmcp` SDK.

- **Qualitätssicherung & CI: Enforce >= 80% Testabdeckung für Rust-Backend (`#111`)**:
  - **Verbindliches Coverage-Gate**: Integration von `cargo-llvm-cov` in die CI-Pipeline (`.github/workflows/ci.yml`) mit dem Schwellenwert `--fail-under-lines 80`. Fällt die Zeilenabdeckung unter 80 %, schlägt der Workflow `backend-test` fehl.
  - **Umfassende Testausweitung**: Steigerung der Rust-Zeilenabdeckung von 66,8 % auf **81,04 %** durch umfassende Unit- und Integrationstests für Discogs-Client-Endpunkte, `CollectionSyncService`, `ScanService` (QR-Formate, Barcode-Fallbacks, Collection-Matching) und `RecordService` (CRUD, Zustandseinstufung, Preisschätzungen).
  - **Regel-Aktualisierung**: Verankerung des Mindestschwellenwerts von 80 % in `.agent/rules/quality_standards.md`.

- **Design & Typografie: Umstellung auf Google Font Inter Tight**:
  - **Neue UI-Typografie**: Umstellung der primären serifenlosen Schriftfamilie (`--font-sans`) von *Outfit* auf *Inter Tight* (Schriftschnitte 300, 400, 500, 600, 700) in `index.html` und `styles.css`.
  - **Bessere Informationsdichte**: Die kompaktere Laufweite von *Inter Tight* verbessert die Lesbarkeit und Platzausnutzung in Albenlisten, Tabellen und Metadaten-Badges.

- **Tooling & Dev-Ops: Auto-Reconnect für Dozzle Log Viewer (`scripts/open_dozzle.sh`)**:
  - **Automatischer Reconnect**: Kontinuierliche Überwachungsschleife, die Verbindungsabbrüche, SSH-Terminierungen oder Socket-Timeouts im Hintergrund erkennt und den SSH-Tunnel zu Dozzle (`localhost:8888`) ohne Benutzereingriff automatisch neu aufbaut.
  - **Verbindungs-Keepalive**: Konfiguration von `ServerAliveInterval=10`, `ServerAliveCountMax=2`, `TCPKeepAlive=yes` und `ExitOnForwardFailure=yes` zur schnellen Erkennung toter TCP-Verbindungen (z. B. nach Standby / Ruhezustand).
  - **Aktiver Health-Probe & Stale-Socket-Bereinigung**: Automatische Erkennung und Bereinigung blockierter / toter Altprozesse sowie neues Diagnoseflag `--status`.

- **Methodik & Entwicklung: Einführung von OpenSpec für Spec-Driven Development (SDD)**:
  - **OpenSpec-Integration (`openspec/`)**: Etablierung des `@fission-ai/openspec`-Frameworks zur strukturierten Vorab-Spezifikation und Planung von Features via `proposal.md`, Delta-Spezifikationen (`specs/`) und Checklisten (`tasks.md`).
  - **Native Antigravity-Unterstützung**: Automatisch generierte Agenten-Workflows (`.agents/workflows/`) und Skills (`.agents/skills/`) zur Unterstützung von `/opsx-propose`, `/opsx-apply` und `/opsx-archive`.
  - **Initiale System-Baseline**: Festhaltung von 5 Domänen-Spezifikationen (`collection`, `market-valuation`, `scanner`, `roon`, `mcp`) als lebender Source of Truth.
  - **CLI-Wrapper (`scripts/opsx.sh`)**: Lokales Hilfsskript zur komfortablen Ausführung von OpenSpec-Befehlen.

- **Tooling & Dev-Ops: CI Pipeline-Healer & Watchdog (`scripts/watch_pipeline.sh`)**:
  - **Automatisierte CI-Überwachung**: Kontinuierliches oder bedarfsgesteuertes Monitoring aller GitHub Actions Runs via GitHub CLI (`gh run list`) mit OS-Benachrichtigungen bei Fehlschlägen.
  - **Automatisierte Log-Diagnose**: Direkte Extraktion fehlerhafter Steps und Fehlermeldungen via `gh run view <ID> --log-failed` (Option `--heal [ID]`).
  - **Self-Healing Agent Skill (`.agent/skills/pipeline-healer/`)**: Standardisierter Agenten-Leitfaden zur automatischen Klassifikation, lokalen Reproduktion und Behebung von Fehlern in den Bereichen Rust-Formatting, Clippy-Lints, Unit-/Integrationstests, Coverage-Gate (< 80%), Angular Karma Tests und Production-Builds inklusive Re-Run-Validierung.
  - **Architektur-Entscheidung**: Dokumentiert in ADR-0015.

- **Architektur-Dokumentation: Einführung von Architecture Decision Records (ADRs)**:
  - **Neues ADR-Verzeichnis (`docs/adr/`)**: Etablierung eines standardisierten Formats (MADR / Nygard) zur transparenten Nachvollziehbarkeit wesentlicher Architekturentscheidungen inklusive Vorlage.
  - **Umfassende Dokumentation (ADR-0001 bis ADR-0015)**: Festhaltung von 15 Kernentscheidungen bezüglich Rust-Backend-Migration, Angular 22 Frontend, nativem Rust MCP Server, AEAD AES-256-GCM Kryptografie, direkter Roon MOO/WebSocket Integration, Rust-Testabdeckungsprüfung (`cargo-llvm-cov`), Hardware-Scanner-Integration (HID Keyboard Wedge), zustandsbasierter Goldmine-Marktwertermittlung, natürlicher Kallax-Sortierung, serverseitiger Vektor-PDF-Generierung (`printpdf`), dreiteiliger Export-Strategie (CSV, JSON, PDF), SSRF-geschütztem Image-Proxy, Multi-Arch-Container-Builds (`cargo-chef` & `$BUILDPLATFORM`), Spec-Driven Development via OpenSpec (ADR-0014) sowie dem CI-Pipeline-Healer & Watchdog (ADR-0015).
  - **Regel- & Workflow-Verankerung**: ADRs sind ab sofort fester Bestandteil der Projektregeln (`.agent/rules/documentation_standards.md`), des Ticket-Workflows (`.agent/skills/ticket-workflow/`) und des neuen Skills `adr-management`.
  - **Synchronisation**: Verknüpfung in `README.md` und `docs/arc42.md` (Kapitel 9).

- **MCP-Server Erweiterung: Zustandseinstufung, Marktpreis-Refresh & Roon-Status (`#107`)**:
  - **`update_record_condition`**: Neues MCP-Tool zur Aktualisierung der Goldmine-Zustandseinstufung von Tonträger und Cover (`media_condition`, `sleeve_condition`) mit automatischer Discogs-Synchronisation (`PATCH /api/records/{id}/condition`).
  - **`refresh_collection_prices`**: Neues MCP-Tool zum gezielten oder vollständigen Aktualisieren geschätzter Marktpreise (Min, Median) der Sammlung via Discogs (`POST /api/collection/prices/refresh`).
  - **`get_roon_status`**: Neues MCP-Tool zur Detailabfrage des Roon-Integrationsstatus (Verbindung, Pairing, Core-Name, Host/Port, aktive Zone und Zonenauswahl).
  - **Tools-Synchronisation & Tests**: Erweiterung der Testsuite auf 22 registrierte MCP-Tools sowie Aktualisierung der Dokumentation.

- **MCP-Server Erweiterung: Sammlungs-Management & Roon-Zonenerkennung (`#106`)**:
  - **`add_to_collection`**: Neues MCP-Tool zur direkten Aufnahme von Alben via Discogs-Release-ID in die lokale Sammlung inklusive automatischem Discogs-Abgleich (`POST /api/collection/releases/{release_id}`).
  - **`log_record_listen`**: Neues MCP-Tool zum direkten Protokollieren von Hör-Events anhand der internen Record-ID oder Discogs-Release-ID (`POST /api/records/{id}/listen`), ohne Barcode-Synthetisierung.
  - **`get_roon_zones`**: Neues MCP-Tool zur Abfrage verfügbarer aktiver Roon-Audiozonen und Ausgaberäume (`GET /api/roon/zones`) für gezieltes Multi-Room-Playback.
  - **Tools-Synchronisation & Tests**: Ergänzung von `remove_from_collection`, `add_to_collection`, `log_record_listen` und `get_roon_zones` in der Tool-Registrierungs-Testsuite (19 registrierte Tools) sowie Dokumentation in `mcp/README.md`.

---

## v0.9.0 (2026-10-18)

- **Major Upgrade: Frontend-Migration auf Angular 22 (`#73`)**:
  - **Framework-Upgrade**: Erfolgreiche Aktualisierung der gesamten Angular-Suite (`@angular/core`, `@angular/common`, `@angular/compiler`, `@angular/forms`, `@angular/router`, `@angular/service-worker`, `@angular/cli`, `@angular/build`) von Version 19.2 auf Angular 22.2.3.
  - **Build- & Tooling-Modernisierung**: Umstellung auf den neuen `@angular/build` Application Builder mit Vite/esbuild Integration sowie TypeScript ~6.0.3.
  - **Node.js-Upgrade**: Aktualisierung der Entwicklungsumgebung und Docker-Container-Basis auf Node.js 24 (`node:24-alpine`) gemäß Angular 22 Mindestanforderungen.
  - **Change Detection & Reactivity**: Übernahme optimierter Change-Detection-Strategien (`ChangeDetectionStrategy.Eager`), verbesserter Signal-Reaktivität und Bereinigung redundanter `CommonModule`-Imports.
  - **Tests & Qualität**: Alle 224 Karma-Unit-Tests und alle 12 Playwright End-to-End-Tests wurden auf Angular 22 validiert und bestehen fehlerfrei.

- **Kompaktes Leaderboard-Layout für meistgespielte Alben (`#103`)**:
  - **High-Density Zeilen-Design**: Die Zeilenhöhe in `TopRecordsComponent` wurde um über 50 % reduziert (von ca. 85px auf ca. 40px), wodurch das Dashboard deutlich kompakter wird und nachfolgende Widgets wie „Kürzlich gehört“ direkt im sichtbaren Bereich (First Fold) liegen.
  - **Rank-Badges & Subtiler Fortschrittsbalken**: Medaillen-Kennzeichnungen (1, 2, 3) für die Top 3, 38×38px Cover-Thumbnails und dezente relative Füllbalken direkt im Zeilen-Hintergrund, die ohne vertikalen Platzverlust die relative Spielhäufigkeit visualisieren.
  - **Standardmäßige Top-5-Ansicht mit Toggle**: Standardmäßig werden die Top 5 angezeigt, mit einem Button zum einfachen Auf- und Zuklappen („Mehr anzeigen (X)“ / „Weniger anzeigen“) inklusive vollständiger i18n-Unterstützung (`stats.showMore`, `stats.showLess`).
  - **Tests**: Neue eigenständige Unit-Test-Suite `top-records.component.spec.ts`.

- **Vollständiges Sammlungs-Backup & Versicherungs-Export (CSV, JSON, PDF) (`#42`)**:
  - **Export-Formate**:
    - **CSV-Export**: RFC-4180-konformer tabellarischer Export aller Tonträger mit Metadaten (Interpret, Albumtitel, Veröffentlichungsjahr, Format, Genres, Discogs-ID, Schätzwert/Medianpreis, Hinzugefügt am, Media-/Sleeve-Zustand, Hörzähler und letztes Spieldatum).
    - **JSON-Backup**: Vollständiges maschinenlesbares Backup der Sammlung inklusive Metadaten (`exported_at`, `username`, `total_records`, `total_estimated_value` und Release-Details).
    - **PDF-Katalog & Versicherungs-Dokumentation**: Hochwertiger, druckfertiger Sammlungs- und Versicherungskatalog mit Bewertungs-Zusammenfassungsbanner (Gesamtwert, Datumsstempel, Eigentümer), strukturierter Kartenansicht mit Cover-Artwork (inkl. stilisiertem Vektor-Vinyl-Fallback) sowie Goldmine-Zustandsbewertungen und Discogs-Preisen.
  - **REST-API**: Neuer Endpunkt `GET /api/collection/export?format=csv|json|pdf` mit Unterstützung sämtlicher Filter-, Such- und Sortierparameter (`search`, `genre`, `year`, `category`, `sort`, `sort_order`).
  - **Frontend UI & Einstellungen**: Neuer Bereich „Sammlung exportieren“ in den Einstellungen unter Datenverwaltung zum direkten Herunterladen von CSV-, JSON- und PDF-Exporten mit Ladeindikator und Fehlerbehandlung.
  - **Tests**: Umfassende Unit- und Integrationstests im Backend (`export_service.rs`, `backend/tests/collection_tests.rs`) und Frontend (`settings.component.spec.ts`, `collection-toolbar.component.spec.ts`, `collection.component.spec.ts`).

- **Entfernung der Statistik-Seite & Bereinigung der Navigation (`#39`)**:
  - **Navigation & Routing**: Route `/statistics` sowie die Navigationslinks in der Desktop-Sidebar (`SidebarComponent`) und der mobilen Navigation (`BottomNavComponent`) wurden entfernt.
  - **Mobiles Layout**: `BottomNavComponent` wurde für ein harmonisches 4-Elemente-Layout (Home, Sammlung, QR-Scan, Profil) mit `justify-around` optimiert.
  - **Code-Bereinigung**: Löschung von `StatisticsComponent` inklusive Test-Suite sowie Bereinigung ungenutzter Lokalisierungsschlüssel in Deutsch und Englisch (`nav.stats`, `stats.*`), unter Beibehaltung von `stats.topPlayed` für das Dashboard.

- **Sicherheits-Härtung: JWT_SECRET Fail-Fast, sichere Cookie-Attribute & Rate-Limiting (`#100`)**:
  - **Fail-Fast Konfigurationsprüfung**: Backend-Start bricht sofort mit klarer Fehlermeldung ab, wenn `JWT_SECRET` kürzer als 32 Zeichen ist oder in einer Produktionsumgebung (`APP_ENV=production`) der unsichere Standard-Entwicklungsschlüssel verwendet wird.
  - **Konfigurierbare & gehärtete Cookie-Attribute**: Vollständige Unterstützung von `AUTH_COOKIE_NAME`, `AUTH_COOKIE_MAX_AGE_SECONDS`, `AUTH_COOKIE_SECURE`, `AUTH_COOKIE_SAME_SITE`, `AUTH_COOKIE_PATH` und `AUTH_COOKIE_DOMAIN`. In Produktionsumgebungen ist das `Secure`-Flag standardmäßig aktiv. Authentifizierungs-Middleware und Logout synchronisieren Cookie-Namen und Attribute dynamisch.
  - **IP-basiertes Rate-Limiting für Auth-Routen**: Öffentliche Authentifizierungs-Endpunkte (`POST /api/users/login`, `POST /api/users/register`, `POST /api/users/reset-password`) sind mittels `governor` gegen Brute-Force-Angriffe geschützt (`AUTH_RATE_LIMIT_FOR_PERIOD`, Standard: 10 Anfragen/Minute pro IP). Bei Überschreitung wird strikt HTTP `429 Too Many Requests` mit RFC 7807 Problem-Details zurückgegeben.
  - **Tests**: Neue Unit-Tests für Konfigurationsvalidierung und Integrationstests für Cookie-Attribute und Rate-Limiting in `backend/tests/auth_tests.rs`.

- **Sicherheits-Upgrade: Moderne AEAD-Kryptografie & Login-Absicherung (`#101`)**:
  - **AES-256-GCM & PBKDF2-HMAC-SHA256**: Umstellung des `CryptoService` von veraltetem CBC/SHA1 auf moderne authentifizierte Verschlüsselung (AES-256-GCM mit 96-Bit-Nonce und 128-Bit-Auth-Tag) sowie 100.000 PBKDF2-Iterationen nach BSI-/OWASP-Vorgaben.
  - **Transparente Migration bestehender Tokens**: Vollständige Abwärtskompatibilität für bereits verschlüsselte Tokens in der Datenbank. Neu gespeicherte Tokens erhalten das moderne Format mit `v2:`-Präfix.
  - **Entfernung des Klartext-Passwort-Fallbacks**: Der Entwicklungs-Fallback für unverschlüsselte Passwörter in `UserService::login` wurde restlos entfernt; Passwörter werden strikt per BCrypt verifiziert.
  - **Tests**: Umfassende Roundtrip-, Tampering- und Abwärtskompatibilitätstests in `crypto_service` und Integrationstests in `auth_tests.rs`.

- **Sicherheits-Fix: Verifikation beim Passwort-Reset (`#99`)**:
  - **Identitätsnachweis & Account-Schutz**: Unauthentifizierte Aufrufe von `POST /api/users/reset-password` erfordern nun zwingend einen gültigen Nachweis der Inhaberschaft (entweder das hinterlegte Discogs-Token oder das bisherige Passwort). Unberechtigte Anfragen ohne passenden Token werden mit `401 Unauthorized` abgewiesen.
  - **Keine automatische Session-Ausstellung**: Beim Passwort-Reset wird kein Login-JWT mehr automatisch ausgestellt oder per Cookie gesetzt, sondern eine explizite Neuanmeldung am Login-Formular verlangt.
  - **Frontend UI / UX**: `ForgotPasswordComponent` verarbeitet RFC 7807 Problem-Details sauber, zeigt Toast-Feedback an und leitet den Nutzer nach erfolgreichem Reset zur Neuanmeldung.
  - **Tests**: Ausführliche Integrationstests im Backend (`test_reset_password_flow` in `auth_tests.rs`) und Unit-Tests im Frontend (`forgot-password.component.spec.ts`).

- **Natürliche Künstlersortierung & Regal-Inventur-Abgleich (`#98`)**:
  - **Artikel-Normalisierung**: Bands mit führendem englischen Artikel „The “ (*The Beatles*, *The Alan Parsons Project*, *The Clash*, etc.) werden natürlich unter ihrem Stamm-Namen einsortiert (*The Beatles* unter **B**, *The Alan Parsons Project* unter **A**). Der Anzeigename bleibt unverändert erhalten.
  - **Collation für Punkt-Abkürzungen**: Durch zielgerichtete `COLLATE "C"`-Sortierung werden Punkt-Abkürzungen wie *A.R. & Machines* strikt vor nachfolgenden Buchstaben-Namen wie *Adele* platziert, exakt wie im Kallax-Inventarverzeichnis.
  - **Sekundäre Chronologische Sortierung**: Bei gleichem Interpreten erfolgt die Sortierung chronologisch aufsteigend nach Veröffentlichungsjahr (`release_year ASC NULLS LAST, title ASC`).
  - **Sammlung & QR-Code PDF-Export**: Die Sortierlogik ist konsistent in der Sammlungs-API (`CollectionQueryService`) und beim A4-PDF-Etikettendruck (`QrPdfService`) verankert.

- **Platten aus der Sammlung entfernen / löschen (`#97`)**:
  - **Frontend UI / UX**: Neuer Aktionsbutton „Aus Sammlung entfernen“ im Album-Detail-Modal (`RecordDetailModalComponent`) mit Bestätigungsabfrage vor dem Löschen, Toast-Feedback und reaktiver Aktualisierung der Sammlungsliste ohne Neuladen.
  - **Internationalisierung (i18n)**: Vollständige Unterstützung in Deutsch und Englisch im `LanguageService` (`collection.removeFromCollection`, `collection.deleteConfirmTitle`, `collection.deleteConfirmMessage`, etc.).
  - **Backend REST-API**: Neuer Endpunkt `DELETE /api/collection/releases/{release_id}` (mit optionalem `instanceId`-Parameter) zum Entfernen aus der Tabelle `collection_item` unter Beibehaltung der Scrobble-Historie (`listen_event`).
  - **Discogs-API Integration**: Automatischer Aufruf zum Löschen der Instanz aus Folder 0 auf Discogs (`DELETE /users/{username}/collection/folders/{folder_id}/releases/{release_id}/instances/{instance_id}`).
  - **MCP-Server**: Neues Tool `remove_from_collection` im Vinyl-Tracker MCP-Server zur Steuerung über KI-Assistenten.
  - **Tests**: Umfassende Unit- und Integrationstests im Backend (`backend/tests/collection_tests.rs`) und Frontend (`record-detail-modal.component.spec.ts`, `collection.component.spec.ts`).

---

## v0.8.1 (2026-10-15)

- **Backend Startup & Datenbankverbindungs-Resilienz**:
  - Robuste Verbindungs-Retry-Schleife mit konfigurierbarem Backoff in `run_migrations` zur Verhinderung von Crash-Loops, falls PostgreSQL beim Hochfahren einige Sekunden benötigt.
  - Sicheres Logging des Verbindungsziels (`sanitize_db_url` mit maskiertem Passwort) und detaillierte Ausgabe der Root-Cause-Fehler (z. B. OS Connection Refused, DNS-Fehler) beim Start.
  - Automatische Bereitstellung eines Symlinks `docker/.env -> ../.env` in `scripts/deploy_proxmox.sh`, damit Docker Compose Umgebungsvariablen unabhängig vom Ausführungsverzeichnis stets zuverlässig auflöst.

---

## v0.8.0 (2026-10-15) – Rust Backend & Architektur-Upgrade

- **Vollständige Migration auf Rust-Backend & Ablösung von Java (`#82`, `#90`)**:
  - Vollständiger Ruhestand des bisherigen Spring Boot / Java Backends zugunsten einer hochperformanten, ressourcensparenden Rust-Architektur (Edition 2024, Axum 0.8, Tokio 1.x, SQLx 0.8).
  - **Authentifizierung & Sicherheit (`#84`)**: Nahtloser Login bestehender Accounts, BCrypt-Passwort-Hashing, stateless JWT und sichere AES-256-Verschlüsselung sensibler Discogs-Tokens.
  - **Katalog & Synchronisation (`#85`, `#86`, `#88`)**: Vollständige Discogs-Synchronisation, Multi-Facetten-Filterung, Bild-Proxy mit SSRF-Schutz und automatische Marktwert-Ermittlung nach Goldmine-Standard.
  - **Scanning & Abspiel-Historie (`#87`)**: Barcode- und QR-Code-Scanning mit Heuristiken für Hardware-Scanner und lückenlose Wiedergabe-Historie.
  - **PDF-Etikettendruck (`#89`)**: Gestochen scharfe Vektor-QR-Codes und ressourceneffizienter A4-Etikettendruck via `printpdf`.
  - **Roon Audio-Integration (`#90`)**: Automatische Erkennung des Roon Core im Netzwerk (SOOD) und direkte Album-Wiedergabe auf ausgewählten Audio-Zonen via WebSocket.
  - **DevOps & Container**: Schlankes Multi-Stage Docker-Image (< 40 MB) mit `cargo-chef`, optimierte CI/CD-Pipeline und Refinery-Datenbankmigrationen mit Flyway-Kompatibilität.

---

## v0.7.0 (2026-10-14)

- **Dashboard & Statistik: Wert der Sammlung in Euro (€) & einheitliche Formatierung (`#32`)**:
  - Umstellung der Sammlungsbewertung auf Discogs API-Ebene via `curr_abbr=EUR` in `DiscogsApiClient.java`.
  - Robuste Währungsnormalisierung und Unterstützung europäischer sowie US-amerikanischer Zahlenformate im Backend-Parser `DiscogsDto.ValueData`.
  - Dashboard- und Statistik-Widget: Anzeige aller Werte (Median, Minimum, Maximum) in Euro (€) mit Währungssymbol nach der Zahl (z. B. `Min: 6.405 € / Max: 23.112 €`) unter Berücksichtigung lokalisierter Tausendertrennzeichen.
- **Profil & Einstellungen: Neuer Abschnitt „Changes / Release-Notes“ (`#79`)**:
  - Neuer Bereich in den Einstellungen mit strukturierter Anzeige der Release-Historie, Features, Fixes und Meilensteine basierend auf `docs/Release-Info.md`.
  - Interaktives Accordion mit automatischer Hervorhebung der aktuellen App-Version, Live-Volltextsuche über alle Versionen und Änderungen hinweg sowie „Alle ausklappen / Alle einklappen“-Steuerung.
  - Automatisierte Daten-Synchronisation via `scripts/sync-release-info.js` zur statischen Bereitstellung (`release-info.data.ts`) ohne Netzwerk-Latenz.
  - Vollständige Lokalisierung in Deutsch und Englisch via `LanguageService`.
- **Docker Build-Optimierung & Multi-Arch Beschleunigung (`#72`)**:
  - Umstellung im [`frontend/Dockerfile`](file:///Users/opolm/develop/AntiGrafity/frontend/Dockerfile) von `npm install` auf `npm ci --legacy-peer-deps` für deterministische, reproduzierbare und performante Paketinstallationen ohne Lockfile-Abweichungen.
  - Beschleunigung von Multi-Arch-Builds via `FROM --platform=$BUILDPLATFORM node:20-alpine AS build`: Die rechenintensive Angular-Kompilierung läuft nun nativ auf dem Host-Runner, wodurch die langsame QEMU-Software-Emulation entfällt und die Build-Zeiten in der CI-Pipeline drastisch verkürzt werden.
- **DevOps / Runner-Tooling: Dozzle SSH-Tunnel & Launcher Script (`scripts/open_dozzle.sh`)**:
  - Ermöglicht den schnellen Verbindungsaufbau zum Dozzle Log-Viewer auf dem CI-Runner-Server (`root@2.31.34.79:8888`).
  - Öffnet das Dashboard automatisch in einem separaten, minimalistischen Browser-Fenster im App-Modus (Chrome/Brave/Edge `--app`).
  - Verhindert Port-Kollisionen bei bereits aktiven Verbindungen und bietet `--stop`- bzw. `--restart`-Optionen.

---

## v0.6.1 (2026-10-14)

- **Fix: Erhöhung der Proxy-Timeouts & Fail-Fast bei Discogs-Sync**:
  - Setzt `proxy_connect_timeout 60s`, `proxy_send_timeout 300s` und `proxy_read_timeout 300s` im internen Frontend-Nginx zur Vermeidung von 504 Gateway Timeouts bei umfangreichen Sammlungs-Synchronisationen.
  - Konfiguriert explizite HTTP-Timeouts (10s Connect, 25s Read) für Spring `RestClient` und reduziert den Discogs RateLimiter `timeoutDuration` auf 10s, sodass Album-Detailabfragen während laufender Sync-Vorgänge sofort auf lokale Datenbank-Einträge zurückgreifen statt zu blockieren.
  - Ergänzt `crossorigin="use-credentials"` am Web-Manifest-Link in `index.html` zur Vermeidung von 401-Fehlern hinter Nginx Proxy Manager Access Lists.
- **Fix: Deaktivierung von OCI Provenance Attestations im Docker-Build**:
  - Setzt `provenance: false` in `.github/workflows/ci.yml` für Multi-Arch Builds (`linux/amd64`, `linux/arm64`), um `content at https://ghcr.io/.../manifests/sha256:... not found`-Fehler beim Docker-Pull von GHCR zuverlässig zu verhindern.

---

## v0.6.0 (2026-10-14)

- **Fix: Singleton-Container-Lifecycle für Integrationstests**:
  - Behebt Verbindungsabbrüche (`Connection refused`) in der CI-Pipeline durch statische Initialisierung des PostgreSQL-Containers in `AbstractIntegrationTest`, sodass Spring Boot den gecachten ApplicationContext über die gesamte Testsuite hinweg verlässlich weiterverwenden kann.
- **Dependency-Aktualisierungen (Backend & Frontend)**:
  - Backend: Upgrade PostgreSQL Driver (`42.7.13` → `42.7.14`), OpenPDF (`2.0.3` → `2.2.2`), SpringDoc OpenAPI UI (`2.8.5` → `2.8.6`).
  - Frontend: Upgrade `@lucide/angular` (`1.51.0` → `1.56.0`), `@playwright/test` (`1.63.0` → `1.64.0`), `postcss` (`8.5.28` → `8.5.30`) sowie Aktualisierung transitiver Pakete via `npm update`.
- **Sammlungsfilter: „Nicht gespielt seit <Datum>“ und „Noch nie gespielt“ (`#61`)**:
  - Neuer Datumsfilter in der Sammlungsansicht (`not_played_since = YYYY-MM-DD`), der Alben anzeigt, die seit dem gewählten Stichtag nicht mehr oder noch nie gehört wurden.
  - Checkbox-Schnellfilter „Noch nie gespielt“ (`unplayed_only = true`), der ausschließlich Alben mit 0 Plays anzeigt.
  - Serverseitige Filterung direkt in JPQL (`CollectionItemRepository`) inklusive konsistenter Paginierung und Zählung.
  - Neues Dropdown-Menü in der `CollectionToolbarComponent` inklusive Datums-Picker, Löschen-Button und aktiver Filter-Badges mit gegenseitigem Ausschluss zu „Nur Gespielte“.
- **Discogs Zustands-Synchronisation (Media & Sleeve Condition) (`#62`)**:
  - Automatischer Import der Goldmine-Grading-Zustände (*Media Condition* und *Sleeve Condition*) aus den benutzerdefinierten Feldern der Discogs-Sammlung (`GET /users/{username}/collection/fields`).
  - Persistierung der Zustände in `collection_item` via Flyway-Migration `V8__add_conditions_to_collection_item.sql`.
  - Anzeige der Zustände im Record-Detail-Modal mit dedizierten Farb-Karten und Goldmine-Kurzcodes (`VG+`, `NM`, `VG` etc.).
  - Anzeige kompakter Zustand-Badges in der Sammlungstabelle (neue Spalte „Zustand“) sowie in den Kacheln der Sammlungsübersicht.
  - Grundlage für zustandsbasierte Discogs-Marktpreis-Ermittlung (`#30`).
- **Zustandsbasierte Discogs-Marktpreis-Ermittlung (`#30`)**:
  - Automatische Ermittlung geschätzter Marktpreise in EUR über die Discogs Marketplace Price Suggestions API (`GET /marketplace/price_suggestions/{release_id}`) basierend auf dem Plattenzustand (Media Condition aus `#62`, Fallback auf `Very Good Plus (VG+)`).
  - Persistierung des geschätzten Werts in `record_cache.median_price` via Flyway-Migration `V9__add_median_price_to_record_cache.sql`.
  - Automatisches Nachladen beim Öffnen von Album-Details, Scannen von Barcodes sowie Möglichkeit zur Massen-Aktualisierung (`POST /api/collection/prices/refresh`).
  - Anzeige des geschätzten Werts im Album-Detail-Modal („Geschätzter Wert“), in der Sammlungstabelle (Spalte „Wert“) und als Badge in den Album-Karten.
  - Entfall der obsoleten Mindestpreis-Anzeige zugunsten einer aufgeräumten 4-Spalten-Statistikleiste.
- **Fix: Lokale Zeitzonen-Konvertierung für Hör-Events (`#64`)**:
  - Konsequente ISO-8601 UTC-Serialisierung (`yyyy-MM-dd'T'HH:mm:ss'Z'`) über Spring `JacksonConfig` und DTO `@JsonFormat`-Definitionen.
  - Automatisches UTC-Parsing in Angular `LocalizedDatePipe` zur verlässlichen Umrechnung in die lokale Browser-Zeitzone.
- **Fix: Filterung von min_plays direkt in SQL-Queries (`#60`)**:
  - Direkte Ausführung des `min_plays`-Filters in JPQL (`COUNT(le) >= :minPlays`) zur Behebung von Paginierungs- und Gesamtzahl-Fehlern in der Sammlung bei aktivem „Nur Gespielte“-Filter.
- **Sammlungstabelle: Spalte „Zuletzt gespielt“ (Last played at) (`#70`)**:
  - Ergänzung der Spalte „Last played at“ direkt nach „Plays“ mit formatiertem Timestamp des letzten Abspielvorgangs (`LocalizedDatePipe`).
- **Fix: Automatisches Handling abgelaufener JWT-Sessions (`#57`)**:
  - Fängt `401 Unauthorized` und `403 Forbidden` im `authInterceptor` ab, leert Session und Token (`vinyl_auth_token`), zeigt einen erklärenden Toast-Hinweis und leitet zuverlässig auf `/login` weiter (unter Ausschluss öffentlicher Auth-Endpunkte).
- **Dashboard: Entfernung redundanter „Gescannt:“-Badges (`#59`)**:
  - Entfernung des unvollständigen Hover-Overlay-Badges („Gescannt:“) über Album-Covern in der Sektion „Kürzlich Gehört“ zugunsten einer ungestörten Cover-Darstellung und der bereits vorhandenen Datumsanzeige am unteren Kartenrand.
  - Bereinigung der ungenutzten Übersetzungsschlüssel `dashboard.scannedLabel` in `LanguageService`.

---

## v0.5.0 (2026-10-12)

- **Eyoyo EY-009P & Hardware-Scanner Integration (`#45`, `#49`)**:
  - Globaler HID Keyboard Wedge Listener im Frontend (`ScannerService`) zur vollautomatischen Erkennung von Barcode- und QR-Code-Scannern ohne Fokusverlust oder manuelle Eingabefelder.
  - Drei Betriebsmodi in den Einstellungen wählbar: *Externer Hardware-Scanner*, *Interner Kamera-Scanner* und *Hybrid-Modus*.
  - Kamera bleibt im Hardware-Modus deaktiviert (spart Akku und vermeidet Browser-Kameradialoge).
  - Akustisches Feedback (Beep) und dedizierter Scanner-Live-Testbereich in den Einstellungen.
- **QR-Code-Auswahl: Auswahl aufheben (`#38`, `#54`)**:
  - Neuer Button „Auswahl aufheben“ (Clear Selection) in der Sammlungs-Toolbar zum schnellen Abwählen aller markierten Datensätze.
- **Sammlungstabelle: Feinjustierung der Klick-Aktionen (`#52`, `#53`)**:
  - Intuitive Interaktion je Spalte:
    - Spalte 1: Checkbox zur Auswahl für den QR-Code-Druck.
    - Spalten 2, 4, 5 (Cover, Titel, Artist): Öffnet das umfassende Record-Details-Modal.
    - Spalten 3, 6, 7, 8 (Format, Jahr, Hinzugefügt am, Hören-Button): Neutrale Spalten ohne Modal-Trigger.
    - Spalte 9: Direkter Discogs-Link zur Release-Seite im neuen Tab.
- **Dynamische Sprach- und Datumsformatierung (`#37`, `#51`)**:
  - Einführung der `LocalizedDatePipe` mit dynamischer Angular `LOCALE_ID`-Umschaltung (`de-DE` / `en-US`).
  - Datumsanzeigen wie „Hinzugefügt am“ passen sich sofort und nahtlos an die in der UI ausgewählte Sprache an.
- **UI & Navigation Harmonisierung (`#35`, `#50`)**:
  - Scan-Button in der Desktop-Sidebar an das einheitliche Styling und Farbschema der Hauptnavigation angepasst.

---

## v0.4.0 (2026-10-09) – Vorgänger-Release (WiP / Beta)

- **Roon Control API Integration (`#44`)**:
  - Direkte Steuerung & Wiedergabe von Alben auf Roon Cores und Zonen direkt aus Vinyl Tracker.
  - Zonenauswahl mit Speicherung der bevorzugten Roon-Zone in den Benutzereinstellungen.
  - Direkte Wiedergabe-Aktionen ("Auf Roon abspielen") und "Höre ich gerade" im Album-Detail-Modal.
- **Erweiterte Sammlungsfilter (`#47`)**:
  - **Genre-Filter**: Dropdown mit Suchfeld und Mehrfachauswahl basierend auf der tatsächlichen Genre-Verteilung der Sammlung.
  - **Jahres-Filter**: Flexibles Parsen von Einzeljahren und Zeitspannen (z.B. `1970-1972, 1975`).
  - **Kategorie-Filter & Zähler**: Segmentierte Steuerung (`Alle` / `Platten` / `CDs`) mit Anzeige der jeweiligen Trefferanzahl in Badges.
- **Doppel-CD & Multi-Format-Support (`#46`)**:
  - Korrektur der Format-Klassifizierung in `DiscogsDto.determineFormat`: Doppel- und Multi-CDs (`2xCD`, `qty >= 2`) werden nicht mehr fälschlicherweise als `Double LP` eingestuft.
  - Flyway-Migration `V7__update_double_cd_formats.sql` zur automatischen Bereinigung bestehender Datenbankeinträge in `record_cache`.
  - Dedizierte Frontend-Darstellung (`double_cd`) mit cyanfarbenen Discs und kompaktem `2CD`-Badge sowie Tooltips auf Deutsch und Englisch.
- **Dashboard & UX-Optimierungen**:
  - Standardfilter für die Hör-Aktivität auf 7 Tage gesetzt mit zusätzlichem 7-Tage-Schnellfilter (`#40`).
  - Vollständige Anzeige aller Genres in der Legende des Genre-Breakdowns (`#31`).
  - Verlagerung des Gesamtdownloads aller QR-Codes in die Einstellungen (`#33`).
  - Mobile Optimierung: Ausblenden der QR-Druck-Buttons auf mobilen Geräten (`#36`).

---

## v0.3.1 (2026-10-07) – Vorgänger-Release (WiP / Beta)

- **Proxmox & Reverse Proxy / DynDNS Stabilität**:
  - **CORS- & Auth-Umgebungsvariablen in Docker Compose**: Explizite Weiterleitung von `CORS_ALLOWED_ORIGINS`, `CORS_ALLOW_CREDENTIALS`, `AUTH_COOKIE_*`, `IMAGE_PROXY_ALLOWED_HOSTS` und `AUTH_RATE_LIMIT_FOR_PERIOD` an den `backend`-Container in `docker-compose.registry.yml` und `docker-compose.prod.yml`. Behebt `403 Invalid CORS request` Fehler bei Zugriffen über DynDNS- und Reverse-Proxy-Domains (z.B. IPv64.net / Nginx Proxy Manager).
  - **Robustes Deployment-Skript (`deploy_proxmox.sh`)**:
    - Erzeugung kollisionsfreier Hex-Secrets (`openssl rand -hex`) und Pipe-Delimiter in `sed` gegen Syntaxfehler durch Sonderzeichen in Passwörtern/Salts.
    - Explizite Übergabe von `--env-file .env` an alle `docker compose`-Befehle zur Vermeidung leerer Umgebungsvariablen.
    - Automatische Erkennung und Warnhinweis für `CORS_ALLOWED_ORIGINS` bei Verwendung benutzerdefinierter Domains.
  - **Deployment-Dokumentation (`DEPLOYMENT.md`)**: Ergänzung der CORS-Konfigurationsschritte im Reverse-Proxy-Kapitel.
- **CI/CD & Release Automatisierung**:
  - **Multi-Plattform MCP Server Release Binaries**: Integration des Rust-MCP-Server-Matrix-Builds (`linux-x86_64` und `macos-aarch64`) in den GitHub Actions Auto-Release-Workflow (`release.yml`) mit automatischem Asset-Upload.
  - **Multi-Runner Support**: Vorbereitung und Dokumentation paralleler CI-Runner-Container auf Proxmox (`docker-compose.runner.yml`).

---

## v0.3.0 (2026-10-07) – Vorgänger-Release (WiP / Beta)

- **Barcode-Scanning & Discogs-Integration Enhancements**:
  - **Manuelle Suche & Barcode-Korrektur**: Neue Eingabemöglichkeit für Barcode-Ziffern und Albumtitel direkt in der Scanner-Ansicht sowie im Fehlermeldungs-Dialog bei nicht erkannten Platten.
  - **Unbekannte Platten zur Sammlung hinzufügen**: Automatische Erkennung noch nicht in der eigenen Sammlung vorhandener Alben bei Barcode-Scans inklusive Trefferauswahl und 1-Klick-Import in die Discogs-Sammlung.
  - **Intelligente Barcode-Normalisierung & Fallbacks**: `ScanService` bereinigt Barcodes (Whitespace), testet EAN-13/UPC-A Konvertierungen (führende 0) und nutzt automatische Volltextsuche als Fallback.
  - **Robuste Discogs-Bestandsprüfung**: Korrektur der Discogs-API-Prüfung (`isReleaseInCollection`) bei leeren Responses sowie vorgelagerte Prüfung der lokalen Datenbank via `CollectionItemRepository`.
  - **API-Statusbereinigung**: `ScanController` liefert `200 OK` mit Trefferliste, wenn Alben gefunden wurden, die noch nicht in der Nutzersammlung sind.
- **Frontend Navigation & Scanner UX**:
  - **Freie Hauptmenü-Navigation bei aktivem Scan**: Das Scanner-Overlay blockiert nicht mehr das App-Menü. Klicks auf Navigationselemente (Sidebar, Bottom Navigation, Top Bar) oder URL-Wechsel schließen den Scanner automatisch und sauber.
  - **Scanner-Toggle & Indikator**: Der Scan-Button in der Navigation agiert nun als Toggle mit visuellem Aktivitätsstatus.
  - **Automatischer Dashboard-Refresh**: Nach erfolgreichem Scan oder Import aktualisieren sich die Dashboard-Listen ("Zuletzt gehört", "Meistgespielt") ohne manuellen Reload.
- **Backend Analytics Stabilität & DTO-Entkopplung**:
  - **LazyInitializationException behoben**: Einführung von `ListenEventDto` und `@Transactional(readOnly = true)` auf `AnalyticsService` zur Entkopplung der JPA-Entities.
  - **Resilientes Dashboard-Laden**: Absicherung der parallelen API-Aufrufe im Frontend via `catchError` und Fallbacks.
- **CI/CD & Self-Hosted Proxmox Runner**:
  - Migration der GitHub Actions CI-Pipeline auf Self-Hosted Linux Runner (Proxmox LXC/VM).
  - Dedizierte Actions für `setup-chrome` und `setup-maven` zur zuverlässigen Ausführung von Karma-, Playwright-, Maven- und Rust-MCP-Testsuiten.
- **Entwicklungs- & Build-Umgebung**:
  - Konfiguration für Java 25 mit ByteBuddy Experimental Flag (`-Dnet.bytebuddy.experimental=true`), Mockito Subclass-Maker sowie JEnv- und SDKMAN-Projektdateien (`.java-version`, `.sdkmanrc`).

---

## v0.2.1 (2026-10-05) – Vorgänger-Release (WiP / Beta)

- **Version Re-Baseline & Deployment**:
  - Reset des Versionsschemas auf `0.2.1` zur Verdeutlichung des Work-in-Progress (WiP) / Beta-Charakters des Projekts.
  - Bereitstellung der Docker-Images als öffentliche Packages (**Public**) in der GitHub Container Registry (`ghcr.io/gerontosepp/vinyl-tracker-backend:0.2.1` & `frontend`) ohne Authentifizierungsanforderung.
  - Aufräumen der Repository-Wurzel: Shell-Skripte nach `scripts/`, alternative Docker-Compose-Dateien nach `docker/`, GitHub-Sicherheitsrichtlinie nach `.github/` und AI-Guidelines nach `docs/`.
  - Absicherung des `main`-Branches via GitHub Branch Protection (Pushes nur via Pull Requests).
  - Volle Synchronisation aller Frontend-, Backend- und Deployment-Konfigurationen auf Version 0.2.1.
- **Neue Backend REST-APIs & MCP-Tools**:
  - `GET /api/collection/random` & MCP-Tool `get_random_record`: Liefert zufällige Empfehlungen aus der Vinyl-Sammlung mit optionalem Genre-Filter und "Nur ungespielte Platten"-Modus.
  - `GET /api/collection/unplayed` & MCP-Tool `get_unplayed_records`: Paginierte Liste ungespielter Alben der Sammlung ("Shelf of Shame").
  - `GET /api/records/{id}` & MCP-Tool `get_record_details`: Umfassende Album-Details inklusive Tracklist, Release-Formate, Labels, Notizen und persönlicher Abspielhistorie.
  - `GET /api/discogs/search` & MCP-Tool `search_discogs`: Globale Discogs-Datenbanksuche nach Alben, Künstlern und Releases.
- **Format-Anzeige & Icons in der Plattenliste**:
  - Neue Spalte "Format" mit Icons für CD (`LucideDiscAlbum`), LP (`LucideDisc`) und Double LP (`2xLP`).
  - Automatische Format-Erkennung aus Discogs-Metadaten (`basic_information.formats`) mit Fallback auf Standard-LP.
  - Persistierung des Media-Formats in `record_cache` via Flyway-Migration `V4__add_format_to_record_cache.sql`.
  - Responsive Darstellung auf Desktop- und Mobilansicht inklusive interaktiver Hover-Tooltips für die Formatbeschreibungen (`LP (Vinyl)`, `Double LP (2xLP)`, `CD (Compact Disc)`).
  - Neue Sortieroption "Format, Künstler, Jahr" (`sort=format`) in Frontend und Backend.
- **Security & Authentifizierung**:
  - Per-IP Rate Limiting (Resilience4j) für alle öffentlichen Authentifizierungsendpunkte (`/api/users/login`, `/api/users/register`, `/api/users/reset-password`) mit konfigurierbarem Limit (`AUTH_RATE_LIMIT_FOR_PERIOD`, Standard: 10 Anfragen/Minute) und HTTP 429 `ProblemDetail`-Fehlerantworten.
  - Verschärfte Passwort-Policy: Erhöhung der Mindestpasswortlänge von 6 auf 8 Zeichen in DTOs und Frontend-Formularen.
  - Bereinigung des Authentifizierungsmodells: Überflüssiges separates `salt`-Feld aus `app_user` und `AppUser`-Entity entfernt (Flyway `V5__drop_salt_from_app_user.sql`), da BCrypt das Salt bereits selbst generiert und im Hash ablegt.
- **API-Validierung & Exception-Handling**:
  - `PdfGenerationException` (HTTP 500) eingeführt; generische `RuntimeException` und `IOException` in Controllern und Services vollständig entfernt.
  - `@Valid`-Absicherung für `POST /api/collection/qr-codes/selected` mit `@NotEmpty`, `@NotNull` und `@NotBlank` auf `QrCodeRequest` und `QrCodeItem`.
- **Frontend-Architektur & Wartbarkeit**:
  - Modulare Aufteilung der monolithischen `CollectionComponent` (von 1.374 auf 312 Zeilen) in fokussierte Standalone-Komponenten (`CollectionToolbarComponent`, `CollectionTableComponent`, `CollectionCardListComponent`, `RecordDetailModalComponent`, `FormatBadgeComponent`).
  - Auslagerung der HTML-Templates in separate, syntax-validierte `.html`-Dateien.
  - Reines Hilfsmodul `format-type.util.ts` für deterministische Formattyp-Erkennung.
  - Entfernung des veralteten Prototyp-Ordners `frontend_react/` und Bereinigung der `.gitignore`.
- **Test-Qualität & CI/CD-Pipelines**:
  - Frontend-Coverage-Erzwingung via `karma.conf.js` mit striktem globalen Schwellwert von > 80 % (Statements, Lines, Branches, Functions).
  - Ausführung von 12 Playwright E2E-Tests in der GitHub Actions CI-Pipeline (`ci.yml`) mit automatischem Browser-Setup und robuster Toast-Locator-Behandlung.
  - Automatisierte Generierung von Entwicklungs-SSL-Zertifikaten (`ensure-certs.js`) für `ng serve`, um ENOENT-Fehler in frischen CI- und Headless-Testumgebungen zu verhindern.
  - GitHub Actions Workflow auf Node 24 vereinheitlicht (`setup-node` und `FORCE_JAVASCRIPT_ACTIONS_TO_NODE24`).
  - 146 Backend-Tests mit JaCoCo-Mindestabdeckung (> 80 %) und 64 Frontend-Unit-Tests erfolgreich.
- **Rust MCP Server Erweiterung**:
  - Werkzeugsatz auf 14 native Tools erweitert mit vollständiger Typisierung, DTO-Mapping und Unittests.

---

## v0.2.0 (2026-10-02) – Model Context Protocol (MCP) Server

*(Historische Git-Tags: `v2.3.0` – `v2.4.0`)*

- **Model Context Protocol (MCP) Server (Rust)**:
  - Neuer, hochperformanter MCP-Server in Rust unter `mcp/` basierend auf dem offiziellen `rmcp` SDK (v3.5) und `tokio`.
  - 10+ native MCP-Tools zur Steuerung über KI-Assistenten (Antigravity IDE, Claude Desktop, Cursor): Sammlung abfragen (`get_user_collection`), Discogs-Synchronisation (`sync_collection`), Barcode-/QR-Code-Scans protokollieren (`scan_barcode`), Hördurchgänge verwalten/löschen (`delete_scan`, `reset_all_listens`), Analytics & Top-Alben (`get_recent_listens`, `get_top_records`, `get_collection_value`, `get_genre_breakdown`) sowie Benutzerprofil (`get_current_user`).
  - REST-Client-Architektur mit automatischem Backend-Login (`/api/users/login`), dynamischem Cookie-Lifecycle-Management (`vinyl_token`) und flexibler Casing-Unterstützung (Snake- & CamelCase).
  - Umfassende Unit-Test-Suite für DTOs, Serialisierung und Router-Registrierung (`cargo test`).
- **CI/CD & Multi-Plattform-Releases**:
  - Neuer `mcp-build`-Job in der GitHub Actions CI-Pipeline (`.github/workflows/ci.yml`).
  - Automatisierte Release-Verpackung: Vorkompilierte Binärdateien für Linux (`linux-x86_64`) und macOS (`macos-aarch64` Apple Silicon) werden bei jedem Release automatisch als Assets hochgeladen.
- **Workspace Skills**:
  - Standardisierte AI-Agent-Skills unter `.agent/skills/` integriert (`release-management`, `dependency-updates`, `database-migrations`, `proxmox-deployment`).
- **Dokumentation**:
  - Detaillierte Installations-, Konfigurations- und Nutzungsanleitung in `mcp/README.md`.
  - Aktualisierung von `README.md` und der Architektur-Dokumentation `docs/arc42.md`.

---

## v0.1.0 (2026-07-15) – Angular 19 & Spring Boot 4 Plattform

*(Historische Git-Tags: `v2.0.0` – `v2.2.0`)*

- **Frontend-Neuentwicklung (Angular 19)**:
  - Vollständige Migration des Frontends von React auf **Angular 19** mit Standalone Components, reactive State Management via Angular Signals und Tailwind CSS v4.
  - Progressive Web App (PWA) Support für mobile Endgeräte inklusive Service Worker und Offline-Asset-Caching.
  - Barcode- und QR-Code-Scanning über die HTML5 Camera API (`html5-qrcode`) im Secure Context (HTTPS).
  - Umfassende Jasmine/Karma-Unittests (> 90 % Coverage).
- **Backend-Architektur (Spring Boot 4 / Java 25)**:
  - Layered Architecture (Controller, Service, Repository) mit Java 25 LTS und Spring Boot 4.x.
  - Relationale Datenpersistenz mit PostgreSQL 16 und Flyway Schema-Migrationen.
  - Discogs-API-Integration mit serverseitiger Verschlüsselung sensibler Tokens via AES/PBKDF2.
  - OpenAPI 3 / Swagger-UI Dokumentation (`springdoc-openapi`).
  - Image-Proxy zur Umgehung von CORS-/Hotlinking-Restriktionen bei Album-Covern (`/api/proxy/image`).
  - QR-Code- und PDF-Generierung für physische Plattenbeschriftung.
  - Umfangreiche Unit- und Integrationstest-Suite (Surefire, Failsafe, Testcontainers).
- **DevOps & Containerisierung**:
  - Docker-Compose-Setups für Entwicklung (`docker-compose.yml`) und Produktion (`docker/docker-compose.prod.yml`, `docker/docker-compose.registry.yml`).
  - Automatisierte Proxmox LXC/VM Deployment-Skripte (`scripts/deploy_proxmox.sh`).
  - Automatisierte GitHub Actions CI/CD Pipeline.

---

## Archiv: Prototyp-Phase (Februar – März 2026)

*(Historische Git-Tags: `v1.0.0` – `v1.7.0`)*

- Initialer Proof-of-Concept und Prototyp mit React/Vite-Frontend und PostgreSQL-Backend.
- Erste Anbindung an die Discogs-API, Abspielhistorien-Logging, Barcode-Scanning und Basisauswertungen.
- Erprobung der Docker-Containerisierung und GitHub Actions Automatisierung.
- *(Sämtliche historischen Git-Tags `v1.0.0` bis `v1.7.0` sowie `v2.0.0` bis `v2.4.1` bleiben für Nachvollziehbarkeit im Git-Repository erhalten).*
