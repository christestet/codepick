# Anleitung

[English](guide.md) · [Zurück zur README](../README.de.md)

> Diese Anleitung beschreibt die veröffentlichten Versionen bis 0.8 mit ihrer
> Kommandozeile. Die Rust-App in `crates/` arbeitet im Fenster genauso; ihre Tasten und
> Seiten stehen in [desktop.md](desktop.md) (Englisch).

## Wieder einsteigen

Codepick leitet den Stand jedes Projekts selbst ab. Nichts davon musst du pflegen.

- Jede Zeile zeigt, was Aufmerksamkeit braucht: ein Agent wartet auf Antwort,
  neue Agent-Commits, offene Änderungen, nicht gepushte Commits.
- Unten steht zum gewählten Projekt der nächste Schritt oder die letzte
  Agenten-Sitzung mit deiner letzten Anfrage.
- **Strg+B öffnet das Briefing**: Ziel, Stand, Änderungen, Gründe, Offenes und
  Verständnisfragen, dazu die neuen Commits und Sitzungen.
  „Verstanden“ merkt sich den angezeigten Commit. Danach zählt nur, was neu ist.
- „Aufbereiten“ lässt Claude Code (Modell Haiku) oder Codex die Fakten
  zusammenfassen. Auf Wunsch geschieht das beim Öffnen automatisch für höchstens
  zwei aktive Projekte, je Projekt alle 30 Minuten. Das ist anfangs aus.

- **Strg+S zeigt vergangene Agenten-Sitzungen** von Claude Code, Codex und OpenCode:
  deine Aufträge der Reihe nach, das Ergebnis, Commits aus dieser Zeit und bearbeitete
  Dateien. Von dort lässt sich jede der letzten 20 Sitzungen fortsetzen.

Quellen sind Git und die lokalen Sitzungsdaten der Agenten, Codepick liest sie nur.
Commits werden über die Zeit zugeordnet. Dateien, die ein Agent über
Shell-Befehle ändert, fehlen in der Dateiliste.
Agent-Commits erkennt Codepick an Autor oder Co-Authored-By. Ohne eine solche
Zeile zählt ein Commit als menschlich. Ohne „Verstanden“ gelten die letzten 14 Tage,
gezählt werden höchstens 100 Commits.

### Was die KI bekommt

Nur bei „Aufbereiten“ oder aktivierter Automatik: Projektname, Branch, Dateinamen,
Commit-Texte und Ausschnitte der letzten drei Sitzungen (Aufträge, bearbeitete
Dateien, letzte Antwort). Dateiinhalte werden nicht eigens gelesen.
Eine Codex-Sitzung kann so auch an Claude gehen und umgekehrt. Bekannte
Schlüsselformate werden maskiert, das ist aber keine Garantie. Vorab ansehen:

    ~/.local/lib/codepick/codepick-core material PFAD

Die Automatik lässt Projekte aus, die nur gefunden wurden.

Claude läuft dabei ohne Werkzeuge, Codex in der Nur-Lesen-Sandbox.

## Coding-Agenten im Terminal

- Alt+Enter startet deinen Agenten im Projektordner, Alt+Umschalt+Enter setzt die
  letzte Sitzung fort (mit Strg geht es auch). Strg+G wählt Agent, Sitzung und Terminal.
- Unter Strg+E lässt sich ein Agent als Enter-Aktion eines Projekts festlegen.
- Erkannt werden Claude Code, Codex und OpenCode, auch in ~/.local/bin,
  ~/.opencode/bin und ähnlichen Ordnern außerhalb des PATH.
- Terminals: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal,
  Konsole, XTerm und xdg-terminal-exec. Nach dem Agenten bleibt die Shell offen.

## Tasten

Das sind die Standards, ändern lassen sie sich in den Einstellungen.

- Strg+K oder Rechtsklick öffnet die Aktionen. Strg+L markiert die Suche.
- Strg+C kopiert den Pfad, wenn kein Suchtext markiert ist.

- Tippen sucht in Namen und Pfaden. Mehrere Wörter und Kürzel wie vsc funktionieren.
- ↑ ↓ auswählen, Enter im vorhandenen Fenster öffnen, Umschalt+Enter neues Fenster.
- Strg+1 bis Strg+9 öffnen den entsprechenden Treffer (mit Alt geht es auch). Esc schließt.
- Strg+P pinnt oder löst, Strg+O öffnet den Ordner, Strg+T öffnet dein Terminal
  im Projektverzeichnis.
- Im Briefing: Strg+R bereitet auf, Strg+U heißt „Verstanden“, Strg+S zeigt alle
  Sitzungen. In den Sitzungen setzt Enter die gewählte fort.

Mit Toshy oder ähnlichen Mac-Umbelegungen kommt Cmd als Strg an. Option+Buchstabe
tippt dort Sonderzeichen, deshalb ist nichts allein über Alt+Buchstabe erreichbar.

## Einstellungen

Zu öffnen über das Zahnrad in der Palette, Strg+Komma, das Menü des Panel-Symbols oder
codepick --settings. Änderungen gelten sofort, jede Seite lässt sich zurücksetzen.

- **Werkzeuge**: welche Agenten und Editoren mitmachen, womit Enter öffnet, welcher
  Agent und welches Terminal bevorzugt werden. Anfangs ist alles Gefundene an, neu
  Installiertes kommt von selbst dazu. Für Zed ganz ohne Agent: alle Agenten ausschalten
  und Zed wählen. Ein ausgeschalteter Agent wird nicht angeboten, seine Sitzungen
  werden nicht gelesen.
- **Projekte**: in welchen Ordnern nach Git-Projekten gesucht wird, bis drei Ebenen tief.
  Übliche Namen wie ~/Work oder ~/dev werden vorgeschlagen, durchsucht wird erst nach
  deiner Zustimmung. Projekte, in denen deine Agenten gearbeitet haben, kommen dazu, das
  ist abschaltbar. Funde stehen zuletzt unter „Gefunden“. „Aus der Liste ausblenden“ in den
  Aktionen entfernt einen, diese Seite holt ihn zurück.
- **Tastenkürzel**: anklicken, neue Tasten drücken. Esc bricht ab, die Rücktaste entfernt
  das Kürzel, der Pfeil daneben stellt den Standard wieder her. Unter GNOME lässt sich
  hier auch das systemweite Kürzel zum Öffnen setzen; es liegt in den GNOME-Einstellungen.
- **Benachrichtigungen**: siehe unten.

## Benachrichtigungen

Das Panel-Symbol prüft alle zehn Minuten und meldet, jede Art einzeln abschaltbar:

| Meldung | Wann | Ein Klick öffnet |
|---|---|---|
| Ein Agent wartet auf dich | seine letzte Antwort war eine Frage, seit zehn Minuten | die Sitzung |
| Es hat sich viel getan | 5 Agenten-Commits oder 300 Zeilen seit „Verstanden“, höchstens täglich | das Briefing |
| Ein neues Briefing ist fertig | entstanden, ohne dass du zugesehen hast | das Briefing |
| Eine Notiz ist vielleicht veraltet | älter als eine Woche, danach 5 Commits oder eine Woche später noch Agenten-Arbeit; höchstens alle zwei Wochen | die Notiz |

Alles wird nur einmal gemeldet, höchstens eine Sache je Projekt und drei je Prüfung. Der
erste Blick auf jedes Projekt ist nur eine Bestandsaufnahme. Ohne Panel-Symbol gibt es keine
Benachrichtigungen. Geprüft werden die obersten 40 Projekte der Liste.

## Dateien, Notizen und Editoren

- Enter öffnet das Projekt in seiner IDE. Strg+R öffnet die vorgeschlagene Datei.
- Die Vorschau liest den gespeicherten Verlauf der VS-Code-Familie und, wenn
  vorhanden, eine Cursorzeile. Das Datum neben der IDE ist der Stand ihrer lokalen
  Workspace-Datenbank. Nicht gespeicherte Änderungen oder die letzte tatsächlich
  bearbeitete Zeile sind darin nicht zuverlässig erkennbar.
- Ohne Editorverlauf kommt die jüngste geänderte Datei aus Git infrage.
  Bei einer anderen IDE kann eine neuere Git-Datei den Vorschlag ablösen.
  Bei „geändert“ ist das Dateidatum gemeint. Kein automatischer Commit.
  Einträge in neuen Unterverzeichnissen, große, entfernte oder verschobene
  Projekte und Multi-Root-Workspaces können unvollständig sein.
- Strg+D fügt einen Ordner hinzu. Strg+E wählt je Projekt ein Programm aus
  dem PATH oder eine eigene ausführbare Datei ohne zusätzliche Argumente.
  Vim, Neovim, Helix, micro und nano starten im gewählten Terminal.
  Zeilensprünge werden für die Code-Familie, Vim, Neovim, Zed und Sublime
  über passende Startargumente angefragt. Andere Editoren erhalten den Pfad.
  Neue Fenster hängen von der jeweiligen CLI ab.
- Strg+M speichert bei Bedarf eine eigene Notiz und einen Status. Die Suche
  berücksichtigt beides und die IDE. Die SQLite-Datei unter
  ~/.local/share/codepick/projects.sqlite3 enthält auch Pfade und Öffnungszeiten.
  Sie bleibt lokal und ist nicht verschlüsselt. Bei XDG_DATA_HOME liegt sie dort.

## Sprache

Codepick folgt der Systemsprache. Es gibt Deutsch und Englisch, alles andere
erscheint auf Englisch. Zum Ausprobieren: LANGUAGE=en codepick

## Direkte Treffer in der Systemsuche

    python3 ~/.local/lib/codepick/install.py --index
    python3 ~/.local/lib/codepick/install.py --clear-index

Der optionale Index veröffentlicht den aktuellen lokalen Katalog
als einzelne .desktop-Starter im eigenen Anwendungsmenü. Namen und Pfade sind
dadurch für lokale Suchdienste sichtbar. Bei Änderungen --index erneut ausführen.
--clear-index entfernt die erzeugten Projektstarter. Der Launcher selbst lädt
den Verlauf bei jedem Start frisch. Für eigene Suchintegrationen gibt
codepick --search "term" passende Pfade zeilenweise aus.

## Umzug

Codepick liest den aktuellen lokalen Verlauf von Code, Code Insiders, Code OSS
und VSCodium. Remote-URIs werden ausgeblendet. Die Pins werden mit dem
ursprünglichen Plugin unter ~/.config/omarchy/vscode-projects.json geteilt.
Für den Umzug diese Datei und ~/.local/share/codepick/ separat sichern.
Für die Cursorpositionen auch ~/.config/Code/User/workspaceStorage/ sichern. Es ist keine Omarchy-Installation erforderlich.
Fehlende Ordner erscheinen erst, wenn die Pfade wieder stimmen. Ein frischer
Verlauf entsteht, sobald du die Projektordner im Editor öffnest.

## Codepick entfernen

Mit dem Skript installiert:

    python3 ~/.local/lib/codepick/install.py --uninstall

Als Paket installiert: `codepick` mit der Paketverwaltung entfernen. Notizen und
Einstellungen bleiben in ~/.local/share/codepick, bis du sie löschst.
