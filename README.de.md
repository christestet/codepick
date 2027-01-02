<div align="center">

<img src="codepick.svg" width="88" alt="">

# Codepick

**Jedes Projekt per Tastatur öffnen und wissen, wo du stehst.**

[English](README.md) · [Anleitung](docs/guide.de.md) · [Roadmap](ROADMAP.md) · [Aufbau](ARCHITECTURE.md) · [Änderungen](CHANGELOG.md)

<img src="docs/images/demo.gif" alt="Ein Projekt suchen, sein Briefing lesen und vergangene Agenten-Sitzungen ansehen" width="820">

</div>

## Warum es Codepick gibt

Coding-Agenten schreiben Code schneller, als man ihn verstehen kann. Nach ein paar Tagen
und mit mehreren Projekten gleichzeitig kommen immer dieselben Fragen: Was habe ich hier
gemacht? Was hat der Agent geändert, und warum? Wartet er noch auf meine Antwort?

Die Lücke zwischen dem, was im Code steht, und dem, was Menschen davon verstehen, heißt
[Cognitive Debt](https://margaretstorey.com/blog/2026/02/09/cognitive-debt/). Saubere Diffs
und grüne Tests [verdecken sie](https://addyosmani.com/blog/comprehension-debt/). Als
Erstes geht das Warum verloren.

Die Antworten gibt es meist schon, verstreut über Git, Editorverlauf und die Protokolle
deiner Agenten. Codepick führt sie genau dann zusammen, wenn du sie brauchst:
beim Wiedereinstieg in ein Projekt.

| Das Problem | Was Codepick tut |
|---|---|
| Projekte liegen verstreut in Editoren, Ordnern und Terminals | eine Liste, ein Kürzel, jeder Editor oder Agent |
| Du kommst zurück und hast den Faden verloren | ein Briefing: Ziel, Stand, Gründe, Offenes, nächster Schritt |
| Ein Agent wartet seit einer Stunde | die Liste zeigt es, eine Benachrichtigung meldet es |
| Agenten-Commits stapeln sich ungelesen | sie gelten als neu, bis du „Verstanden“ sagst |
| „Was wollte ich letzte Woche?“ | vergangene Sitzungen von Claude Code, Codex, OpenCode und Freehand, direkt fortsetzbar |
| „Warum wollte ich das so?“ | was Agenten dich fragten und was du geantwortet hast, auch wenn sie ihre Sitzungen löschen |

Du musst nichts pflegen. Codepick leitet den Stand selbst ab, Notizen sind freiwillig. Es
misst nicht, ob du etwas verstanden hast. Es macht das Verstehen nur leichter.

## So sieht es aus

Die Bilder zeigen die englische Oberfläche, Codepick folgt der Systemsprache.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/palette-dark.png">
  <img src="docs/images/palette-light.png" alt="Projektliste mit Stand, Agenten-Aktivität und Kürzeln" width="640">
</picture>

**Das Briefing** sagt, was passiert ist, warum und was als Nächstes kommt. Dazu stellt es ein
paar Fragen, mit denen du dein eigenes Verständnis prüfst.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/briefing-dark.png">
  <img src="docs/images/briefing-light.png" alt="Briefing mit nächstem Schritt, Ziel, Stand, Änderungen, Gründen und Offenem" width="600">
</picture>

**Vergangene Agenten-Sitzungen** mit deinen Aufträgen, Ergebnis, Commits und Dateien.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/sessions-dark.png">
  <img src="docs/images/sessions-light.png" alt="Vergangene Agenten-Sitzungen eines Projekts" width="760">
</picture>

**Du entscheidest, was mitmacht.** Nur Zed ohne Agent oder nur Claude und Vim: Agenten,
Editoren, Terminal, Suchordner, Kürzel und Benachrichtigungen stehen in den Einstellungen.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-tools-dark.png">
  <img src="docs/images/settings-tools-light.png" alt="Einstellungen für Agenten und Editoren" width="560">
</picture>

## Womit es arbeitet

- **Agenten**: Claude Code, Codex, OpenCode, Freehand
- **Editoren**: VS Code und Verwandte, Cursor, Windsurf, Zed, JetBrains-IDEs, Sublime Text,
  Kate, Emacs, Vim, Neovim, Helix, micro, nano oder ein beliebiges eigenes Programm
- **Terminals**: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal,
  Konsole, XTerm, Windows Terminal
- **Desktops**: Linux unter Wayland und X11, macOS und Windows 11. Entwickelt und getestet auf GNOME.

## Installation

Codepick ist in Rust geschrieben. Selbst bauen:

    cargo install --path crates/desktop

Unter macOS baut `make app` ein richtiges `Codepick.app` mit Icon und Benachrichtigungen.
Unter Windows braucht das die C++-Buildtools von Visual Studio. Einen Installer gibt es noch nicht.

Linux-Pakete (deb, rpm, Arch) bauen in Docker, für den Prozessor dieses Rechners:

    make packages

| System | Installieren |
|---|---|
| Debian, Ubuntu | `sudo apt install ./target/packages/codepick-desktop_*_amd64.deb` |
| Fedora | `sudo dnf install ./target/packages/codepick-desktop-*.x86_64.rpm` |
| Arch, CachyOS | `sudo pacman -U target/packages/codepick-desktop-*-x86_64.pkg.tar.zst` |

Danach **Codepick** starten, **Strg+Komma** drücken und unter „Tastenkürzel“ ein systemweites
Kürzel setzen. Unter Linux außerhalb von GNOME eine Taste mit `codepick-desktop` belegen.

Am Code arbeiten: siehe [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test) (Englisch).

## Erste Schritte

| Taste | Aktion |
|---|---|
| Tippen, dann Enter | Projekt finden und öffnen |
| Strg+B | Briefing |
| Strg+S | vergangene Agenten-Sitzungen |
| Strg+J | was du entschieden hast, wenn Agenten fragten |
| Alt+Enter, Alt+Umschalt+Enter | Agent starten, letzte Sitzung fortsetzen |
| Strg+K | alles Weitere |
| Strg+Komma | Einstellungen |

Alle Kürzel lassen sich ändern. Den Rest erklärt die [Anleitung](docs/guide.de.md).

## Datenschutz

- Kein Konto, keine Telemetrie, kein Server. Notizen, Pfade und Einstellungen bleiben in
  einer lokalen, unverschlüsselten SQLite-Datei.
- Was Agenten fragten und du geantwortet hast, liegt in einer eigenen Datei, mit SQLCipher
  verschlüsselt. Der Schlüssel liegt im Schlüsselbund des Systems, ohne ihn wird nichts
  gemerkt. Das schützt Backups und Kopien, aber nicht vor Programmen, die unter deinem Konto
  laufen. Die Protokolle der Agenten selbst bleiben so lesbar, wie diese sie ablegen.
  Abschalten geht in den Einstellungen.
- Git und die Protokolle deiner Agenten werden nur gelesen, nie verändert.
- Text verlässt deinen Rechner nur, wenn du „Aufbereiten“ drückst oder automatische
  Briefings einschaltest. Dann bekommt dein eigenes Claude Code oder Codex Commit-Texte,
  Dateinamen und Sitzungsausschnitte. Bekannte Schlüsselformate werden maskiert, das ist
  keine Garantie. [Was genau gesendet wird](docs/guide.de.md#was-die-ki-bekommt).

## Roadmap

Die nächsten großen Schritte sind **Pakete bei jeder Veröffentlichung** und **Windows**.
Der Kern kennt weder Fenster noch Rechner, das ist die Grundlage dafür. Mehr in
[ROADMAP.md](ROADMAP.md) (Englisch).

## Mitmachen

[CONTRIBUTING.md](CONTRIBUTING.md) erklärt Bauen, Testen und Übersetzen, [SECURITY.md](SECURITY.md)
das Melden von Sicherheitslücken (beides Englisch).

## Lizenz

[MIT](LICENSE). Der Helfer in `backend/` stammt aus omarchy-vscode-projects, dem
Vorläufer von Codepick, der nicht mehr online ist.
Produktnamen gehören ihren Inhabern, Codepick steht in keiner Verbindung zu ihnen.
