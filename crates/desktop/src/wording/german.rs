//! German. Says “du”, and uses the words of the GTK app.

use super::{Texts, counted};

pub static GERMAN: Texts = Texts {
    code: "de",
    name: "Deutsch",
    for_agents: "German",
    search_placeholder: "Projekt, Aufgabe oder Stand suchen …",
    search_label: "Projekte oder Pfade suchen",
    projects: "Projekte",
    open: "Öffnen",
    open_in_new_window: "In neuem Fenster öffnen",
    pin: "Anheften",
    unpin: "Lösen",
    reveal: if cfg!(target_os = "macos") {
        "Im Finder zeigen"
    } else if cfg!(windows) {
        "Im Explorer zeigen"
    } else {
        "Im Dateimanager zeigen"
    },
    copy_path: "Pfad kopieren",
    actions: "Aktionen",
    close: "Schließen",
    back: "Zurück",
    settings: "Einstellungen",
    general: "Allgemein",
    shortcut: "Tastenkürzel überall",
    shortcut_hint: "Ruft Codepick aus jedem Programm",
    shortcut_of_desktop: "Unter Wayland legt das der Desktop fest: Weise dort codepick-desktop eine Taste zu",
    change_keys: "Anderes Kürzel",
    press_keys: "Neue Tasten drücken, oder Esc …",
    start_at_login: "Beim Anmelden starten",
    start_at_login_hint: "Im Hintergrund, ohne Fenster",
    icon: if cfg!(target_os = "macos") {
        "Symbol in der Menüleiste"
    } else if cfg!(windows) {
        "Symbol im Infobereich"
    } else {
        "Symbol im Panel"
    },
    icon_hint: "Öffnet oder beendet Codepick",
    notices: "Benachrichtigungen",
    notify: "Neuigkeiten melden",
    notify_hint: "Auch wenn kein Fenster offen ist",
    notify_needs_app: "macOS verlangt dafür Codepick.app",
    notify_waiting: "Ein Agent wartet auf dich",
    notify_waiting_hint: "Nach zehn Minuten, mit Hook nach einer",
    notify_review: "Es hat sich viel getan",
    notify_review_hint: "Höchstens täglich je Projekt",
    notify_summary: "Ein neues Briefing ist fertig",
    notify_summary_hint: "Außer du hast es schon gesehen",
    renew_summaries: "Von selbst aufbereiten",
    hello: "Codepick behält deine Agenten im Blick",
    hello_hint: "Es meldet sich hier, wenn einer auf dich wartet. Abschalten geht in den Einstellungen.",
    show_session: "Sitzung zeigen",
    open_briefing: "Briefing öffnen",
    tray_open: "Projekte suchen …",
    tray_settings: "Einstellungen …",
    keep_decisions: "Entscheidungen merken",
    keep_decisions_hint: "Was Agenten fragten und du geantwortet hast, verschlüsselt auf diesem Rechner",
    find_projects: "Projekte finden",
    from_sessions: "Wo Agenten gearbeitet haben",
    from_sessions_hint: "Git-Projekte aus ihren Sitzungen",
    other_folder: "Anderer Ordner",
    other_folder_hint: "Wird drei Ebenen tief durchsucht",
    choose_folder: "Wählen …",
    search_here: "Hier suchen",
    folder_missing: "Gerade nicht verfügbar",
    hide: "Aus der Liste ausblenden",
    hidden: "Ausgeblendet. Zurückholen geht in den Einstellungen.",
    unpin_first: "Erst lösen, dann ausblenden",
    hidden_projects: "Ausgeblendete Projekte",
    show_again: "Wieder zeigen",
    no_folder_dialog: "Der Desktop kann keinen Dialog für Ordner zeigen",
    agents: "Coding-Agenten",
    preferred_agent: "Bevorzugter Agent",
    new_session: "Neue Sitzung",
    choose_agent: "Neue Sitzung mit …",
    no_agent: "Kein Coding-Agent gefunden, siehe Einstellungen",
    terminal: "Terminal",
    terminal_hint: "Darin laufen die Agenten",
    agents_used: "Sitzungen zeigen von",
    automatic: "Automatisch",
    on: "An",
    off: "Aus",
    quit: "Codepick beenden",
    sessions: "Agenten-Sitzungen",
    briefing: "Briefing",
    summarize: "Aufbereiten",
    understood: "Verstanden",
    marked_understood: "Als verstanden markiert",
    reading_state: "Der Stand des Projekts wird gelesen …",
    nothing_new: "Keine neuen Commits und keine Agenten-Sitzung in diesem Projekt",
    no_summarizer: "Für KI-Zusammenfassungen Claude Code oder Codex installieren.",
    next_step: "Nächster Schritt",
    goal: "Worum es geht",
    standing: "Stand",
    changed: "Was sich geändert hat",
    why: "Warum",
    open_points: "Offen",
    check: "Kannst du das beantworten?",
    by_agent: "Agent",
    by_person: "Mensch",
    continue_session: "Sitzung fortsetzen",
    decisions: "Entscheidungen",
    reading_decisions: "Die Entscheidungen werden gelesen …",
    no_decisions: "In diesem Projekt hat dich noch kein Agent etwas gefragt",
    undecided: "Noch offen",
    decided: "Entschieden",
    last_decided: "Zuletzt entschieden",
    reading_sessions: "Die Sitzungen werden gelesen …",
    no_sessions: "Noch keine Agenten-Sitzungen in diesem Projekt",
    result: "Ergebnis",
    commits_meanwhile: "Commits während der Sitzung",
    files_edited: "Bearbeitete Dateien",
    no_files_edited: "Keine erfasst. Änderungen über Shell-Befehle erscheinen hier nicht.",
    path_copied: "Pfad kopiert",
    loading: "Projekte werden gesucht …",
    results: "Suchergebnisse",
    state_unreadable: "Stand konnte nicht gelesen werden",
    language: "Sprache",
    ctrl_key: "Strg",
    space_key: "Leertaste",
    no_matches: "Keine Treffer",
    no_matches_hint: "Probiere einen kürzeren Namen oder einen Teil des Pfads.",
    no_projects: "Noch keine Projekte",
    no_projects_hint: "Füge hier eines hinzu oder wähle in den Einstellungen Ordner zum Durchsuchen.",
    pinned: "Angeheftet",
    recent: "Zuletzt geöffnet",
    found: "Gefunden",
    folder: "Ordner",
    workspace: "Arbeitsbereich",
    sessions_and_summaries: "Neue Sitzungen und Briefings",
    everything_committed: "alles committet",
    just_now: "gerade eben",
    pins_unreadable: "Die Datei mit deinen angehefteten Projekten konnte nicht gelesen werden",
    no_terminal: "Kein bekanntes Terminal gefunden",
    autostart_failed: "Der Start beim Anmelden konnte nicht geändert werden",
    no_icons: "Dieser Desktop zeigt keine solchen Symbole",
    no_background: "Codepick kann nicht im Hintergrund bleiben",
    left_off: "Wo du weitermachst",
    left_off_in: |name, line, source| {
        let at = if line > 0 {
            format!("{name}, Zeile {line}")
        } else {
            name.to_owned()
        };
        if source.is_empty() {
            format!("{at} — die neueste Änderung, die Git kennt")
        } else {
            format!("{at} — {source}")
        }
    },
    notes_unreadable: "Die Notizen von Codepick konnten nicht gelesen werden",
    not_saved: "Das konnte nicht gespeichert werden",
    no_keychain: "Entscheidungen werden nicht gemerkt: Der Schlüssel dafür ist nicht lesbar",
    decisions_unavailable: "Die gemerkten Entscheidungen ließen sich nicht öffnen",
    no_git: "Git konnte nicht gestartet werden",
    commits: |count, capped, since_understood| {
        let since = if since_understood {
            "Seit deinem letzten „Verstanden“"
        } else {
            "Letzte 14 Tage"
        };
        let least = if capped { "mindestens " } else { "" };
        format!("{since} ({least}{})", counted(count, "Commit", "Commits"))
    },
    sessions_and_summaries_by: |agent| format!("Neue Sitzungen; Briefings von {agent}"),
    renew_summaries_hint: |agent| {
        format!(
            "Beim Öffnen gehen Commit-Texte, Dateinamen und Sitzungsausschnitte von höchstens zwei aktiven Projekten an {agent}. Nutzt dessen Kontingent."
        )
    },
    new_session_with: |agent| format!("Neue Sitzung mit {agent}"),
    more: |count| format!("und {count} weitere"),
    you_said: |text| format!("Du: {text}"),
    agent_said: |text| format!("Agent: {text}"),
    summary_offer: |agent| {
        format!("„Aufbereiten“ sendet Commit-Texte, Dateinamen und Sitzungsausschnitte an {agent}.")
    },
    summarizing: |agent| format!("{agent} bereitet auf, meist unter einer Minute …"),
    summary_origin: |agent, when, outdated| {
        let hint = if outdated {
            "Veraltet: Seitdem hat sich etwas geändert."
        } else {
            "Kann Fehler enthalten."
        };
        format!("KI-Zusammenfassung von {agent}, {when}. {hint}")
    },
    next_step_is: |text| format!("Als Nächstes: {text}"),
    requests: |count| {
        format!(
            "Was du wolltest ({})",
            counted(count, "Auftrag", "Aufträge")
        )
    },
    waiting: |agent| format!("{agent} wartet auf Antwort"),
    asks_permission: |agent| format!("{agent} bittet um Freigabe"),
    much_changed: |project| format!("In {project} hat sich viel getan"),
    not_confirmed: |count, capped, outdated| {
        let least = if capped { "Mindestens " } else { "" };
        let briefing = if outdated {
            " Das Briefing ist veraltet."
        } else {
            ""
        };
        let commits = counted(count, "Agenten-Commit, den", "Agenten-Commits, die");
        format!("{least}{commits} du noch nicht bestätigt hast.{briefing}")
    },
    new_briefing: |project| format!("Neues Briefing für {project}"),
    projects_counted: |count| counted(count, "Projekt", "Projekte"),
    last_commit: |subject| format!("Letzter Commit: {subject}"),
    unseen: |count, capped| {
        let commits = counted(count, "neuer Agenten-Commit", "neue Agenten-Commits");
        if capped {
            format!("mehr als {commits}")
        } else {
            commits
        }
    },
    dirty: |count| counted(count, "offene Änderung", "offene Änderungen"),
    ahead: |count| counted(count, "Commit nicht gepusht", "Commits nicht gepusht"),
    minutes_ago: |count| format!("vor {}", counted(count, "Minute", "Minuten")),
    hours_ago: |count| format!("vor {}", counted(count, "Stunde", "Stunden")),
    days_ago: |count| format!("vor {}", counted(count, "Tag", "Tagen")),
    missing: |name| format!("{name} fehlt"),
    program_unknown: |command| format!("Es gibt kein Programm „{command}“"),
    not_started: |name, reason| format!("{name} konnte nicht gestartet werden: {reason}"),
    history_unreadable: |editor| format!("Der Verlauf von {editor} konnte nicht gelesen werden"),
    sessions_unreadable: |agent| {
        format!("Einige Sitzungen von {agent} konnten nicht gelesen werden")
    },
    not_continued: |agent| format!("Diese Sitzung von {agent} lässt sich nicht fortsetzen"),
    folder_unreadable: |path| format!("{path} konnte nicht durchsucht werden"),
    shortcut_set_by_desktop: |keys| format!("{keys}, im Desktop festgelegt"),
    shortcut_invalid: |keys| format!("„{keys}“ geht nicht als Tastenkürzel"),
    shortcut_unavailable: |keys| {
        format!("{keys} ist nicht frei, vielleicht nutzt es ein anderes Programm")
    },
    reported: |name, reason| format!("{name} meldet: {reason}"),
    no_summary: |agent| format!("{agent} hat nicht mit einer Zusammenfassung geantwortet"),
    pins_not_saved: |reason| format!("Das Anheften konnte nicht gespeichert werden: {reason}"),
    note: "Notiz",
    your_note: "Eigene Notiz (optional)",
    note_placeholder: "Nur, was Git und Sitzungen nicht zeigen …",
    your_status: "Eigener Status (optional)",
    edit_note: "Notiz bearbeiten",
    edit_note_and_status: "Notiz und Status bearbeiten",
    save: "Speichern",
    cancel: "Abbrechen",
    saved: "Gespeichert",
    no_status: "Ohne Status",
    in_progress: "In Arbeit",
    paused: "Pausiert",
    blocked: "Blockiert",
    done: "Fertig",
    notify_memo: "Eine Notiz ist vielleicht veraltet",
    notify_memo_hint: "Nach einer Woche, wenn viel passiert ist",
    note_too_long: |excess| format!("{} zu lang", counted(excess, "Zeichen", "Zeichen")),
    note_doubted: |project| format!("Stimmt deine Notiz zu {project} noch?"),
    note_written: |note, when| format!("„{note}“ · geschrieben {when}, seitdem ist viel passiert."),
    choose_opener: "Mit Enter öffnen in …",
    opener: "Enter öffnet Projekte in",
    opener_hint: "Automatisch: der zuletzt genutzte Editor. Ein Projekt kann einen eigenen haben.",
    in_terminal: |name| format!("{name} im Terminal"),
    add_project: "Projekt hinzufügen …",
    add: "Hinzufügen",
    added: "Hinzugefügt",
    ask_opener: "Womit sollen Projekte aufgehen? Ändern geht in den Einstellungen.",
    name_opener: "Eigenes Programm …",
    own_command: "Eigenes Programm für Enter",
    program: "Programm",
    all_projects: "Alle Projekte",
    command_placeholder: "Name oder ganzer Pfad",
    command_hint: "Ein Programm oder eine App, ohne Argumente. Es bekommt den Ordner des Projekts.",
};
