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
| „Was wollte ich letzte Woche?“ | vergangene Sitzungen von Claude Code, Codex und OpenCode, direkt fortsetzbar |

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

- **Agenten**: Claude Code, Codex, OpenCode
- **Editoren**: VS Code und Verwandte, Cursor, Windsurf, Zed, JetBrains-IDEs, Sublime Text,
  Kate, Emacs, Vim, Neovim, Helix, micro, nano oder ein beliebiges eigenes Programm
- **Terminals**: Ghostty, kitty, Alacritty, WezTerm, foot, Ptyxis, GNOME Terminal,
  Konsole, XTerm
- **Desktops**: Linux mit GTK 3 unter Wayland und X11. Entwickelt und getestet auf GNOME.
  macOS, Windows und weitere Linux-Toolkits sind [der nächste große Schritt](ROADMAP.md).

## Installation

Für Linux auf x86_64 mit glibc ab 2.36, etwa Debian 12, Ubuntu 24.04, aktuelles Fedora oder
Arch.

**Jede Distribution**, in deinen Home-Ordner und ohne Root:

    curl -fsSL https://github.com/christestet/codepick/releases/latest/download/install.sh | sh

Dieselbe Zeile aktualisiert auch. Das Skript prüft den Download gegen seine Prüfsumme,
meldet fehlende Bibliotheken und richtet das Panel-Symbol ein (`sh -s -- --no-tray` lässt es
weg). Du kannst es [vorher lesen](install.sh).

**Als Paket** aus der [neuesten Version](https://github.com/christestet/codepick/releases/latest):

| System | Installieren |
|---|---|
| Debian, Ubuntu | `sudo apt install ./codepick_*_amd64.deb` |
| Fedora | `sudo dnf install ./codepick-*.x86_64.rpm` |
| Arch, CachyOS | `sudo pacman -U codepick-*-x86_64.pkg.tar.zst` |

Beim Paket schaltest du das Panel-Symbol unter Einstellungen → Benachrichtigungen ein. Es
öffnet Codepick und schickt die Benachrichtigungen. GNOME zeigt es mit der Erweiterung
„AppIndicator and KStatusNotifierItem Support“.

Danach **Codepick** öffnen, **Strg+Komma** drücken und unter „Tastenkürzel“ ein systemweites
Kürzel setzen. Außerhalb von GNOME eine Taste mit `codepick` belegen.

Selbst bauen: siehe [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test) (Englisch).

## Erste Schritte

| Taste | Aktion |
|---|---|
| Tippen, dann Enter | Projekt finden und öffnen |
| Strg+B | Briefing |
| Strg+S | vergangene Agenten-Sitzungen |
| Alt+Enter, Alt+Umschalt+Enter | Agent starten, letzte Sitzung fortsetzen |
| Strg+K | alles Weitere |
| Strg+Komma | Einstellungen |

Alle Kürzel lassen sich ändern. Den Rest erklärt die [Anleitung](docs/guide.de.md).

## Datenschutz

- Kein Konto, keine Telemetrie, kein Server. Notizen, Pfade und Einstellungen bleiben in
  einer lokalen, unverschlüsselten SQLite-Datei.
- Git und die Protokolle deiner Agenten werden nur gelesen, nie verändert.
- Text verlässt deinen Rechner nur, wenn du „Aufbereiten“ drückst oder automatische
  Briefings einschaltest. Dann bekommt dein eigenes Claude Code oder Codex Commit-Texte,
  Dateinamen und Sitzungsausschnitte. Bekannte Schlüsselformate werden maskiert, das ist
  keine Garantie. [Was genau gesendet wird](docs/guide.de.md#was-die-ki-bekommt).

## Roadmap

Der nächste große Schritt ist **plattformübergreifend**: macOS und Windows, und unter Linux
mehr als nur GTK. Der Kern kennt schon heute kein GTK und spricht JSON, das ist die
Grundlage dafür. Mehr in [ROADMAP.md](ROADMAP.md) (Englisch).

## Mitmachen

[CONTRIBUTING.md](CONTRIBUTING.md) erklärt Bauen, Testen und Übersetzen, [SECURITY.md](SECURITY.md)
das Melden von Sicherheitslücken (beides Englisch).

## Lizenz

[MIT](LICENSE). Der Helfer in `backend/` stammt aus omarchy-vscode-projects, dem
Vorläufer von Codepick, der nicht mehr online ist.
Produktnamen gehören ihren Inhabern, Codepick steht in keiner Verbindung zu ihnen.
