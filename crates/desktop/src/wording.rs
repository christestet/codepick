//! Every sentence the window shows. The core returns facts, here they become text.
//!
//! Each language is one file with all [`Texts`]; the compiler finds what is missing. What
//! is the same in all of them, such as which facts to tell, is decided here.

mod english;
mod german;

use std::fmt::Display;
use std::path::Path;

use codepick_core::memo::Progress;
use codepick_core::{
    About, Agent, Decision, Error, Kind, Memo, Notice, Opener, ProjectState, Section, Session,
    Summary,
};
use codepick_system::{TrayKeys, TrayText, TrayTexts};
use gpui::Keystroke;

pub use english::{ENGLISH, Texts};
use german::GERMAN;

use crate::actions::{QUIT_KEYS, SETTINGS_KEYS};
use crate::settings::keys_of;
use crate::trace::Failure;
use crate::ui::KeyCaps;

/// The first one is for all who speak none of them.
pub static LANGUAGES: [&Texts; 2] = [&ENGLISH, &GERMAN];

/// Makes [`Texts`] from the English ones, so that each is named only there. A text with
/// something to fill in is a function: other languages may need another order or plural.
macro_rules! texts_and_english {
    (
        texts { $($(#[$about:meta])* $name:ident: $text:expr;)* }
        functions { $(fn $function:ident($($argument:ident: $kind:ty),*) $body:block)* }
    ) => {
        pub struct Texts {
            $($(#[$about])* pub $name: &'static str,)*
            $(pub $function: fn($($kind),*) -> String,)*
        }

        pub static ENGLISH: Texts = Texts {
            $($name: $text,)*
            $($function: |$($argument: $kind),*| $body,)*
        };
    };
}
use texts_and_english;

/// Position in [`LANGUAGES`]. Tests run at the same time, so each has its own.
mod current {
    #[cfg(not(test))]
    static CURRENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    #[cfg(test)]
    thread_local!(static CURRENT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

    #[cfg(not(test))]
    pub fn get() -> usize {
        CURRENT.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[cfg(not(test))]
    pub fn set(language: usize) {
        CURRENT.store(language, std::sync::atomic::Ordering::Relaxed);
    }

    #[cfg(test)]
    pub fn get() -> usize {
        CURRENT.get()
    }

    #[cfg(test)]
    pub fn set(language: usize) {
        CURRENT.set(language);
    }
}

/// The texts in the current language.
pub fn texts() -> &'static Texts {
    LANGUAGES[current::get()]
}

/// From now on in the language the user chose, else the first of the system's languages
/// that there is. Texts on screen have to be drawn again.
pub fn speak(chosen: Option<&str>, of_system: &[String]) {
    let language = position(chosen, of_system);
    current::set(language);
    tracing::info!(language = LANGUAGES[language].code, "speaking");
}

fn position(chosen: Option<&str>, of_system: &[String]) -> usize {
    let wanted = chosen
        .into_iter()
        .chain(of_system.iter().map(String::as_str));
    let mut found = wanted.filter_map(|wanted| {
        // `de-AT` and `de_AT` are `de`.
        let code = wanted.split(['-', '_']).next().unwrap_or(wanted);
        LANGUAGES
            .iter()
            .position(|language| language.code.eq_ignore_ascii_case(code))
    });
    found.next().unwrap_or(0)
}

/// `shortcut` is what calls Codepick from everywhere, if anything does.
pub fn tray(shortcut: Option<&str>) -> TrayTexts {
    let entry = |text, keys: Option<String>| TrayText {
        text,
        keys: keys.map(|name| TrayKeys {
            shown: KeyCaps::text_of(codepick_system::shown_keys(&name)),
            name,
        }),
    };
    // They are written in the code, so they can be read.
    let own = |keys| Some(keys_of(&Keystroke::parse(keys).ok()?, None));
    TrayTexts {
        open: entry(texts().tray_open, shortcut.map(str::to_owned)),
        settings: entry(texts().tray_settings, own(SETTINGS_KEYS)),
        quit: entry(texts().quit, own(QUIT_KEYS)),
    }
}

pub fn commits(count: usize, capped: bool, since_understood: bool) -> String {
    (texts().commits)(count, capped, since_understood)
}

/// What the preferred agent is for. `summarizer` is who does what it cannot.
pub fn preferred_agent_hint(summarizer: Option<&Agent>) -> String {
    match summarizer {
        None => texts().sessions_and_summaries.to_owned(),
        Some(agent) => (texts().sessions_and_summaries_by)(agent.name),
    }
}

/// What is sent to whom, and when, before the user turns it on.
pub fn renew_summaries_hint(agent: Option<&Agent>) -> String {
    match agent {
        None => texts().no_summarizer.to_owned(),
        Some(agent) => (texts().renew_summaries_hint)(agent.name),
    }
}

pub fn new_session_with(agent: &Agent) -> String {
    (texts().new_session_with)(agent.name)
}

pub fn opener(opener: &Opener) -> String {
    match opener {
        Opener::Agent(agent) => (texts().in_terminal)(agent.name),
        Opener::Editor(_) | Opener::Program(_) => opener.name().to_owned(),
    }
}

pub fn more(count: usize) -> String {
    (texts().more)(count)
}

pub fn you_said(text: &str) -> String {
    (texts().you_said)(text)
}

pub fn agent_said(text: &str) -> String {
    (texts().agent_said)(text)
}

pub fn summary_offer(agent: &Agent) -> String {
    (texts().summary_offer)(agent.name)
}

pub fn summarizing(agent: &Agent) -> String {
    (texts().summarizing)(agent.name)
}

pub fn summary_origin(summary: &Summary, outdated: bool, now: i64) -> String {
    let by = codepick_system::agents().find(|agent| agent.id == summary.by);
    let by = by.map_or(&*summary.by, |agent| agent.name);
    (texts().summary_origin)(by, &ago(now - summary.at), outdated)
}

pub fn next_step(text: &str) -> String {
    (texts().next_step_is)(text)
}

pub fn requests(count: u32) -> String {
    (texts().requests)(count)
}

/// Who held a session, and when.
pub fn session_origin(session: &Session, now: i64) -> String {
    format!("{} · {}", session.agent.name, ago(now - session.at))
}

/// Who asked, when that was decided, and in which session.
pub fn decision_origin(decision: &Decision, now: i64) -> String {
    let agent = codepick_system::agents().find(|agent| agent.id == decision.agent);
    let agent = agent.map_or(&*decision.agent, |agent| agent.name);
    format!("{agent} · {} · {}", ago(now - decision.at), decision.topic)
}

/// Title and text of a notice.
pub fn notice(notice: &Notice, now: i64) -> (String, String) {
    let project = &notice.project.name;
    match &notice.about {
        About::Waiting(session) => (waiting(session), format!("{project}: {}", session.title)),
        About::Review {
            commits,
            capped,
            outdated,
        } => (
            (texts().much_changed)(project),
            (texts().not_confirmed)(*commits, *capped, *outdated),
        ),
        About::Summary { next } => ((texts().new_briefing)(project), next_step(next)),
        About::Memo(memo) => (
            (texts().note_doubted)(project),
            (texts().note_written)(&memo.text, &ago(now - memo.at)),
        ),
    }
}

pub fn progress(progress: Progress) -> &'static str {
    match progress {
        Progress::Unsaid => texts().no_status,
        Progress::Going => texts().in_progress,
        Progress::Paused => texts().paused,
        Progress::Blocked => texts().blocked,
        Progress::Done => texts().done,
    }
}

/// One line for the list, if there is anything to say.
pub fn memo(memo: &Memo) -> Option<String> {
    let status = (memo.progress != Progress::Unsaid).then(|| progress(memo.progress));
    let text = Some(&*memo.text).filter(|text| !text.is_empty());
    let parts: Vec<_> = status.into_iter().chain(text).collect();
    (!parts.is_empty()).then(|| parts.join(" · "))
}

pub fn note_too_long(excess: usize) -> String {
    (texts().note_too_long)(excess)
}

fn waiting(session: &Session) -> String {
    let texts = texts();
    let say = if session.permission {
        texts.asks_permission
    } else {
        texts.waiting
    };
    say(session.agent.name)
}

/// What a search finds a session by.
pub fn session(session: &Session) -> String {
    let title = &session.title;
    if session.question || session.permission {
        format!("{title} {}", waiting(session))
    } else {
        format!("{title} {}", session.agent.name)
    }
}

/// One line for the list if an agent needs an answer.
pub fn waits(session: &Session, now: i64) -> String {
    format!("{} · {}", waiting(session), ago(now - session.at))
}

/// Title and hint of an empty list.
pub fn empty(any_projects: bool) -> (&'static str, &'static str) {
    if any_projects {
        (texts().no_matches, texts().no_matches_hint)
    } else {
        (texts().no_projects, texts().no_projects_hint)
    }
}

pub fn section(section: Section) -> &'static str {
    match section {
        Section::Pinned => texts().pinned,
        Section::Recent => texts().recent,
        Section::Found => texts().found,
    }
}

pub fn kind(kind: Kind) -> &'static str {
    match kind {
        Kind::Folder => texts().folder,
        Kind::Workspace => texts().workspace,
    }
}

pub fn project_count(count: usize) -> String {
    (texts().projects_counted)(count)
}

/// The number leads to the log, see [`crate::trace`].
pub fn failure(failure: &Failure) -> String {
    format!("{} · #{}", error(&failure.error), failure.operation)
}

fn error(error: &Error) -> String {
    let texts = texts();
    match error {
        Error::EditorMissing { name } => (texts.missing)(name),
        Error::AgentMissing { name } => (texts.missing)(name),
        Error::OpenerMissing => texts.ask_opener.to_owned(),
        Error::ProgramUnknown { command } => (texts.program_unknown)(command),
        Error::LaunchFailed { name, reason } => (texts.not_started)(name, reason),
        Error::HistoryUnreadable { editor, .. } => (texts.history_unreadable)(editor),
        Error::PinsUnreadable { .. } => texts.pins_unreadable.to_owned(),
        Error::SessionsUnreadable { agent, .. } => (texts.sessions_unreadable)(agent),
        Error::TerminalMissing => texts.no_terminal.to_owned(),
        Error::SessionIdInvalid { agent } => (texts.not_continued)(agent),
        Error::AutostartFailed { .. } => texts.autostart_failed.to_owned(),
        Error::TrayUnavailable { .. } => texts.no_icons.to_owned(),
        Error::FolderUnreadable { path, .. } => {
            (texts.folder_unreadable)(&path.display().to_string())
        }
        Error::InstanceUnclear { .. } => texts.no_background.to_owned(),
        Error::ShortcutInvalid { keys, .. } => (texts.shortcut_invalid)(keys),
        Error::ShortcutUnavailable { keys, .. } => (texts.shortcut_unavailable)(keys),
        Error::NotesUnreadable { .. } => texts.notes_unreadable.to_owned(),
        Error::NotesNotSaved { .. } => texts.not_saved.to_owned(),
        Error::KeyUnavailable { .. } => texts.no_keychain.to_owned(),
        Error::DecisionsUnavailable { .. } => texts.decisions_unavailable.to_owned(),
        Error::SummarizerMissing => texts.no_summarizer.to_owned(),
        Error::SummaryFailed { agent, reason } => (texts.reported)(agent, reason),
        Error::SummaryInvalid { agent } => (texts.no_summary)(agent),
        Error::PinsNotSaved { reason } => (texts.pins_not_saved)(reason),
        Error::GitUnavailable { .. } => texts.no_git.to_owned(),
        Error::GitFailed { reason, .. } => (texts.reported)("Git", reason),
    }
}

/// One line for the list: what is open, and since when.
pub fn state(state: &ProjectState, now: i64) -> String {
    let mut parts = facts(state);
    if let Some(commit) = &state.last_commit {
        parts.push(ago(now - commit.at));
    }
    parts.join(" · ")
}

/// One line for the details: the branch, and what is open.
pub fn details(state: &ProjectState) -> String {
    let mut parts = facts(state);
    if !state.branch.is_empty() {
        parts.insert(0, state.branch.clone());
    }
    parts.join(" · ")
}

pub fn last_commit(subject: &str) -> String {
    (texts().last_commit)(subject)
}

fn facts(state: &ProjectState) -> Vec<String> {
    let mut parts = Vec::new();
    if state.unseen > 0 {
        parts.push((texts().unseen)(state.unseen, state.capped));
    }
    if state.dirty > 0 {
        parts.push((texts().dirty)(state.dirty));
    }
    if state.ahead > 0 {
        parts.push((texts().ahead)(state.ahead));
    }
    if parts.is_empty() && state.last_commit.is_some() {
        parts.push(texts().everything_committed.to_owned());
    }
    parts
}

/// For languages in which only one is singular.
fn counted<N: Copy + Display + PartialEq + From<bool>>(count: N, one: &str, many: &str) -> String {
    format!(
        "{count} {}",
        if count == N::from(true) { one } else { many }
    )
}

fn ago(seconds: i64) -> String {
    match seconds.max(0) {
        0..90 => texts().just_now.to_owned(),
        s @ 90..5400 => (texts().minutes_ago)((s + 30) / 60),
        s @ 5400..129_600 => (texts().hours_ago)((s + 1800) / 3600),
        s => (texts().days_ago)((s + 43_200) / 86_400),
    }
}

/// `~/Work/atlas` instead of the full path.
pub fn short_path(path: &Path, home: Option<&Path>) -> String {
    match home.and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) if !rest.as_os_str().is_empty() => {
            Path::new("~").join(rest).display().to_string()
        }
        _ => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use codepick_core::git::Commit;

    #[test]
    fn describes_what_is_open_and_when() {
        let mut project = ProjectState {
            branch: "main".into(),
            last_commit: Some(Commit {
                at: 1000,
                ..Commit::default()
            }),
            ..ProjectState::default()
        };
        assert_eq!(state(&project, 1000), "everything committed · just now");
        project.unseen = 1;
        project.dirty = 2;
        assert_eq!(
            state(&project, 1000 + 7200),
            "1 new agent commit · 2 uncommitted changes · 2 hours ago"
        );
        assert!(details(&project).starts_with("main · 1 new"));
        assert_eq!(state(&ProjectState::default(), 0), "");
    }

    #[test]
    fn the_first_language_there_is_counts() {
        let position = |chosen, of_system: &[&str]| {
            let of_system: Vec<_> = of_system.iter().map(ToString::to_string).collect();
            LANGUAGES[position(chosen, &of_system)].code
        };
        assert_eq!(position(None, &["de-AT", "en-US"]), "de");
        assert_eq!(position(None, &["en-GB", "de-DE"]), "en");
        assert_eq!(position(None, &["fr-FR", "de_DE"]), "de");
        assert_eq!(position(None, &["C"]), "en");
        assert_eq!(position(None, &[]), "en");
        assert_eq!(position(Some("de"), &["en-US"]), "de");
        // From a version that had more.
        assert_eq!(position(Some("fr"), &["de-DE"]), "de");
    }

    #[test]
    fn german_has_its_own_order_and_plural() {
        speak(Some("de"), &[]);
        assert_eq!(ago(100), "vor 2 Minuten");
        assert_eq!(ago(86_400 * 2), "vor 2 Tagen");
        assert_eq!(ago(3600 + 1800), "vor 2 Stunden");
        assert_eq!((texts().days_ago)(1), "vor 1 Tag");
        assert_eq!(
            (texts().not_confirmed)(1, false, true),
            "1 Agenten-Commit, den du noch nicht bestätigt hast. Das Briefing ist veraltet."
        );
        assert_eq!(
            (texts().not_confirmed)(100, true, false),
            "Mindestens 100 Agenten-Commits, die du noch nicht bestätigt hast."
        );
    }

    #[test]
    fn languages_are_told_apart() {
        for (index, language) in LANGUAGES.iter().enumerate() {
            assert_eq!(position(Some(language.code), &[]), index);
        }
    }

    #[test]
    fn shortens_only_below_the_home_folder() {
        let home = Some(Path::new("/home/me"));
        let below = if cfg!(windows) { r"~\a/b" } else { "~/a/b" };
        assert_eq!(short_path(Path::new("/home/me/a/b"), home), below);
        assert_eq!(short_path(Path::new("/home/meta/a"), home), "/home/meta/a");
        assert_eq!(short_path(Path::new("/home/me"), home), "/home/me");
    }
}
