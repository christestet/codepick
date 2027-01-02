//! The source of all texts. Every other language has to have the same ones.

use super::{counted, texts_and_english};

texts_and_english! {
    texts {
        /// As the system names it.
        code: "en";
        /// For the settings, in the language itself.
        name: "English";
        /// Its English name: what agents write their summaries in.
        for_agents: "English";
        search_placeholder: "Search project, task or state …";
        search_label: "Search projects or paths";
        projects: "Projects";
        open: "Open";
        open_in_new_window: "Open in new window";
        pin: "Pin";
        unpin: "Unpin";
        reveal: if cfg!(target_os = "macos") {
        "Show in Finder"
    } else if cfg!(windows) {
        "Show in Explorer"
    } else {
        "Show in file manager"
    };
        copy_path: "Copy path";
        actions: "Actions";
        close: "Close";
        back: "Back";
        settings: "Settings";
        general: "General";
        shortcut: "Shortcut everywhere";
        shortcut_hint: "Calls Codepick from any program";
        shortcut_of_desktop: "Wayland leaves this to the desktop: bind a key to codepick-desktop there";
        change_keys: "Other shortcut";
        press_keys: "Press the new keys, or Esc …";
        start_at_login: "Start at login";
        start_at_login_hint: "In the background, without a window";
        icon: if cfg!(target_os = "macos") {
        "Icon in the menu bar"
    } else if cfg!(windows) {
        "Icon in the notification area"
    } else {
        "Icon in the panel"
    };
        icon_hint: "Opens Codepick, or ends it";
        notices: "Notifications";
        notify: "Tell me what is new";
        notify_hint: "Also while no window is open";
        notify_needs_app: "macOS wants Codepick.app for this";
        notify_waiting: "An agent is waiting";
        notify_waiting_hint: "After ten minutes, or one if its hook tells";
        notify_review: "Agents changed much";
        notify_review_hint: "At most once a day for a project";
        notify_summary: "A summary is ready";
        notify_summary_hint: "Unless you have seen it already";
        renew_summaries: "Summarize by itself";
        hello: "Codepick keeps an eye on your agents";
        hello_hint: "It tells you here when one is waiting for you. The settings turn this off.";
        show_session: "Show session";
        open_briefing: "Open briefing";
        tray_open: "Search projects …";
        tray_settings: "Settings …";
        keep_decisions: "Remember decisions";
        keep_decisions_hint: "What agents asked and you answered, encrypted on this computer";
        find_projects: "Find projects";
        from_sessions: "Where agents worked";
        from_sessions_hint: "Git projects, from their sessions";
        other_folder: "Another folder";
        other_folder_hint: "Searched three levels deep";
        choose_folder: "Choose …";
        search_here: "Search here";
        folder_missing: "Not there at the moment";
        hide: "Hide from the list";
        hidden: "Hidden. The settings bring it back.";
        unpin_first: "Unpin it first";
        hidden_projects: "Hidden projects";
        show_again: "Show again";
        no_folder_dialog: "The desktop cannot show a dialog for folders";
        agents: "Coding agents";
        preferred_agent: "Preferred agent";
        new_session: "New session";
        choose_agent: "New session with …";
        no_agent: "No coding agent found, see the settings";
        terminal: "Terminal";
        terminal_hint: "In which agents run";
        agents_used: "Show sessions of";
        automatic: "Automatic";
        on: "On";
        off: "Off";
        quit: "Quit Codepick";
        sessions: "Agent sessions";
        briefing: "Briefing";
        summarize: "Summarize";
        understood: "Understood";
        marked_understood: "Marked as understood";
        reading_state: "Reading the state of the project …";
        nothing_new: "No new commits and no agent session in this project";
        no_summarizer: "Install Claude Code or Codex for AI summaries.";
        next_step: "Next step";
        goal: "What this is about";
        standing: "Where it stands";
        changed: "What changed";
        why: "Why";
        open_points: "Open points";
        check: "Can you answer these?";
        by_agent: "Agent";
        by_person: "Person";
        continue_session: "Continue session";
        decisions: "Decisions";
        reading_decisions: "Reading the decisions …";
        no_decisions: "No agent has asked you anything in this project yet";
        undecided: "Still open";
        decided: "You decided";
        last_decided: "Last decided";
        reading_sessions: "Reading the sessions …";
        no_sessions: "No agent sessions in this project yet";
        result: "Result";
        commits_meanwhile: "Commits during this session";
        files_edited: "Files edited";
        no_files_edited: "None recorded. Edits through shell commands do not show up here.";
        path_copied: "Path copied";
        loading: "Looking for projects …";
        results: "Results";
        state_unreadable: "State could not be read";
        language: "Language";
        ctrl_key: "Ctrl";
        space_key: "Space";
        no_matches: "No matches";
        no_matches_hint: "Try a shorter name or part of the path.";
        no_projects: "No projects yet";
        no_projects_hint: "Add one here, or choose folders to search in the settings.";
        pinned: "Pinned";
        recent: "Recently opened";
        found: "Found";
        folder: "Folder";
        workspace: "Workspace";
        sessions_and_summaries: "New sessions and summaries";
        everything_committed: "everything committed";
        just_now: "just now";
        pins_unreadable: "The file with your pins could not be read";
        no_terminal: "No known terminal was found";
        autostart_failed: "Starting at login could not be changed";
        no_icons: "This desktop shows no such icons";
        no_background: "Codepick cannot stay in the background";
        notes_unreadable: "Codepick's notes could not be read";
        not_saved: "This could not be saved";
        no_keychain: "Decisions are not being kept: the key for them could not be read";
        decisions_unavailable: "The kept decisions could not be opened";
        no_git: "Git could not be started";
        add_project: "Add project …";
        add: "Add";
        added: "Added";
        ask_opener: "What shall open projects? The settings can change it.";
        name_opener: "Own program …";
        own_command: "Own program for Enter";
        program: "Program";
        all_projects: "All projects";
        command_placeholder: "Name or full path";
        command_hint: "A program or app, without arguments. It gets the folder of the project.";
        choose_opener: "Enter opens it in …";
        opener: "Enter opens projects in";
        opener_hint: "Automatic: the editor last used. A project can have its own.";
        note: "Note";
        your_note: "Your note (optional)";
        note_placeholder: "Only what Git and sessions do not show …";
        your_status: "Your status (optional)";
        edit_note: "Edit note";
        edit_note_and_status: "Edit note and status";
        save: "Save";
        cancel: "Cancel";
        saved: "Saved";
        no_status: "No status";
        in_progress: "In progress";
        paused: "Paused";
        blocked: "Blocked";
        done: "Done";
        notify_memo: "A note may be outdated";
        notify_memo_hint: "After a week, if much happened since";
        left_off: "Where you left off";
    }
    functions {
        fn in_terminal(name: &str) {
            format!("{name} in a terminal")
        }
        fn left_off_in(name: &str, line: u32, source: &str) {
            let at = if line > 0 {
                format!("{name}, line {line}")
            } else {
                name.to_owned()
            };
            if source.is_empty() {
                format!("{at} — the newest change known to Git")
            } else {
                format!("{at} — {source}")
            }
        }
        fn note_too_long(excess: usize) {
            format!("Too long by {}", counted(excess, "character", "characters"))
        }
        fn note_doubted(project: &str) {
            format!("Is your note on {project} still right?")
        }
        fn note_written(note: &str, when: &str) {
            format!("“{note}” · written {when}, much has happened since.")
        }
        fn commits(count: usize, capped: bool, since_understood: bool) {
            let since = if since_understood { "Since you last confirmed" } else { "Last 14 days" };
            let least = if capped { "at least " } else { "" };
            format!("{since} ({least}{})", counted(count, "commit", "commits"))
        }
        fn sessions_and_summaries_by(agent: &str) {
            format!("New sessions; summaries by {agent}")
        }
        fn renew_summaries_hint(agent: &str) {
            format!("When Codepick opens, commit texts, file names and session excerpts of up to two active projects go to {agent}. Uses its quota.")
        }
        fn new_session_with(agent: &str) {
            format!("New session with {agent}")
        }
        fn more(count: usize) {
            format!("and {count} more")
        }
        fn you_said(text: &str) {
            format!("You: {text}")
        }
        fn agent_said(text: &str) {
            format!("Agent: {text}")
        }
        fn summary_offer(agent: &str) {
            format!("“Summarize” sends commit texts, file names and session excerpts to {agent}.")
        }
        fn summarizing(agent: &str) {
            format!("{agent} is summarizing, usually less than a minute …")
        }
        fn summary_origin(agent: &str, when: &str, outdated: bool) {
            let hint = if outdated { "Outdated: something changed since then." } else { "It may contain mistakes." };
            format!("AI summary by {agent}, {when}. {hint}")
        }
        fn next_step_is(text: &str) {
            format!("Next: {text}")
        }
        fn requests(count: u32) {
            format!("What you asked for ({})", counted(count, "request", "requests"))
        }
        fn waiting(agent: &str) {
            format!("{agent} is waiting for an answer")
        }
        fn asks_permission(agent: &str) {
            format!("{agent} asks for permission")
        }
        fn much_changed(project: &str) {
            format!("Much has changed in {project}")
        }
        fn not_confirmed(count: usize, capped: bool, outdated: bool) {
            let least = if capped { "At least " } else { "" };
            let briefing = if outdated { " The briefing is outdated." } else { "" };
            let commits = counted(count, "agent commit", "agent commits");
            format!("{least}{commits} you have not confirmed yet.{briefing}")
        }
        fn new_briefing(project: &str) {
            format!("New briefing for {project}")
        }
        fn projects_counted(count: usize) {
            counted(count, "project", "projects")
        }
        fn last_commit(subject: &str) {
            format!("Last commit: {subject}")
        }
        fn unseen(count: u32, capped: bool) {
            let commits = counted(count, "new agent commit", "new agent commits");
            if capped { format!("more than {commits}") } else { commits }
        }
        fn dirty(count: u32) {
            counted(count, "uncommitted change", "uncommitted changes")
        }
        fn ahead(count: u32) {
            counted(count, "commit not pushed", "commits not pushed")
        }
        fn minutes_ago(count: i64) {
            counted(count, "minute ago", "minutes ago")
        }
        fn hours_ago(count: i64) {
            counted(count, "hour ago", "hours ago")
        }
        fn days_ago(count: i64) {
            counted(count, "day ago", "days ago")
        }
        fn missing(name: &str) {
            format!("{name} is missing")
        }
        fn program_unknown(command: &str) {
            format!("There is no program “{command}”")
        }
        fn not_started(name: &str, reason: &str) {
            format!("{name} could not be started: {reason}")
        }
        fn history_unreadable(editor: &str) {
            format!("The history of {editor} could not be read")
        }
        fn sessions_unreadable(agent: &str) {
            format!("Some sessions of {agent} could not be read")
        }
        fn not_continued(agent: &str) {
            format!("This session of {agent} cannot be continued")
        }
        fn folder_unreadable(path: &str) {
            format!("{path} could not be searched")
        }
        fn shortcut_set_by_desktop(keys: &str) {
            format!("{keys}, as set in the desktop")
        }
        fn shortcut_invalid(keys: &str) {
            format!("“{keys}” cannot be a shortcut")
        }
        fn shortcut_unavailable(keys: &str) {
            format!("{keys} is not available, another program may use it")
        }
        fn reported(name: &str, reason: &str) {
            format!("{name} reported: {reason}")
        }
        fn no_summary(agent: &str) {
            format!("{agent} did not answer with a summary")
        }
        fn pins_not_saved(reason: &str) {
            format!("Pins could not be saved: {reason}")
        }
    }
}
