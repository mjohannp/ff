# ff

`ff` steht für "files & folders": ein einfacher Dateimanager für das Terminal in der Optik des Norton Commander. Links (1/3) stehen das aktuelle Verzeichnis und darunter die Metadaten der Auswahl, rechts (2/3) ihre Vorschau.

## Installation

Voraussetzung: Rust (cargo) und ein Editor, ohne `$EDITOR` ist das `vi`.

```sh
cargo install --path .
```

Danach im gewünschten Verzeichnis `ff` starten.

## Tasten

| Taste | Wirkung |
|---|---|
| Pfeil auf/ab | Auswahl bewegen |
| Enter | In das Verzeichnis wechseln oder Textdatei im Editor öffnen |
| Esc oder Enter auf `..` | Eine Verzeichnisebene zurück |
| Bild auf/ab (MacBook: fn+Pfeil) | Vorschau scrollen |
| Leertaste | Textdatei, Bilddatei oder SVG-Datei im Vollbild anzeigen, Leertaste oder Esc schließt es |
| / | Eintrag suchen: springt beim Tippen zum ersten Treffer, Enter behält ihn, Esc bricht ab |
| s | Zum nächsten Treffer springen |
| n | Neue leere Datei anlegen (Enter legt an, Esc bricht ab) |
| N (Shift+n) | Neues Verzeichnis anlegen (Enter legt an, Esc bricht ab) |
| x | Auswahl nach Rückfrage endgültig löschen (Enter löscht, Esc bricht ab) |
| q, Ctrl+C | Beenden |

Im Vollbild einer Textdatei:

| Taste | Wirkung |
|---|---|
| Pfeiltasten | Zeilenweise und (ohne Umbruch) seitlich scrollen |
| u | Umbruch an Wortgrenzen ein- und ausschalten, gilt bis zum Beenden |
| Enter | Im Editor öffnen, danach erscheint die normale Ansicht |
| Bild auf/ab (MacBook: fn+Pfeil auf/ab) | Seitenweise scrollen |
| Pos1/Ende (MacBook: fn+Pfeil links/rechts) | Zum Textanfang oder Textende springen |

## Verhalten

- Änderungen im aktuellen Verzeichnis, zum Beispiel durch einen Coding Agent, erscheinen spätestens nach etwa einer Sekunde. Neue und geänderte Einträge tragen 10 Sekunden lang ein "●", auch im Vollbild wird der Text aktualisiert. Unterverzeichnisse werden nicht beobachtet.
- Bei Verzeichnissen zeigt die Vorschau deren Inhalt.
- Bei Textdateien in einer erkannten Sprache zeigt die Vorschau Syntax-Highlighting in den Farben des Terminals.
- Die Metadaten zeigen Typ, Größe (bei Verzeichnissen die Anzahl der Einträge), Änderungsdatum und Rechte. In Fenstern mit weniger als 15 Zeilen entfallen sie.
- Bei ZIP-Dateien (Endung `.zip`) listet die Vorschau den Inhalt mit entpackter Größe auf.
- Bilder (PNG, JPEG, GIF, WebP, BMP, TIFF, SVG) erscheinen im Vollbild. Volle Qualität erfordert ein Terminal mit Bildprotokoll, zum Beispiel iTerm2, Kitty oder Ghostty. Sonst besteht das Bild aus groben Farbblöcken.
- Andere Binärdateien erhalten nur einen Hinweis und lassen sich nicht öffnen.
- Verzeichnisse werden mit ihrem gesamten Inhalt gelöscht, bei Links nur der Link. Einen Papierkorb gibt es nicht.
- Textdateien öffnen sich im Editor aus `$EDITOR`, sonst in `vi`. Editoren mit eigenem Fenster brauchen einen Zusatz zum Warten, zum Beispiel `export EDITOR="code --wait"`.
- Die Vorschau lädt höchstens die ersten 256 KB einer Datei.

## Autor

Michael Johannhanwahr
- GitHub: https://github.com/mjohannp
- LinkedIn: https://www.linkedin.com/in/michael-johannhanwahr-08a07a404/
- E-Mail: mj123@web.de

Entwickelt mit Unterstützung von KI: Claude Opus 5.6 (Anthropic)
