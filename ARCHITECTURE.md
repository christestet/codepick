# Aufbau

    Oberfläche (heute GTK 3, src/*.c, src/*.h)
        │ startet Prozesse, liest JSON
        ├── codepick-core         Blood  src/core/   Stand, Briefing, Agenten, Startplan
        ├── vsc-recent-projects   Rust   backend/    Projektliste und Pins
        └── resume.py             Python             Editorverlauf und Cursorzeile

Der Kern entscheidet, die Oberfläche zeigt an. `codepick-core` kennt weder GTK noch
eine Datenbank. Aufrufe: `tools`, `discover`, `context`, `overview`, `sessions`, `brief`, `material`, `plan`.
Ein neuer Agent oder ein neues Terminal ist ein Eintrag in `src/core/tools.blood`.
Für Sitzungen eines weiteren Agenten kommt ein Leser in `src/core/sessions.blood` dazu.

## Sitzungen

Gelesen wird nur, geschrieben nie: Claude Code und Codex als JSONL, OpenCode aus seiner
SQLite-Datei über das Blood-Paket `bsqlite`. Die Formate sind nicht als Schnittstelle
zugesagt; Unlesbares wird übersprungen. Commits werden über die Zeit zugeordnet
(Beginn der Sitzung bis 15 Minuten nach ihrem Ende). Das ist eine Näherung.

## Einstellungen und Benachrichtigungen

Einstellungen liegen in der Tabelle `settings`. Gespeichert wird, was ausgeschaltet ist
(`agents_off`, `ides_off`), damit neue Werkzeuge von selbst mitmachen. Der Kern bekommt
abgeschaltete Agenten über `CODEPICK_WITHOUT`. Kürzel stehen in einer Tabelle in
`src/keys.h`; Tastendruck, Tastenkappen, Menüs und Einstellungen lesen alle dieselbe.
Eine Abweichung ist `key.<id>`, `-` heißt abgeschaltet.

`codepick --due` entscheidet, was gemeldet wird, merkt es in `notices` vor und gibt es als
GVariant-Text `a(sssss)` aus: Titel, Text, Aufruf, Pfad, Knopf. Das Panel-Symbol
startet das regelmäßig, schickt die Meldung und öffnet beim Klick
`codepick --briefing|--sessions|--edit PFAD`. So braucht es selbst keine Datenbank.

## Projekte finden

`codepick-core discover` bekommt die Suchordner (Einstellung `roots`) als Zeilen und liefert
Git-Projekte, mit `--sessions` auch die aus Sitzungen eingeschalteter Agenten. Ein Worktree
eines Agenten führt zum Projekt, zu dem er gehört; Orte unter /tmp und versteckte Ordner
zählen dort nicht. Das Ergebnis liegt in `found` und ist beim nächsten Start sofort da,
während im Hintergrund neu gesucht wird. `hidden` enthält Ausgeblendetes.

## Sprachen

Quelltexte sind Englisch, Übersetzungen liegen als GNU-gettext-Kataloge in `po/`.
Der Kern gibt nur Fakten und Fehlercodes aus, formuliert wird in der Oberfläche.
Der KI-Auftrag ist Englisch und nennt die Zielsprache.

Neue Sprache, etwa Französisch: `fr` in `po/LINGUAS` eintragen,
`msginit -l fr -i po/codepick.pot -o po/fr.po`, übersetzen, `make check-po`.
Nach geänderten Texten sammelt `make po-update` sie in alle Kataloge ein.
Der Eintrag „English“ mit dem Kontext „language for AI briefings“ wird zum englischen
Namen der Sprache, etwa „French“.

## Warum so: Cognitive Debt

Cognitive Debt ist die wachsende Lücke zwischen dem, was im Code steht, und dem, was
Menschen davon verstehen. Agenten vergrößern sie, weil Code schneller entsteht als
Verständnis. Daraus folgt für Codepick:

| Befund | Umsetzung |
|---|---|
| Verloren geht vor allem das Warum ([Storey](https://margaretstorey.com/blog/2026/02/09/cognitive-debt/)) | Gründe aus Commit-Text und Sitzung; fehlt einer, steht es da |
| Saubere Diffs und grüne Tests täuschen Verständnis vor ([Osmani](https://addyosmani.com/blog/comprehension-debt/)) | ungeprüfte Agent-Commits sichtbar zählen, „Verstanden“ ist eine bewusste Handlung |
| KI als Verständnishilfe wirkt entlastend ([Ahmad](https://arxiv.org/html/2604.13277)) | Verständnisfragen statt nur Zusammenfassung |

„Verstanden“ ist eine Selbstauskunft. Codepick misst kein Verständnis.

## Plattformen

Läuft und getestet: Linux unter X11 (Xvfb). Der Rest ist Plan, nicht Zusage.

1. Hyprland und Quickshell: QML-Oberfläche über dieselben JSON-Aufrufe. Vorher muss die
   SQLite-Ablage (Einstellungen, „Verstanden“, Notizen) aus der GTK-Oberfläche in den Kern.
2. macOS: Blood unterstützt arm64. Es fehlen Terminal-Einträge und eine Oberfläche.
3. Windows: Blood ist dort experimentell. `plan` nutzt für Agenten eine POSIX-Shell und
   braucht eine eigene Variante, dazu Windows Terminal.
4. `resume.py` in den Kern überführen, damit Python zur Laufzeit entfällt.
