# label-photo Specification

## Purpose
Records without a barcode are identified from a photo of their label: the PWA collects label photos in a per-user inbox, and either a configured AI connection or an MCP-capable assistant identifies them.

## Requirements

### Requirement: Label-Foto in der PWA aufnehmen
Die Scanner-Seite MUST einen Button „Label fotografieren“ anbieten, der die Kamera bzw. Bildauswahl des Geräts öffnet. Das Foto MUST vor dem Upload clientseitig auf höchstens 1568 px lange Kante verkleinert und als JPEG an `POST /api/label-photos` gesendet werden. Die Seite MUST die Anzahl offener Fotos anzeigen.

#### Scenario: Foto in die Inbox
- **WHEN** der Nutzer ein Label fotografiert
- **THEN** wird das Foto gespeichert, ein Toast bestätigt den Upload und die Anzahl offener Fotos erhöht sich

#### Scenario: Upload schlägt fehl
- **WHEN** das Backend den Upload ablehnt oder nicht erreichbar ist
- **THEN** zeigt die Seite einen Fehler-Toast und die Anzahl bleibt unverändert

### Requirement: Label-Fotos speichern
Das Backend MUST hochgeladene Bilder (JPEG/PNG, max. 15 MB) dekodieren, auf höchstens 1568 px lange Kante verkleinern und als JPEG ohne Metadaten (EXIF/GPS) mit Status `pending` in `label_photo` speichern. Nicht dekodierbare Daten MUST mit 400 abgelehnt werden.

#### Scenario: Großes Foto
- **WHEN** ein 4000×3000-JPEG mit EXIF-Daten hochgeladen wird
- **THEN** speichert das Backend ein JPEG mit 1568×1176 px ohne EXIF und antwortet mit 201 und der Anzahl offener Fotos

#### Scenario: Kein Bild
- **WHEN** der Body kein dekodierbares Bild ist
- **THEN** antwortet das Backend mit 400 als ProblemDetail

### Requirement: Label-Foto verkleinert abrufen
Der Bild-Endpunkt eines Label-Fotos (`GET /api/label-photos/{id}/image`) MUST den optionalen Query-Parameter `max_edge` (64–4096) unterstützen. Ist die lange Kante des Fotos größer, MUST das Backend es unter Beibehaltung des Seitenverhältnisses auf `max_edge` verkleinern und als JPEG liefern; kleinere Fotos MUST unverändert zurückkommen (nie hochskalieren). Ohne `max_edge` MUST das gespeicherte Original geliefert werden. Werte außerhalb des Bereichs MUST mit 400 abgelehnt werden.

#### Scenario: Verkleinertes Foto
- **WHEN** ein gespeichertes Foto mit 1568×1176 px mit `max_edge=1024` abgerufen wird
- **THEN** liefert das Backend ein JPEG mit 1024×768 px

#### Scenario: Kleines Foto
- **WHEN** ein gespeichertes Foto mit 800×600 px mit `max_edge=1024` abgerufen wird
- **THEN** liefert das Backend die gespeicherten Bytes unverändert

#### Scenario: Ohne Parameter
- **WHEN** das Bild ohne `max_edge` abgerufen wird
- **THEN** liefert das Backend das gespeicherte Original

#### Scenario: Ungültiger Wert
- **WHEN** `max_edge=5000` übergeben wird
- **THEN** antwortet das Backend mit 400 als ProblemDetail

### Requirement: Label-Inbox verwalten
Das Backend MUST Endpunkte zum Auflisten (Metadaten, filterbar nach Status), Abrufen des Bildes, Setzen von Status (`identified` | `failed` | `pending`) und optionaler Discogs-ID sowie zum Löschen bereitstellen. Nutzer MUST nur ihre eigenen Fotos sehen und ändern können.

#### Scenario: Fremdes Foto
- **WHEN** ein Nutzer das Foto eines anderen Nutzers abruft, ändert oder löscht
- **THEN** antwortet das Backend mit 404

#### Scenario: Foto abschließen
- **WHEN** ein Foto mit Status `identified` und Discogs-ID 12345 aktualisiert wird
- **THEN** speichert das Backend Status, Discogs-ID und den Zeitpunkt der Bearbeitung (UTC)

### Requirement: Label-Inbox in der PWA bearbeiten
Die PWA MUST unter `/label-inbox` die offenen Label-Fotos des Nutzers mit Aufnahmedatum anzeigen und das Löschen einzelner Fotos sowie aller offenen Fotos (nach Bestätigung) erlauben. Das Inbox-Badge der Scan-Seite MUST zu dieser Ansicht führen. `DELETE /api/label-photos` MUST alle Fotos des Nutzers löschen, mit `status` nur die Fotos dieses Status, und die Anzahl gelöschter sowie offener Fotos liefern. Die Ansicht MUST das breite App-Layout nutzen und die Karten ab der `xl`-Breite zweispaltig anordnen, damit der verfügbare Platz ausgeschöpft wird.

#### Scenario: Alle offenen Fotos löschen
- **WHEN** der Nutzer in der Label-Inbox „Alle löschen“ bestätigt
- **THEN** werden nur seine offenen Fotos gelöscht und die Ansicht zeigt eine leere Inbox

#### Scenario: Einzelnes Foto löschen
- **WHEN** der Nutzer bei einem Foto „Löschen“ wählt
- **THEN** verschwindet nur dieses Foto aus der Inbox

### Requirement: Erkannte Platte vormerken
Die Label-Inbox MUST beim vorgeschlagenen Treffer (und den Alternativen) neben „Hinzufügen“ die Aktion „Zu Want-to-Have“ anbieten. Beim Vormerken MUST das Foto NICHT als `identified` abgeschlossen werden, solange der Nutzer es nicht selbst bestätigt oder löscht.

#### Scenario: Vormerken aus der Inbox
- **WHEN** der Nutzer bei einem Vorschlag „Zu Want-to-Have“ wählt
- **THEN** wird die Platte in Want-to-Have angelegt und das Foto bleibt in der Inbox

### Requirement: Automatische Erkennung per Standard-Verbindung

Mit einer Standard-KI-Verbindung MUST das Backend jedes neu hochgeladene Label-Foto im Hintergrund mit deren Modell erkennen und den Vorschlag (bester Treffer, Alternativen, Sicherheit, Begründung, Hinweis) speichern. Das Modell MUST nur lesende Tools erhalten; vorgeschlagene Discogs-IDs MUST aus Tool-Ergebnissen derselben Erkennung stammen.

#### Scenario: Foto wird erkannt
- **WHEN** der Nutzer mit einer Standard-Verbindung ein Label fotografiert
- **THEN** zeigt die Label-Inbox nach der Erkennung die vorgeschlagene Pressung zur Bestätigung

#### Scenario: Erfundene Release-ID
- **WHEN** das Modell eine Discogs-ID vorschlägt, die keine Suche geliefert hat
- **THEN** wird die Erkennung als Fehler gespeichert und kann erneut gestartet werden

#### Scenario: Bestätigen
- **WHEN** der Nutzer in der Label-Inbox „Hinzufügen“ wählt
- **THEN** wird die Platte zur Sammlung hinzugefügt, das Foto als `identified` abgeschlossen und der Regalplatz angezeigt

#### Scenario: Anbieterfehler
- **WHEN** der Anbieter den Request ablehnt oder nicht erreichbar ist
- **THEN** wird die Erkennung mit einer anbieterneutralen Fehlermeldung als `error` gespeichert und kann erneut gestartet werden

### Requirement: Keine Standard-Verbindung

Ohne Standard-KI-Verbindung MUST das Backend den Upload unverändert als `pending` speichern und keine Erkennung starten. Der MCP-Weg MUST unverändert funktionieren.

#### Scenario: Upload ohne Verbindung
- **WHEN** der Nutzer ein Label-Foto ohne hinterlegte Standard-Verbindung hochlädt
- **THEN** bleibt das Foto `pending` und lässt sich über den MCP-Prompt bearbeiten

### Requirement: Anbieter und Modell nachvollziehbar

Das Foto MUST den verwendeten Anbieter und das Modell speichern und in der Label-Inbox anzeigen. Der API-Key MUST verschlüsselt gespeichert und nie ausgeliefert werden.

#### Scenario: Herkunft der Erkennung
- **WHEN** die Erkennung mit einer Verbindung „OpenAI“ und einer Modell-ID abgeschlossen ist
- **THEN** zeigt die Inbox „OpenAI · <Modell-ID>“ am Vorschlag
