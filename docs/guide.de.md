# Anleitung

[English](guide.md)

Die Anleitung nennt die Tasten von Linux und Windows. Unter macOS gilt <kbd>⌘</kbd> statt
<kbd>Strg</kbd>.

## Die Projektliste

Codepick ermittelt den Stand jedes Projekts selbst. Jede Zeile zeigt, was Aufmerksamkeit braucht:

- ein Agent wartet auf Antwort oder bittet um Erlaubnis,
- es gibt neue Agenten-Commits, die du noch nicht bestätigt hast,
- es gibt offene Änderungen oder nicht gepushte Commits.

Unter der Liste steht zum gewählten Projekt der nächste Schritt oder was dort zuletzt geschah.

Tippen sucht in Namen, Pfaden, Editoren, Notizen und Stand. Mehrere Wörter grenzen ein, und
Abkürzungen funktionieren: `cpo` findet `customer-portal`. <kbd>Enter</kbd> öffnet das Projekt.

Die Projekte stammen aus der VS-Code-Familie, aus den Sitzungen deiner Agenten und aus Ordnern,
die du in den Einstellungen wählst. Was noch niemand geöffnet hat, steht zuletzt unter
„Gefunden“. <kbd>Strg</kbd> <kbd>D</kbd> fügt einen beliebigen Ordner hinzu, <kbd>Strg</kbd>
<kbd>Umschalt</kbd> <kbd>H</kbd> blendet ein Projekt aus, bis die Einstellungen es zurückholen.

## Das Briefing

<kbd>Strg</kbd> <kbd>B</kbd> zeigt, wo das gewählte Projekt steht: neue Commits, die letzten
Sitzungen und was du darin entschieden hast. Es nennt auch die Datei, in der du warst, wenn ein
Editor der VS-Code-Familie sie kennt, sonst die neueste Änderung laut Git.

<img src="images/briefing-german.png" alt="Ein Briefing mit nächstem Schritt, Ziel, Stand, Änderungen, Gründen, Offenem und einer Frage" width="720">

**Aufbereiten** (<kbd>Strg</kbd> <kbd>R</kbd>) lässt Claude Code oder Codex aus diesen Fakten das
machen, was du im Bild siehst. Mit den Fragen am Ende prüfst du dein eigenes Verständnis. Dabei
gehen Daten an den Agenten, siehe [Was die KI bekommt](#was-die-ki-bekommt).

**Verstanden** (<kbd>Strg</kbd> <kbd>U</kbd>) merkt sich den angezeigten Commit. Danach gilt nur
Neueres als neu. Vor dem ersten Mal zählen die letzten 14 Tage, höchstens 100 Commits.

Agenten-Commits erkennt Codepick am Autor oder an einer Zeile `Co-Authored-By`. Alle anderen
zählen als von Menschen geschrieben.

### Was die KI bekommt

Nichts, solange du nicht „Aufbereiten“ drückst oder in den Einstellungen „Von selbst aufbereiten“
einschaltest. Dann bekommt dein eigenes Claude Code oder Codex:

- den Namen des Projekts und den Branch,
- Namen offener Dateien und Commit-Texte,
- Ausschnitte der letzten drei Sitzungen: deine Aufträge, bearbeitete Dateien, letzte Antwort.

Dateiinhalte liest Codepick dafür nicht, eine Sitzung kann aber welche zitieren. Ein Ausschnitt
einer Codex-Sitzung kann so auch an Claude gehen und umgekehrt. Bekannte Schlüsselformate werden
maskiert, das ist keine Garantie. Notizen werden nie gesendet.

Claude Code läuft dabei ohne Werkzeuge, Codex in seiner Nur-Lesen-Sandbox, beide in einem leeren
Ordner.

„Von selbst aufbereiten“ ist anfangs aus. Eingeschaltet erneuert es bei jedem Öffnen des Fensters
höchstens zwei Projekte, die in der letzten Woche aktiv waren, und versucht es je Projekt
höchstens alle 30 Minuten. Nur gefundene Projekte bleiben außen vor.

## Agenten-Sitzungen

<kbd>Strg</kbd> <kbd>S</kbd> zeigt vergangene Sitzungen von Claude Code, Codex, OpenCode und
Freehand in diesem Projekt: deine Aufträge, das Ergebnis, die Commits aus dieser Zeit und die
bearbeiteten Dateien. <kbd>Enter</kbd> setzt die gewählte in deinem Terminal fort.

<img src="images/sessions-german.png" alt="Vergangene Sitzungen eines Projekts, eine davon mit Aufträgen, Ergebnis und Commits" width="720">

<kbd>Strg</kbd> <kbd>N</kbd> beginnt eine neue Sitzung mit deinem bevorzugten Agenten, mit
<kbd>Strg</kbd> <kbd>Umschalt</kbd> <kbd>N</kbd> wählst du einen anderen.

Codepick liest die Sitzungen nur. Commits ordnet es ihnen über die Zeit zu, und Dateien, die ein
Agent über Shell-Befehle ändert, fehlen in der Liste.

## Entscheidungen

<kbd>Strg</kbd> <kbd>J</kbd> zeigt, was Agenten dich in diesem Projekt gefragt haben: was noch
offen ist und was du geantwortet hast. Du musst nichts aufschreiben, und keine KI ist beteiligt.

<img src="images/decisions-german.png" alt="Eine offene Frage eines Agenten und eine frühere mit der Antwort" width="720">

Als Entscheidung gilt, was du direkt nach einer Frage des Agenten geschrieben hast. Ein bloßes Ja
auf die Frage, ob er committen soll, zählt nicht. Das ist eine Näherung: Hast du die Frage
übergangen und etwas anderes geschrieben, steht das als Antwort da.

Agenten löschen ihre Sitzungen nach einer Weile. Codepick bewahrt die Entscheidungen auf,
[verschlüsselt](#deine-daten). „Entscheidungen merken“ in den Einstellungen schaltet das ab.

## Notizen

<kbd>Strg</kbd> <kbd>M</kbd> öffnet eine Zeile für das, was Git und Sitzungen nicht zeigen, und
einen Status wie „Blockiert“. Beides steht in der Liste, und die Suche findet es.

## Was Enter öffnet

Codepick nimmt das Erste, das es davon gibt:

1. was du für dieses Projekt mit <kbd>Strg</kbd> <kbd>E</kbd> gewählt hast,
2. was du in den Einstellungen für alle Projekte gewählt hast,
3. den Editor, in dem das Projekt zuletzt offen war,
4. den ersten installierten Editor.

Auch ein Agent lässt sich wählen, dann beginnt <kbd>Enter</kbd> eine Sitzung. „Eigenes Programm …“
nimmt den Namen oder den ganzen Pfad eines beliebigen Programms, ohne Argumente.

## Tasten

| Taste | Aktion |
|---|---|
| <kbd>↑</kbd> <kbd>↓</kbd> | Projekt wählen |
| <kbd>Enter</kbd> | öffnen |
| <kbd>Umschalt</kbd> <kbd>Enter</kbd> | in neuem Fenster öffnen |
| <kbd>Strg</kbd> <kbd>1</kbd> bis <kbd>9</kbd> | diesen Treffer öffnen |
| <kbd>Strg</kbd> <kbd>B</kbd> | Briefing |
| <kbd>Strg</kbd> <kbd>S</kbd> | Agenten-Sitzungen |
| <kbd>Strg</kbd> <kbd>J</kbd> | Entscheidungen |
| <kbd>Strg</kbd> <kbd>N</kbd> | neue Sitzung mit dem bevorzugten Agenten |
| <kbd>Strg</kbd> <kbd>Umschalt</kbd> <kbd>N</kbd> | neue Sitzung mit einem anderen Agenten |
| <kbd>Strg</kbd> <kbd>M</kbd> | Notiz und Status |
| <kbd>Strg</kbd> <kbd>E</kbd> | wählen, was Enter öffnet |
| <kbd>Strg</kbd> <kbd>P</kbd> | anheften oder lösen |
| <kbd>Strg</kbd> <kbd>O</kbd> | im Dateimanager zeigen |
| <kbd>Strg</kbd> <kbd>C</kbd> | Pfad kopieren |
| <kbd>Strg</kbd> <kbd>D</kbd> | Ordner hinzufügen |
| <kbd>Strg</kbd> <kbd>Umschalt</kbd> <kbd>H</kbd> | aus der Liste ausblenden |
| <kbd>Strg</kbd> <kbd>K</kbd> | alle Aktionen |
| <kbd>Strg</kbd> <kbd>L</kbd> | zurück zur Suche |
| <kbd>Strg</kbd> <kbd>,</kbd> | Einstellungen |
| <kbd>Esc</kbd> | Seite oder Fenster schließen; Codepick bleibt im Hintergrund |
| <kbd>Strg</kbd> <kbd>Q</kbd> | Codepick beenden |

Im Briefing bereitet <kbd>Strg</kbd> <kbd>R</kbd> auf, und <kbd>Strg</kbd> <kbd>U</kbd> heißt
„Verstanden“. Unter macOS schließt <kbd>Cmd</kbd> <kbd>W</kbd> das Fenster von jeder Seite aus.

### Aus jedem Programm

<kbd>Strg</kbd> <kbd>Alt</kbd> <kbd>O</kbd> öffnet und schließt das Fenster von überall, auch
unter macOS, solange Codepick läuft. Diese Tasten lassen sich in den Einstellungen ändern, die im
Fenster sind fest. „Beim Anmelden starten“ sorgt dafür, dass es läuft.

Unter Wayland dürfen Programme nicht überall auf Tasten hören. Weise dort in den Einstellungen
deines Desktops `codepick-desktop` eine Taste zu. Für Hyprland:

```ini
bind = CTRL ALT, O, exec, codepick-desktop
```

## Einstellungen

<kbd>Strg</kbd> <kbd>,</kbd> öffnet sie. Änderungen gelten sofort.

<img src="images/settings-german.png" alt="Die Einstellungen mit Tastenkürzel, Sprache, der Aktion für Enter und Benachrichtigungen" width="720">

- **Allgemein**: das Tastenkürzel, der Start beim Anmelden, das Symbol, die Sprache und was
  <kbd>Enter</kbd> öffnet.
- **Benachrichtigungen**: alle zusammen oder jede Art einzeln.
- **Projekte finden**: ob Projekte zählen, in denen Agenten gearbeitet haben, und welche Ordner
  drei Ebenen tief durchsucht werden. Sonst wird nichts auf deiner Platte durchsucht.
- **Coding-Agenten**: der bevorzugte, „Von selbst aufbereiten“, „Entscheidungen merken“ und das
  Terminal, in dem Agenten laufen. Schaltest du die Sitzungen eines Agenten ab, werden sie nicht
  gelesen, und er wird nicht angeboten.
- **Ausgeblendete Projekte** holst du hier zurück.

## Benachrichtigungen

Solange Codepick läuft, sieht es alle zehn Minuten nach deinen Projekten, auch ohne Fenster:

| Meldung | Wann |
|---|---|
| Ein Agent wartet auf dich | seine Frage ist zehn Minuten alt, oder eine Minute, wenn er um Erlaubnis bittet und [sein Hook](cli.md#agents-that-ask-for-permission) eingerichtet ist |
| Es hat sich viel getan | fünf Agenten-Commits oder 300 Zeilen, die du nicht bestätigt hast, höchstens täglich |
| Ein neues Briefing ist fertig | du hast es noch nicht gesehen |
| Eine Notiz ist vielleicht veraltet | sie ist älter als eine Woche, und seitdem ist viel passiert; höchstens alle zwei Wochen |

Ein Klick führt zur Sitzung, zum Briefing oder zur Notiz. Es kommt höchstens eine Meldung je
Projekt und drei auf einmal. Der erste Blick auf ein Projekt ist nur eine Bestandsaufnahme.

Unter macOS brauchen Benachrichtigungen `Codepick.app`. Unter GNOME braucht das Symbol im Panel
eine Erweiterung für solche Symbole, Benachrichtigungen gehen auch ohne.

## Deine Daten

| System | Ordner |
|---|---|
| Linux | `~/.local/share/codepick` |
| macOS | `~/Library/Application Support/codepick` |
| Windows | `%LOCALAPPDATA%\codepick` |

- `projects.sqlite3` enthält Einstellungen, Notizen, Briefings und Pfade. Die Datei ist nicht
  verschlüsselt.
- `decisions.db` enthält, was Agenten fragten und du geantwortet hast, mit SQLCipher
  verschlüsselt. Der Schlüssel liegt im Schlüsselbund deines Systems. Ohne Schlüsselbund wird
  nichts gemerkt. Um alle Entscheidungen zu vergessen, beende Codepick und lösche diese Datei.

Die Verschlüsselung schützt Backups und Kopien, aber nicht vor Programmen, die unter deinem Konto
laufen. Git und die Sitzungen deiner Agenten werden nur gelesen, nie verändert.

[Codepick zu entfernen](install.de.md) lässt diesen Ordner stehen. Lösche ihn selbst, wenn du ihn
nicht mehr brauchst.
