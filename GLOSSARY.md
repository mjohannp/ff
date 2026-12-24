# ff

Dateimanager für das Terminal, der einen schnellen Überblick über eine Verzeichnisstruktur gibt.

## Sprache

**Eintrag**:
Ein Element des aktuellen Verzeichnisses: Verzeichnis, Datei oder Spezialdatei.
_Vermeiden_: Item, Objekt

**Aktuelles Verzeichnis**:
Das Verzeichnis, dessen Einträge links stehen.
_Vermeiden_: Arbeitsverzeichnis, Ordner

**Auswahl**:
Der eine Eintrag, auf dem der Balken steht. Sie bestimmt die Vorschau.
_Vermeiden_: Cursor, Markierung, Fokus

**Vorschau**:
Der nur lesbare Einblick in die Auswahl: Dateianfang, Verzeichnisinhalt, Archivinhalt oder Hinweis.
_Vermeiden_: Anzeige, Viewer

**Metadaten**:
Angaben über die Auswahl statt ihres Inhalts: Typ, Größe oder Anzahl der Einträge, Änderungsdatum, Rechte.
_Vermeiden_: Details, Eigenschaften, Info

**Testlauf**:
Mit `--dry-run` gestartetes `ff`, das beim Löschen nur anzeigt, was gelöscht würde.
_Vermeiden_: Simulation, Probelauf

**Textdatei**:
Eine Datei, deren geladener Anfang als Text lesbar ist, unabhängig von der Dateiendung. Nur sie lässt sich bearbeiten. Im Vollbild erscheint sie ohne Umbruch, der sich zuschalten lässt.

**SVG-Datei**:
Eine Textdatei mit der Endung `.svg`. Sie lässt sich bearbeiten und im Vollbild als Bild anzeigen.

**Archiv**:
Eine ZIP-Datei. Die Vorschau listet ihren Inhalt auf, bearbeiten lässt sie sich nicht.

**Bilddatei**:
Eine Datei im Format PNG, JPEG, GIF, WebP, BMP oder TIFF, unabhängig von der Dateiendung. Das Bild selbst erscheint nur im Vollbild.
_Vermeiden_: Grafik, Foto

**Binärdatei**:
Jede lesbare Datei, die weder Textdatei noch Archiv noch Bilddatei ist. Die Vorschau zeigt nur einen Hinweis. Nicht lesbare Dateien sind keine Binärdateien, ihr Typ lautet nur "Datei".
