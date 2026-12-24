# Spezifikation ff

Version: 0.9.0

Dieses Dokument legt fest, was `ff` tut. Der Grundstand der Version 0.1.0 wurde nachträglich aus dem Code abgeleitet (23.12.2026). Version 0.2.0 fasst alle Erweiterungen zusammen, die seitdem zuerst hier spezifiziert wurden. Begriffe wie "Eintrag", "Auswahl" und "Textdatei" sind in [GLOSSARY.md](GLOSSARY.md) definiert.

## Arbeitsweise

1. Jede Änderung am Verhalten steht zuerst in dieser Spezifikation, im Abschnitt [Geplant](#geplant).
2. Johann gibt den Entwurf frei.
3. Erst danach entsteht Code. Tests prüfen die neuen Anforderungen, soweit sie automatisch prüfbar sind.
4. Nach der Umsetzung wandern die Anforderungen aus "Geplant" in den passenden Abschnitt. README und Glossar werden bei Bedarf angepasst.
5. Die Versionsnummer steigt nach den Regeln unter [Versionierung](#versionierung).

Fehlerbehebungen, die nur das hier beschriebene Verhalten herstellen, und Umbauten ohne Verhaltensänderung brauchen keinen Eintrag. Weichen Code und Spezifikation voneinander ab, entscheidet Johann, was gilt.

Jede Anforderung hat eine feste Kennung. Neue Anforderungen erhalten die nächste freie Nummer ihres Bereichs, Kennungen entfallener Anforderungen werden nicht neu vergeben.

## Verbindlichkeit

Verbindlich ist das hier beschriebene Verhalten, unabhängig von Programmiersprache und Bibliotheken. Die Rust-Umsetzung in diesem Repo ist die Referenz. Andere Umsetzungen nennen die Version dieser Spezifikation, der sie folgen, und dürfen eine eigene Versionsnummer führen.

Lässt die Spezifikation etwas offen, darf eine Umsetzung frei entscheiden. Bewusst offen sind zum Beispiel die genaue Aufteilung der untersten Zeile, die Reihenfolge der Dateien beim Löschen, der Umfang der SVG-Unterstützung über G-15 hinaus und das Verfahren, mit dem ein Bildprotokoll erkannt wird.

## Versionierung

Jede Änderung am Programm erhöht die Versionsnummer im selben Commit:

| Änderung | Erhöhung | Beispiel |
|---|---|---|
| Neues oder geändertes Verhalten | Mittlere Stelle, letzte Stelle auf 0 | 0.2.0 → 0.3.0 |
| Fehlerbehebung oder Umbau ohne Verhaltensänderung | Letzte Stelle | 0.2.0 → 0.2.1 |
| Nur Dokumentation, auch Entwürfe und Freigaben | Keine | |

In diesem Repo steht die Nummer in `Cargo.toml`, `Cargo.lock` und am Anfang dieses Dokuments und muss überall gleich sein. Über Version 1.0.0 entscheidet Johann.

## Zweck

`ff` gibt im Terminal einen schnellen Überblick über eine Verzeichnisstruktur. Die Bedienung erfolgt über die Tastatur, die Optik folgt dem Norton Commander. `ff` selbst legt nur leere Dateien und Verzeichnisse an und verändert Bestehendes nur durch bestätigtes Löschen, zum Bearbeiten startet es einen Editor.

## Rahmenbedingungen

| Kennung | Anforderung |
|---|---|
| R-1 | `ff` ist ein eigenständiges Terminalprogramm. Die Sprachdefinitionen für das Syntax-Highlighting sind enthalten und müssen nicht installiert werden. Die Technik der Referenz steht unter [Referenzumsetzung](#referenzumsetzung). |
| R-2 | `ff` setzt ein Unix-System voraus. Entwickelt wird es unter macOS. |
| R-3 | Zum Bearbeiten muss `vi` im Suchpfad liegen, wenn `$EDITOR` nicht gesetzt ist. |
| R-4 | Es gibt keine Konfigurationsdatei und keine Startparameter. Wird ein Parameter übergeben, startet `ff` nicht, sondern gibt eine Fehlermeldung aus. Sie erscheint auf der Standardfehlerausgabe, der Exit-Code ist 2. |
| R-5 | Die Oberfläche ist deutsch. Fehlertexte des Betriebssystems erscheinen unverändert. |

## Aufbau der Oberfläche

| Kennung | Anforderung |
|---|---|
| O-1 | Das linke Drittel zeigt oben die Einträge des aktuellen Verzeichnisses und darunter die Metadaten. Die rechten zwei Drittel zeigen die Vorschau. Trennlinie ist ein Drittel der Fensterbreite, auf ganze Spalten gerundet. Die Metadaten belegen immer vier Zeilen plus Rahmen. |
| O-2 | Die unterste Zeile zeigt die Tastenhilfe. Liegt eine Meldung vor, ersetzt diese die Hilfe bis zum nächsten Tastendruck. Reicht die Breite nicht, werden Hilfe und Meldung rechts abgeschnitten. |
| O-3 | In Fenstern mit weniger als 15 Zeilen entfallen die Metadaten zugunsten der Einträge. |
| O-4 | Alle Bereiche haben doppelte Rahmenlinien und einen zentrierten Titel: Pfad des aktuellen Verzeichnisses, "Metadaten", Name der Auswahl. Zu lange Titel werden vorne mit "…" gekürzt. Der Name der Auswahl steht dort ohne den Schrägstrich aus E-3. |
| O-5 | `ff` nutzt für Text und Hintergrund die Standardfarben des Terminals. Nur das Syntax-Highlighting verwendet zusätzlich die ANSI-Farben des Terminals, feste Farbwerte gibt es nur in Bildern. Verzeichnisse sind fett, versteckte Einträge matt, Hinweise kursiv, Auswahl und Meldungen invertiert. Versteckte Verzeichnisse sind nur matt, nicht fett. In der Auswahl entfällt matt, fett bleibt. |
| O-6 | Passt die Vorschau nicht vollständig in ihren Bereich, steht unten rechts im Rahmen, bis zu wie viel Prozent sie angezeigt ist. Beispiel: "34 %". Gerechnet wird die letzte sichtbare Zeile geteilt durch alle Zeilen, auf ganze Prozent abgerundet. |
| O-7 | Steuerzeichen in Namen und Inhalten erscheinen als "·", damit sie die Darstellung nicht stören. Gemeint sind die Unicode-Steuerzeichen U+0000 bis U+001F und U+007F bis U+009F. In Textinhalten gilt für Tabulatoren V-2, für Zeilenenden der Zeilenwechsel. |

### Feste Texte

| Kennung | Anforderung |
|---|---|
| O-8 | Die folgenden Texte sind verbindlich. Angaben in spitzen Klammern sind Platzhalter, `<Fehler>` ist der Fehlertext des Betriebssystems oder der verwendeten Bibliothek. |

| Stelle | Text |
|---|---|
| Tastenhilfe | `Enter Öffnen  Esc Zurück  / Suchen  n/N Neu  x Löschen  q Beenden` |
| Tasten im Vollbild, Bild | `Leertaste Zurück  q Beenden` |
| Tasten im Vollbild, Text | `Leertaste Zurück  Enter Editor  u Umbruch  q Beenden` |
| Verzeichnis nicht lesbar (B-10, W-9) | `<Pfad>: <Fehler>` |
| s ohne Treffer (S-8) | `Kein Treffer für "<Suchtext>"` |
| s ohne Suchtext (S-9) | `Kein Suchtext, Suche mit / beginnen` |
| Bild nicht ladbar (G-9) | `Bild lässt sich nicht laden: <Fehler>` |
| Editor startet nicht (A-5) | `Editor "<Befehl>" startet nicht: <Fehler>`, Fehler: `nicht gefunden` oder `nicht ausführbar` |
| Anlegen gescheitert (N-8) | `Nicht angelegt: <Name>: <Fehler>` |
| Rückfrage zum Löschen (L-2) | `"<Name>" endgültig löschen?`, bei Verzeichnissen `"<Name>" mit <Anzahl> Einträgen endgültig löschen?` (bei 1: `mit 1 Eintrag`), dahinter `Enter Ja  Esc Nein` |
| `..` löschen (L-6) | `".." lässt sich nicht löschen` |
| Zählen gescheitert (L-8) | `Nicht löschbar: <Pfad>: <Fehler>` |
| Löschen abgebrochen (L-8) | `Abbruch nach <Anzahl> gelöschten Einträgen: <Pfad>: <Fehler>` |

## Einträge

| Kennung | Anforderung |
|---|---|
| E-1 | An erster Stelle steht `..` für das übergeordnete Verzeichnis, außer in `/`. |
| E-2 | Danach folgen erst die Verzeichnisse, dann alle anderen Einträge, jeweils alphabetisch ohne Beachtung der Groß- und Kleinschreibung. Verglichen wird die Unicode-Kleinschreibung Zeichen für Zeichen, bei Gleichstand die genaue Schreibweise. Eine sprachabhängige Sortierung gibt es nicht, Umlaute können daher hinter z stehen. |
| E-3 | Verzeichnisse tragen einen führenden Schrägstrich. Das gilt auch für Links auf Verzeichnisse. |
| E-4 | Versteckte Einträge (Name beginnt mit Punkt) werden immer angezeigt. |
| E-5 | Symbolische Links werden nach ihrem Ziel eingeordnet. Defekte Links gelten als Spezialdatei, ebenso Sockets, Pipes und Geräte. Links sind unter ihrem eigenen Namen einsortiert. |

## Bedienung

| Kennung | Taste | Verhalten |
|---|---|---|
| B-1 | Pfeil auf/ab | Bewegt die Auswahl um einen Eintrag. Am Anfang und Ende bleibt sie stehen. Die Vorschau des neuen Eintrags beginnt am Anfang. |
| B-2 | Enter auf Verzeichnis | Wechselt in das Verzeichnis. |
| B-3 | Enter auf Textdatei | Öffnet die Datei im Editor (siehe [Bearbeiten](#bearbeiten)). |
| B-4 | Enter auf anderem Eintrag | Keine Wirkung. |
| B-5 | Esc oder Enter auf `..` | Wechselt in das übergeordnete Verzeichnis und wählt dort das verlassene Verzeichnis aus. In `/` hat Esc keine Wirkung. |
| B-6 | Bild auf/ab | Scrollt die Vorschau um eine Seite mit einer Zeile Überlappung, höchstens bis zum Anfang oder Ende. |
| B-7 | q, Ctrl+C | Beendet `ff`. |
| B-12 | / | Öffnet die Sucheingabe (siehe [Suchen](#suchen)). |
| B-13 | s | Springt zum nächsten Treffer. |
| B-14 | Leertaste | Zeigt eine Bilddatei, SVG-Datei oder andere Textdatei im Vollbild (siehe [Bilder](#bilder) und [Texte im Vollbild](#texte-im-vollbild)). |
| B-15 | n | Legt eine Datei an (siehe [Anlegen](#anlegen)). |
| B-16 | N (Shift+n) | Legt ein Verzeichnis an (siehe [Anlegen](#anlegen)). |
| B-11 | x | Löscht die Auswahl nach Rückfrage (siehe [Löschen](#löschen)). |

| Kennung | Anforderung |
|---|---|
| B-8 | `ff` startet im Verzeichnis, in dem es aufgerufen wird. |
| B-9 | Beim Start und beim Wechsel in ein Verzeichnis ist der erste Eintrag nach `..` ausgewählt. Ist das Verzeichnis leer, ist es `..`. |
| B-10 | Lässt sich ein Verzeichnis nicht lesen, bleibt `ff` im aktuellen Verzeichnis und meldet Pfad und Fehler. |

## Suchen

| Kennung | Anforderung |
|---|---|
| S-1 | Die Taste / öffnet die Sucheingabe. Sie ersetzt die Tastenhilfe und zeigt "/" und den bisher eingegebenen Suchtext. Eine Schreibmarke steht am Ende. Zu langer Text wird vorne mit "…" gekürzt. Die Eingabe beginnt immer leer. |
| S-2 | Schon während der Eingabe springt die Auswahl zum ersten Treffer von oben. Beispiel: "/Dow" springt zu "Downloads". |
| S-3 | Ein Eintrag ist ein Treffer, wenn sein Name den Suchtext an beliebiger Stelle enthält. Groß- und Kleinschreibung spielt keine Rolle. Umlaute werden unabhängig von ihrer Speicherform gefunden, da macOS sie teils in zwei Zeichen zerlegt. `..` ist nie ein Treffer. |
| S-4 | Gesucht wird nur im aktuellen Verzeichnis, nicht in Unterverzeichnissen und nicht in Dateiinhalten. |
| S-5 | Enter beendet die Eingabe und behält die Auswahl, ohne den Eintrag zu öffnen. Esc bricht ab und stellt die Auswahl von vor der Suche wieder her. Die Rücktaste löscht das letzte Zeichen. Ctrl+C beendet `ff`. Enter übernimmt den Suchtext auch dann, wenn es keinen Treffer gibt. |
| S-6 | Während der Eingabe gehören alle druckbaren Zeichen zum Suchtext, auch n, q, s, x und /. Alle übrigen Tasten haben keine Wirkung. |
| S-7 | Gibt es keinen Treffer oder ist der Suchtext leer, steht die Auswahl dort, wo sie vor der Suche stand. Ohne Treffer zeigt die Eingabezeile zusätzlich "Kein Treffer". |
| S-8 | Nach der Eingabe springt s zum nächsten Treffer unterhalb der Auswahl. Nach dem letzten Treffer geht es oben weiter. Ohne Treffer erscheint eine Meldung. |
| S-9 | Der mit Enter bestätigte Suchtext bleibt bis zur nächsten Suche, zum Verzeichniswechsel oder zum Beenden erhalten. Esc oder ein leerer Suchtext lassen den vorherigen bestehen. Gibt es keinen, zeigt s eine Meldung. |

## Vorschau

| Kennung | Auswahl | Vorschau |
|---|---|---|
| V-1 | Verzeichnis | Einträge des Verzeichnisses, sortiert und dargestellt wie in E-2 bis E-5, ohne `..`. Zu lange Namen werden abgeschnitten. Bei leeren Verzeichnissen: "Leeres Verzeichnis". |
| V-2 | Textdatei | Inhalt, nach Anzeigebreite umgebrochen. Tabulatoren füllen bis zum nächsten Vielfachen von 4 Spalten auf. Bei leeren Dateien: "[Leere Datei]". Umgebrochen wird genau am Rand, auch mitten im Wort (anders als im Vollbild, T-15). |
| V-3 | Archiv | Alle Einträge mit entpackter Größe und vollem Pfad, nach Pfad sortiert. Es wird nichts entpackt. Bei leeren Archiven: "Leeres Archiv". Die Größe steht rechtsbündig vor dem Pfad, Verzeichnisse sind fett und haben keine Größe. Sortiert wird ohne Beachtung der Groß- und Kleinschreibung. Pfade, die gültiges UTF-8 sind, werden so gelesen, auch wenn das Archiv sie nicht so kennzeichnet. |
| V-4 | Binärdatei | Hinweis mit Dateiendung und Größe. Für Bilddateien gilt G-2. Beispiele: "Binärdatei (DAT-Datei, 2 Byte)", "Binärdatei (ohne Dateiendung, 2 Byte)". Die Endung steht in Großbuchstaben. |
| V-5 | Spezialdatei | "Keine Vorschau: defekter Link oder Spezialdatei". |
| V-6 | Nicht lesbarer Eintrag | "Nicht lesbar:" mit Fehlertext. |

| Kennung | Anforderung |
|---|---|
| V-7 | Von einer Text- oder Binärdatei werden höchstens die ersten 256 KB geladen. Bei längeren Textdateien endet die Vorschau mit der eigenen Zeile "[Vorschau endet nach 256,0 KB]". |
| V-8 | Als Archiv gilt eine Datei mit der Endung `.zip` (Groß- und Kleinschreibung egal), deren Inhaltsverzeichnis lesbar ist. Andernfalls wird sie nach V-9 eingeordnet. Ist sie danach eine Binärdatei, ergänzt der Hinweis ": ZIP-Inhalt nicht lesbar". |
| V-9 | Eine Datei ist eine Textdatei, wenn der geladene Teil kein Nullbyte enthält und gültiges UTF-8 ist. Ist er kein gültiges UTF-8 und enthält keine für Binärdaten typischen Steuerzeichen (Bytewerte 1-6, 14-26, 28-31 und 127), wird er als Latin-1 gelesen und gilt ebenfalls als Text. Die Dateiendung spielt keine Rolle. Ein an der Ladegrenze zerschnittenes UTF-8-Zeichen zählt nicht als Fehler und entfällt. |
| V-10 | Erkennt `ff` bei einer Textdatei die Sprache, zeigt die Vorschau den Inhalt mit Syntax-Highlighting. Text, Umbruch und Scrollen bleiben unverändert. |
| V-11 | Die Sprache ergibt sich aus Dateiname oder Dateiendung, ersatzweise aus der ersten Zeile (z. B. `#!/bin/bash`). Ohne Treffer bleibt die Vorschau ohne Highlighting. Mindestens erkannt werden die Sprachen unter [Sprachen](#sprachen). |
| V-12 | Farben: Schlüsselwörter hellblau, Zeichenketten grün, Zahlen und Konstanten magenta, Typen und Funktionsnamen cyan, Kommentare matt. Ebenfalls cyan sind Markdown-Überschriften mit `#`, Tags (z. B. in HTML und XML) sowie Schlüssel in TOML (auch Tabellennamen), YAML, JSON und INI. Alles andere erscheint in der Textfarbe des Terminals. Der Hintergrund bleibt unverändert. |
| V-13 | Das Highlighting reicht nur bis zur sichtbaren Stelle und wird beim Scrollen fortgesetzt. Bei einer Datei mit 256 KB und normalen Zeilenlängen erscheint die erste Seite in höchstens 100 ms (Release-Build). Gemessen wird das Laden und Aufbereiten der Vorschau, ohne den Programmstart. |
| V-14 | Ab der ersten Zeile mit mehr als 5.000 Zeichen entfällt das Highlighting für den Rest der Datei, damit z. B. minimiertes JavaScript die Bedienung nicht blockiert. |
| V-15 | Schlägt das Highlighting fehl, erscheint der Text ohne Highlighting und ohne Meldung. |

### Sprachen

Diese Sprachen erkennt `ff` mindestens (V-11), weitere sind erlaubt:

- An der Dateiendung: Bash (`sh`, `bash`, `zsh`), C, C++, C#, CSS, Dart, Go, Haskell, HTML, INI, Java, JavaScript, JSON, Kotlin, Lua, Markdown, Perl, PHP, Python, R, Ruby, Rust, Scala, SQL, Swift, TOML, TypeScript, XML (auch `svg`) und YAML.
- Am Dateinamen: `Makefile`, `Dockerfile`, `CMakeLists.txt`, `Cargo.lock`, `.bashrc` und `.zshrc`.
- An der ersten Zeile: `#!` mit `sh`, `bash`, `python3`, `node`, `ruby` oder `perl`, außerdem `<?xml` und `<?php`.

## Bilder

| Kennung | Anforderung |
|---|---|
| G-1 | Eine Bilddatei ist eine Datei im Format PNG, JPEG, GIF, WebP, BMP oder TIFF. `ff` erkennt sie am Inhalt, nicht an der Dateiendung. Sind die Kopfdaten beschädigt, gilt sie als Binärdatei. |
| G-2 | Ist eine Bilddatei ausgewählt, zeigt die Vorschau Format, Abmessungen in Pixeln und Dateigröße, darunter den Hinweis "Leertaste: Vollbild-Vorschau". Das Bild selbst wird dafür nicht geladen. Beispiel: "Bilddatei (PNG, 320 x 200 Pixel, 2,0 KB)". Die Abmessungen berücksichtigen die in Fotos gespeicherte Drehung. |
| G-3 | Die Leertaste zeigt das Bild im gesamten Terminalfenster. Nur die unterste Zeile bleibt für Dateiname und Tasten reserviert. Für Textdateien gilt T-1, bei allen übrigen Einträgen hat die Leertaste keine Wirkung. |
| G-4 | Das Bild ist zentriert und behält sein Seitenverhältnis. Es wird so skaliert, dass es das Fenster in Breite oder Höhe ausfüllt, aber höchstens auf das Doppelte vergrößert (Ausnahme: G-13). Die in Fotos gespeicherte Drehung wird berücksichtigt. Bei GIF erscheint das erste Bild. |
| G-5 | Leertaste oder Esc schließt das Vollbild. Verzeichnis, Auswahl und Scrollposition sind danach unverändert. q und Ctrl+C beenden `ff`. Alle anderen Tasten haben im Vollbild keine Wirkung. |
| G-6 | Ändert sich die Fenstergröße, wird das Bild neu eingepasst. |
| G-7 | Unterstützt das Terminal ein Bildprotokoll (iTerm2, Kitty oder Sixel), erscheint das Bild in voller Qualität, sonst grob aus farbigen Halbblöcken. Meldet das Terminal mehrere Protokolle, darf `ff` das geeignetste wählen. |
| G-8 | Während des Ladens steht "Bild wird geladen" in der untersten Zeile. Solange ist die Bedienung blockiert. |
| G-9 | Lässt sich das Bild nicht laden, kehrt `ff` zur normalen Ansicht zurück und zeigt eine Meldung mit dem Fehler. |
| G-10 | Eine SVG-Datei ist eine Textdatei mit der Endung `.svg` (Groß- und Kleinschreibung egal). Die Vorschau zeigt weiterhin ihren Quelltext, Enter öffnet sie weiterhin im Editor. |
| G-11 | Bei allen Textdateien, auch SVG-Dateien, steht unten links im Rahmen der Vorschau der Hinweis "Leertaste: Vollbild-Vorschau". Reicht die Breite nicht für Hinweis und Prozentangabe (O-6), entfällt der Hinweis. |
| G-12 | Die Leertaste zeigt das gezeichnete Bild im Vollbild. G-3 und G-5 bis G-9 gelten unverändert. |
| G-13 | Das Bild wird passend zum Fenster gezeichnet und füllt es immer in Breite oder Höhe aus. Es bleibt dabei scharf, auch nach einer Änderung der Fenstergröße. |
| G-14 | Der Hintergrund des Bildes ist weiß, damit dunkle Zeichnungen ohne eigenen Hintergrund auf schwarzen Terminals sichtbar sind. |
| G-15 | Text wird mit den installierten Schriften gezeichnet. Animationen und Skripte werden nicht ausgeführt, verknüpfte Dateien und Internetadressen nicht geladen. In die SVG-Datei eingebettete Bilder werden gezeichnet. |

## Texte im Vollbild

| Kennung | Anforderung |
|---|---|
| T-1 | Die Leertaste zeigt eine Textdatei im gesamten Terminalfenster, beginnend am Textanfang. Die unterste Zeile bleibt für Dateiname, Position und Tasten reserviert. SVG-Dateien erscheinen weiterhin als Bild (G-12). |
| T-2 | Ohne Umbruch (Startzustand, siehe T-14) wird, was rechts über das Fenster hinausgeht, abgeschnitten und ist durch seitliches Scrollen erreichbar. Tabulatoren und Steuerzeichen erscheinen wie in V-2 und O-7. |
| T-3 | Das Syntax-Highlighting entspricht der Vorschau (V-10 bis V-12, V-14 und V-15). Es reicht bis zur sichtbaren Stelle und wird beim Scrollen fortgesetzt. |
| T-4 | Pfeil auf/ab scrollt um eine Zeile, Pfeil links/rechts ohne Umbruch um 8 Spalten. Einen Cursor gibt es nicht. |
| T-5 | Bild auf/ab (MacBook: fn+Pfeil auf/ab) scrollt um eine Seite mit einer Zeile Überlappung. |
| T-6 | Pos1 (MacBook: fn+Pfeil links) springt zum Textanfang, Ende (MacBook: fn+Pfeil rechts) zum Textende. Beide setzen die seitliche Position auf die erste Spalte zurück. |
| T-7 | Gescrollt wird nur so weit, dass die letzte Zeile unten und das Ende der längsten Zeile rechts im Fenster steht. Passt der Text ganz ins Fenster, haben die Tasten aus T-4 bis T-6 keine Wirkung. Ganz ins Fenster passt er, wenn alle angezeigten Zeilen und ohne Umbruch auch die längste Zeile vollständig sichtbar sind. |
| T-8 | Die unterste Zeile zeigt die Nummern der ersten und letzten sichtbaren Zeile sowie die Gesamtzahl, zum Beispiel "Zeile 1-40 von 312". In schmalen Fenstern wird zuerst der Dateiname gekürzt. Reicht auch das nicht, werden die Tasten abgeschnitten, die Position bleibt sichtbar. |
| T-9 | Es gilt die Ladegrenze aus V-7. Bei längeren Dateien ist das Textende das Ende des geladenen Teils, dort steht derselbe Hinweis wie in der Vorschau. Der Hinweis zählt in der Positionsangabe nicht als Zeile. |
| T-10 | Leertaste oder Esc schließt das Vollbild. Verzeichnis, Auswahl und Scrollposition der Vorschau sind danach unverändert, solange sich die Datei nicht ändert (siehe [Beobachten](#beobachten)). q und Ctrl+C beenden `ff`. Außer diesen und den Tasten aus T-4 bis T-6, T-14 und T-21 hat keine Taste eine Wirkung. |
| T-11 | Ändert sich die Fenstergröße, bleibt die erste sichtbare Zeile stehen, soweit T-7 es zulässt. Mit Umbruch gilt T-18. Die seitliche Position bleibt ebenfalls erhalten, soweit T-7 es zulässt. |
| T-12 | Bei leeren Dateien steht "[Leere Datei]" im Vollbild. Die Positionsangabe lautet dann "Zeile 1-1 von 1". |
| T-13 | Die Vorschau in den rechten zwei Dritteln bleibt für Textdateien unverändert erhalten, einschließlich Umbruch und Syntax-Highlighting. |
| T-14 | Die Taste u schaltet im Vollbild einer Textdatei den Umbruch ein und aus. Nach dem Start von `ff` ist er aus. Die Einstellung gilt bis zum Beenden, auch für weitere Textdateien. |
| T-15 | Umgebrochen wird an Leerzeichen und Tabulatoren, sodass Wörter ganz bleiben. Nur Wörter, die breiter als das Fenster sind, werden am Fensterrand getrennt. |
| T-16 | Leerzeichen und Tabulatoren an der Umbruchstelle, die nicht mehr in die Zeile passen, entfallen in der Anzeige. Einrückungen am Anfang einer Textzeile bleiben erhalten, Folgezeilen beginnen in der ersten Spalte. |
| T-17 | Mit Umbruch scrollen Pfeil auf/ab und Bild auf/ab nach angezeigten Zeilen. Pfeil links/rechts hat keine Wirkung. |
| T-18 | Beim Umschalten und bei Änderung der Fenstergröße bleibt die Textzeile am oberen Rand dieselbe, soweit T-7 es zulässt. Sie erscheint dann ab ihrem Anfang. Beim Umschalten beginnt die seitliche Position in der ersten Spalte. |
| T-19 | Die Positionsangabe aus T-8 zählt auch mit Umbruch die Zeilen der Datei, nicht die angezeigten. Eine teilweise sichtbare Zeile zählt mit. |
| T-20 | Die unterste Zeile nennt zusätzlich die Taste "u Umbruch". |
| T-21 | Enter schließt das Vollbild und öffnet die Textdatei im Editor. Es gelten A-1 bis A-7. Im Vollbild einer SVG-Datei oder Bilddatei hat Enter keine Wirkung (G-5). |
| T-22 | Nach dem Ende des Editors erscheint die normale Ansicht, nicht das Vollbild. |
| T-23 | Die unterste Zeile nennt zusätzlich die Taste "Enter Editor". |

## Metadaten

| Kennung | Zeile | Inhalt |
|---|---|---|
| M-1 | Typ | Verzeichnis, Textdatei, SVG-Datei, ZIP-Archiv, Bilddatei, Binärdatei oder Spezialdatei, bei nicht lesbaren Dateien nur "Datei". Bei Links mit Zusatz "-Link", bei defekten Links "Defekter Link". |
| M-2 | Größe | Größe in Byte, KB, MB, GB oder TB (Faktor 1024), ab KB mit einer Nachkommastelle und Dezimalkomma. Beispiele: "512 Byte", "2,0 KB". TB ist die größte Einheit. |
| M-3 | Inhalt | Ersetzt bei Verzeichnissen die Größe: Anzahl der direkt enthaltenen Einträge. Beispiele: "1 Eintrag", "12 Einträge". |
| M-4 | Geändert | Änderungsdatum in Ortszeit, Format `TT.MM.JJJJ HH:MM`. |
| M-5 | Rechte | Schreibweise wie bei `ls -l`, ohne Typzeichen und Sonderbits, zum Beispiel `rw-r--r--`. |

| Kennung | Anforderung |
|---|---|
| M-6 | Bei Links gelten Größe, Datum und Rechte des Ziels, bei defekten Links die des Links selbst. |
| M-7 | Nicht ermittelbare Werte erscheinen als "unbekannt". |

## Bearbeiten

| Kennung | Anforderung |
|---|---|
| A-1 | Nur Textdateien lassen sich bearbeiten. Der Editor öffnet immer die vollständige Datei, auch wenn die Vorschau gekürzt ist. |
| A-2 | `ff` übergibt das Terminal an den Editor und übernimmt es nach dessen Ende wieder. Das Arbeitsverzeichnis des Editors ist das aktuelle Verzeichnis. |
| A-3 | Danach liest `ff` das Verzeichnis neu und behält Auswahl und Scrollposition bei. Existiert die Datei nicht mehr, gilt B-9. |
| A-4 | Ctrl+C im Editor oder einem daraus gestarteten Befehl beendet `ff` nicht. |
| A-5 | Startet der Editor nicht, nennt eine Meldung den Befehl und `ff` läuft weiter. Auf `vi` weicht `ff` dann nicht aus, damit ein Tippfehler in `$EDITOR` auffällt. |
| A-6 | Ist die Umgebungsvariable `$EDITOR` gesetzt, öffnet `ff` Textdateien mit dem dort eingetragenen Befehl. Ist sie nicht gesetzt oder leer, startet `vi`. `$VISUAL` wird nicht beachtet. |
| A-7 | Der Befehl darf Zusätze enthalten, zum Beispiel `code --wait`. Er wird wie bei `git` von der Shell ausgewertet, Pfade mit Leerzeichen müssen also in Anführungszeichen stehen. Der Pfad der Datei kommt unverändert beim Editor an, auch mit Leerzeichen, Anführungszeichen oder `$`. |

## Anlegen

| Kennung | Anforderung |
|---|---|
| N-1 | Die Taste n fragt nach dem Namen einer neuen Datei, N (Shift+n) nach dem eines neuen Verzeichnisses. Angelegt wird im aktuellen Verzeichnis. |
| N-2 | Die Eingabe ersetzt die Tastenhilfe und zeigt "Neue Datei:" oder "Neues Verzeichnis:" und den bisher eingegebenen Namen. Alle druckbaren Zeichen gehören zum Namen, die Rücktaste löscht das letzte. Ctrl+C beendet `ff`, ohne etwas anzulegen. Schreibmarke und Kürzung wie in S-1. |
| N-3 | Enter legt die leere Datei oder das leere Verzeichnis an. Esc bricht ab, ebenso Enter ohne Namen. Auswahl und Scrollposition sind nach dem Abbruch unverändert. Rechte wie bei anderen Programmen: `rw-rw-rw-` für Dateien und `rwxrwxrwx` für Verzeichnisse, abzüglich der umask. |
| N-4 | Danach liest `ff` das Verzeichnis neu und wählt den neuen Eintrag aus. Enter öffnet dann die Datei im Editor (B-3) oder wechselt in das Verzeichnis (B-2). Die Liste scrollt nur so weit, dass er sichtbar ist. |
| N-5 | Bestehende Einträge werden nie überschrieben oder verändert. Gibt es den Namen schon, erscheint "Gibt es schon" und die Eingabe bleibt zum Korrigieren offen. Ob Groß- und Kleinschreibung zählt, entscheidet das Dateisystem (unter macOS meist nicht). |
| N-6 | Der Name darf keinen Schrägstrich enthalten und nicht `.` oder `..` lauten. Enter zeigt dann "Name nicht erlaubt", die Eingabe bleibt offen. Verschachtelte Pfade lassen sich also nicht in einem Schritt anlegen. |
| N-7 | Namen mit Punkt am Anfang sind erlaubt und erzeugen versteckte Einträge (E-4). |
| N-8 | Bei anderen Fehlern, zum Beispiel fehlenden Rechten, endet die Eingabe und eine Meldung nennt Name und Fehler. |

## Löschen

| Kennung | Anforderung |
|---|---|
| L-1 | Die Taste x fragt nach, ob die Auswahl gelöscht werden soll. Bis zur Bestätigung wird nichts verändert. |
| L-2 | Die Rückfrage ersetzt die Tastenhilfe. Sie nennt den Namen, bei Verzeichnissen die Anzahl aller enthaltenen Einträge einschließlich Unterverzeichnissen, sowie die Tasten Enter und Esc. In schmalen Fenstern wird der Name gekürzt, damit die Tasten sichtbar bleiben. Das ausgewählte Verzeichnis selbst zählt nicht mit. Bei Links entfällt die Anzahl. |
| L-3 | Enter löscht, Esc bricht ab. Ctrl+C beendet `ff`, ohne zu löschen. Alle anderen Tasten haben während der Rückfrage keine Wirkung. |
| L-4 | Gelöscht wird endgültig, nicht in den Papierkorb. Verzeichnisse werden mit ihrem gesamten Inhalt gelöscht. |
| L-5 | Bei symbolischen Links wird nur der Link gelöscht, nie sein Ziel. Das gilt auch für Links innerhalb eines Verzeichnisses. |
| L-6 | `..` lässt sich nicht löschen. `ff` zeigt stattdessen eine Meldung. |
| L-7 | Gelöscht wird nur, was bei der Rückfrage gezählt wurde. Kommt danach in einem betroffenen Verzeichnis etwas hinzu, bleiben der neue Eintrag und seine übergeordneten Verzeichnisse erhalten und es gilt L-8. |
| L-8 | Beim ersten Fehler stoppt das Löschen. Die Meldung nennt den Pfad ab dem aktuellen Verzeichnis, den Fehler und die Anzahl der bereits gelöschten Einträge. Lässt sich ein Verzeichnis schon beim Zählen nicht vollständig lesen, erscheint statt der Rückfrage eine Meldung. Der Inhalt eines Verzeichnisses wird vor dem Verzeichnis gelöscht. Gelöschte Unterverzeichnisse zählen mit. |
| L-9 | Danach liest `ff` das Verzeichnis neu. Ausgewählt ist der Eintrag, der an die Stelle des gelöschten rückt, sonst der letzte. |

## Beobachten

| Kennung | Anforderung |
|---|---|
| W-1 | `ff` prüft das aktuelle Verzeichnis jede Sekunde auf Änderungen und zeigt sie ohne Tastendruck an. Dauert eine Prüfung lange, zum Beispiel auf Netzlaufwerken, wird die Pause auf das Zehnfache dieser Dauer verlängert. Die Pause beginnt am Ende der Prüfung. |
| W-2 | Neue Einträge erscheinen an ihrer Stelle in der Sortierung (E-2), gelöschte verschwinden. Ausgewählt bleibt derselbe Eintrag, auch wenn er verrutscht. Verschwindet er selbst, rückt der nächste noch vorhandene Eintrag unterhalb nach, sonst ist der letzte ausgewählt. |
| W-3 | Ändern sich Änderungsdatum oder Größe der Auswahl, werden Vorschau und Metadaten neu geladen. Ist ein Verzeichnis ausgewählt, gilt das, wenn darin direkt Einträge hinzukommen oder verschwinden. Bei Links zählt das Ziel. Geänderte Rechte allein lösen kein Neuladen aus, Inhalte werden nicht verglichen. |
| W-4 | Beim Neuladen bleibt die Scrollposition erhalten. Steht eine scrollbare Vorschau am Ende, bleibt sie am Ende und folgt so einer wachsenden Datei. Erhalten bleibt die oberste angezeigte Zeile. Füllt der restliche Inhalt den Bereich nicht mehr, steht die Vorschau am neuen Ende. |
| W-5 | W-3 und W-4 gelten auch für Textdateien im Vollbild, Umbruch und seitliche Position bleiben erhalten. Ist die Datei gelöscht oder keine Textdatei mehr, erscheint die normale Ansicht. Bilder und SVG-Dateien im Vollbild werden nicht aktualisiert. |
| W-6 | Neue und geänderte Einträge tragen 10 Sekunden lang rechts in der Liste die Markierung "●". Bei Verzeichnissen gilt als Änderung nur, dass darin direkt Einträge hinzukommen oder verschwinden. Es gilt der Maßstab aus W-3. Die Frist beginnt, wenn `ff` die Änderung bemerkt, und gilt auch für eigene Änderungen, zum Beispiel nach dem Anlegen oder Bearbeiten. Zu lange Namen werden für die Markierung rechts abgeschnitten. `..` wird nie markiert, ein Verzeichniswechsel entfernt alle Markierungen. |
| W-7 | Während Sucheingabe, Namenseingabe, Rückfrage zum Löschen und Bearbeiten im Editor ruht die Beobachtung, damit sich nichts unter der Eingabe verschiebt. Danach wird sofort geprüft. |
| W-8 | Meldungen bleiben beim Aktualisieren bis zum nächsten Tastendruck stehen. Das gilt auch für Fehlermeldungen, deren Ursache inzwischen behoben ist. |
| W-9 | Lässt sich das aktuelle Verzeichnis nicht mehr lesen, zum Beispiel weil es gelöscht wurde, bleiben die letzten Einträge stehen und eine Meldung nennt den Fehler. Die Prüfung läuft weiter. Ein Vollbild mit Text wird dafür geschlossen. |
| W-10 | Unterverzeichnisse werden nicht beobachtet, abgesehen von W-3 und W-6. |

`ff` prüft regelmäßig, statt Ereignisse des Betriebssystems auszuwerten. Das funktioniert auf allen Laufwerken gleich und braucht keine weitere Bibliothek.

## Referenzumsetzung

Dieser Abschnitt beschreibt das Programm in diesem Repo und ist für andere Umsetzungen nicht verbindlich.

`ff` ist in Rust (Edition 2024) geschrieben und nutzt `ratatui` für die Darstellung, `syntect` für das Syntax-Highlighting und `two-face` für die Sprachdefinitionen. Bilder liest `image`, `ratatui-image` zeigt sie an, `resvg` zeichnet SVG-Dateien.

## Bekannte Grenzen

Diese Punkte beschreiben den heutigen Stand. Sie sind keine Entscheidung gegen eine spätere Umsetzung.

- Kopieren, Verschieben und Umbenennen von Einträgen gibt es nicht.
- Suche in Unterverzeichnissen und Dateiinhalten, Filter und wählbare Sortierung gibt es nicht.
- Beobachtet wird nur das aktuelle Verzeichnis. Änderungen in Unterverzeichnissen erscheinen nur nach W-3 und W-6.
- Das Laden blockiert die Bedienung. Sehr große Verzeichnisse oder langsame Laufwerke können zu Verzögerungen führen.
- Von Archiven werden nur ZIP-Dateien unterstützt.
- HEIC, PDF und komprimierte SVG-Dateien (`.svgz`) werden nicht als Bild angezeigt.

## Geplant

### Sauber starten und beenden

- Status: Freigegeben
- Ziel: `ff` soll bei Startfehlern verständlich melden, was los ist, und das Terminal auch dann benutzbar hinterlassen, wenn es von außen beendet wird. Zielversion ist 0.10.0.
- Heutiges Verhalten: Ohne Terminal stürzt `ff` mit einer technischen Meldung ab. Ist das Startverzeichnis nicht lesbar, erscheint eine technische Meldung ohne Pfad. Nach SIGTERM bleibt das Terminal im Vollbildmodus von `ff`.
- Anforderungen:
  - R-6: Ist die Ein- oder Ausgabe kein Terminal, startet `ff` nicht. Auf der Standardfehlerausgabe steht "ff braucht ein Terminal", der Exit-Code ist 1.
  - R-7: Ist das Startverzeichnis nicht lesbar, startet `ff` nicht. Auf der Standardfehlerausgabe steht `<Pfad>: <Fehler>`, der Exit-Code ist 1.
  - R-8: Bei SIGTERM und SIGHUP beendet sich `ff` und stellt vorher den normalen Zustand des Terminals wieder her. Eine offene Rückfrage oder Eingabe wird dabei verworfen.
- Geänderte Anforderungen: keine.
- Offene Fragen: keine.

Vorlage für neue Einträge:

```markdown
### <Titel der Erweiterung>

- Status: Entwurf | Freigegeben
- Ziel: <Welches Problem löst die Erweiterung?>
- Anforderungen: <Kennung und prüfbares Verhalten, auch im Fehlerfall>
- Geänderte Anforderungen: <Kennungen bestehender Anforderungen, die sich ändern oder entfallen>
- Offene Fragen: <Was muss vor der Freigabe geklärt sein?>
```
