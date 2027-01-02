//! What the user can choose.

use std::path::PathBuf;

use crate::Agent;
use crate::notices::Kind;

/// As in the GTK app.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+O";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The keys that call Codepick from anywhere, such as `Ctrl+Alt+O`. After an `@` may
    /// follow the place of the last key, for keyboards on which it differs from its letter.
    pub shortcut: Option<String>,
    /// Id of the agent for new sessions and summaries; `None` takes the first one found.
    pub agent: Option<String>,
    /// Id of what opens projects, see [`crate::Opener::id`]; `None` takes the editor each was
    /// last seen in.
    pub opener: Option<String>,
    /// Ids of editors that are not offered.
    pub editors_off: Vec<String>,
    /// Id of the terminal; `None` takes the first one found.
    pub terminal: Option<String>,
    /// Ids of agents that are left alone. Named like this, new ones take part by themselves.
    pub agents_off: Vec<String>,
    /// Folders that are searched for projects.
    pub roots: Vec<PathBuf>,
    /// Whether projects agents worked in are found as well.
    pub from_sessions: bool,
    /// Code of the language, such as `de`; `None` goes by the system.
    pub language: Option<String>,
    /// Whether there is an icon in the menu bar or panel.
    pub icon: bool,
    /// Whether Codepick tells anything unasked, see [`Self::tells`].
    pub notify: bool,
    pub notify_waiting: bool,
    pub notify_review: bool,
    pub notify_summary: bool,
    pub notify_memo: bool,
    /// Whether summaries are renewed without being asked for. This sends data to an agent, so
    /// it is off until the user turns it on.
    pub renew_summaries: bool,
    /// Whether decisions are kept, encrypted, when agents delete their sessions.
    pub keep_decisions: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Shortcut(Option<String>),
    Agent(Option<String>),
    Opener(Option<String>),
    Terminal(Option<String>),
    UseAgent {
        id: String,
        used: bool,
    },
    SearchIn {
        folder: PathBuf,
        on: bool,
    },
    FromSessions(bool),
    Language(Option<String>),
    Icon(bool),
    RenewSummaries(bool),
    KeepDecisions(bool),
    Notify(bool),
    NotifyAbout {
        kind: Kind,
        on: bool,
    },
    /// Not one of [`Settings`], but remembered next to them.
    Hide {
        project: PathBuf,
        hidden: bool,
    },
    /// Not one of [`Settings`]: the system itself remembers it.
    StartAtLogin(bool),
}

/// Names under which settings are stored. All but the first three are those of the GTK app.
pub const SHORTCUT: &str = "shortcut_everywhere";
pub const ICON: &str = "menu_icon";
pub const LANGUAGE: &str = "language";
pub const AGENT: &str = "agent";
pub const TERMINAL: &str = "terminal";
pub const OPENER: &str = "ide";
pub const EDITORS_OFF: &str = "ides_off";
pub const AGENTS_OFF: &str = "agents_off";
pub const ROOTS: &str = "roots";
pub const FROM_SESSIONS: &str = "from_sessions";
pub const NOTIFY: &str = "notify";
pub const NOTIFY_WAITING: &str = "notify_waiting";
pub const NOTIFY_REVIEW: &str = "notify_review";
pub const NOTIFY_SUMMARY: &str = "notify_brief";
pub const NOTIFY_MEMO: &str = "notify_note";
pub const RENEW_SUMMARIES: &str = "auto_brief";
pub const KEEP_DECISIONS: &str = "keep_decisions";
const NO_SHORTCUT: &str = "none";

impl Settings {
    /// `stored` gives the text of a setting, if it was ever changed.
    pub fn read(stored: impl Fn(&str) -> Option<String>) -> Self {
        let chosen = |name| stored(name).filter(|text| !text.is_empty());
        let is_on = |name| chosen(name).is_none_or(|text| text != "0");
        let shortcut = chosen(SHORTCUT).unwrap_or_else(|| DEFAULT_SHORTCUT.to_owned());
        let roots = chosen(ROOTS).unwrap_or_default();
        let ids = |name| -> Vec<String> {
            let ids = chosen(name).unwrap_or_default();
            let ids = ids.split(',').map(str::trim).filter(|id| !id.is_empty());
            ids.map(str::to_owned).collect()
        };
        Self {
            shortcut: (!shortcut.eq_ignore_ascii_case(NO_SHORTCUT)).then_some(shortcut),
            agent: chosen(AGENT),
            opener: chosen(OPENER),
            editors_off: ids(EDITORS_OFF),
            terminal: chosen(TERMINAL),
            agents_off: ids(AGENTS_OFF),
            roots: roots
                .lines()
                .map(PathBuf::from)
                .filter(|path| path.is_absolute())
                .collect(),
            from_sessions: is_on(FROM_SESSIONS),
            language: chosen(LANGUAGE),
            icon: is_on(ICON),
            notify: is_on(NOTIFY),
            notify_waiting: is_on(NOTIFY_WAITING),
            notify_review: is_on(NOTIFY_REVIEW),
            notify_summary: is_on(NOTIFY_SUMMARY),
            notify_memo: is_on(NOTIFY_MEMO),
            renew_summaries: chosen(RENEW_SUMMARIES).as_deref() == Some("1"),
            keep_decisions: is_on(KEEP_DECISIONS),
        }
    }

    /// Takes over the change and tells what to store for it.
    pub fn apply(&mut self, change: &Change) -> Option<(&'static str, String)> {
        let switch = |setting: &mut bool, name, on: bool| {
            *setting = on;
            Some((name, u8::from(on).to_string()))
        };
        match change {
            Change::Shortcut(keys) => {
                self.shortcut.clone_from(keys);
                let keys = keys.as_deref().unwrap_or(NO_SHORTCUT);
                Some((SHORTCUT, keys.to_owned()))
            }
            Change::Agent(id) => {
                self.agent.clone_from(id);
                Some((AGENT, id.clone().unwrap_or_default()))
            }
            Change::Opener(id) => {
                self.opener.clone_from(id);
                Some((OPENER, id.clone().unwrap_or_default()))
            }
            Change::Terminal(id) => {
                self.terminal.clone_from(id);
                Some((TERMINAL, id.clone().unwrap_or_default()))
            }
            Change::UseAgent { id, used } => {
                self.agents_off.retain(|other| other != id);
                if !used {
                    self.agents_off.push(id.clone());
                }
                Some((AGENTS_OFF, self.agents_off.join(",")))
            }
            Change::SearchIn { folder, on } => {
                self.roots.retain(|other| other != folder);
                if *on {
                    self.roots.push(folder.clone());
                }
                let roots: Vec<_> = self
                    .roots
                    .iter()
                    .map(|root| root.to_string_lossy())
                    .collect();
                Some((ROOTS, roots.join("\n")))
            }
            Change::FromSessions(on) => switch(&mut self.from_sessions, FROM_SESSIONS, *on),
            Change::Language(code) => {
                self.language.clone_from(code);
                Some((LANGUAGE, code.clone().unwrap_or_default()))
            }
            Change::Icon(on) => switch(&mut self.icon, ICON, *on),
            Change::RenewSummaries(on) => switch(&mut self.renew_summaries, RENEW_SUMMARIES, *on),
            Change::KeepDecisions(on) => switch(&mut self.keep_decisions, KEEP_DECISIONS, *on),
            Change::Notify(on) => switch(&mut self.notify, NOTIFY, *on),
            Change::NotifyAbout { kind, on } => match kind {
                Kind::Waiting => switch(&mut self.notify_waiting, NOTIFY_WAITING, *on),
                Kind::Review => switch(&mut self.notify_review, NOTIFY_REVIEW, *on),
                Kind::Summary => switch(&mut self.notify_summary, NOTIFY_SUMMARY, *on),
                Kind::Memo => switch(&mut self.notify_memo, NOTIFY_MEMO, *on),
            },
            Change::Hide { .. } | Change::StartAtLogin(_) => None,
        }
    }

    /// The agent the user chose, or the first one of those that take part.
    pub fn preferred(
        &self,
        agents: impl IntoIterator<Item = &'static Agent>,
    ) -> Option<&'static Agent> {
        let used: Vec<_> = agents
            .into_iter()
            .filter(|agent| self.uses(agent))
            .collect();
        used.iter()
            .find(|agent| self.agent.as_deref() == Some(agent.id))
            .or(used.first())
            .copied()
    }

    pub fn tells(&self, kind: Kind) -> bool {
        self.notify
            && match kind {
                Kind::Waiting => self.notify_waiting,
                Kind::Review => self.notify_review,
                Kind::Summary => self.notify_summary,
                Kind::Memo => self.notify_memo,
            }
    }

    /// `editor` is its id.
    pub fn offers(&self, editor: &str) -> bool {
        !self.editors_off.iter().any(|id| id == editor)
    }

    pub fn uses(&self, agent: &Agent) -> bool {
        !self.agents_off.iter().any(|id| id == agent.id)
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self::read(|_| None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn every_change_survives_storing() {
        let mut settings = Settings::default();
        let mut stored = HashMap::new();
        let agent = |id: &str, used| Change::UseAgent {
            id: id.to_owned(),
            used,
        };
        let search_in = |folder: &str, on| Change::SearchIn {
            folder: folder.into(),
            on,
        };
        let (work, all) = if cfg!(windows) {
            (r"C:\work", r"C:\my projects, all")
        } else {
            ("/work", "/my projects, all")
        };
        for change in [
            Change::Shortcut(None),
            Change::Shortcut(Some("Cmd+Shift+Z@KeyY".to_owned())),
            Change::Agent(Some("codex".to_owned())),
            Change::Agent(None),
            Change::Opener(Some("agent:codex".to_owned())),
            Change::Terminal(Some("kitty".to_owned())),
            agent("claude", false),
            agent("codex", false),
            agent("codex", false),
            agent("claude", true),
            search_in(work, true),
            search_in(all, true),
            search_in(work, true),
            search_in(work, false),
            Change::FromSessions(false),
            Change::Language(Some("de".to_owned())),
            Change::Icon(false),
            Change::RenewSummaries(true),
            Change::KeepDecisions(false),
            Change::Notify(false),
            Change::NotifyAbout {
                kind: Kind::Review,
                on: false,
            },
            Change::Notify(true),
        ] {
            stored.extend(settings.apply(&change));
            let read = Settings::read(|name| stored.get(name).cloned());
            assert_eq!(read, settings, "{change:?}");
        }
        assert_eq!(settings.agents_off, ["codex"]);
        assert_eq!(settings.agent, None);
        assert_eq!(settings.roots, [PathBuf::from(all)]);
        assert!(!settings.from_sessions && !settings.icon && settings.renew_summaries);
        assert!(!settings.keep_decisions);
        assert!(settings.tells(Kind::Waiting) && !settings.tells(Kind::Review));
    }

    #[test]
    fn the_preferred_agent_must_be_there_and_take_part() {
        const fn agent(id: &'static str) -> Agent {
            Agent {
                id,
                name: id,
                resume: &[],
            }
        }
        static AGENTS: [Agent; 2] = [agent("a"), agent("b")];
        let preferred = |settings: &Settings| settings.preferred(&AGENTS).map(|agent| agent.id);
        let mut settings = Settings::default();
        assert_eq!(preferred(&settings), Some("a"));
        settings.agent = Some("b".to_owned());
        assert_eq!(preferred(&settings), Some("b"));
        settings.agent = Some("gone".to_owned());
        assert_eq!(preferred(&settings), Some("a"));
        settings.agents_off = vec!["a".to_owned()];
        assert_eq!(preferred(&settings), Some("b"));
        assert_eq!(settings.preferred([]), None);
    }

    #[test]
    fn nothing_is_sent_unasked_unless_the_user_said_so() {
        for (stored, on) in [
            (None, false),
            (Some(""), false),
            (Some("yes"), false),
            (Some("1"), true),
        ] {
            let settings = Settings::read(|_| stored.map(str::to_owned));
            assert_eq!(settings.renew_summaries, on, "{stored:?}");
        }
    }

    #[test]
    fn without_any_choice_everything_takes_part() {
        let settings = Settings::default();
        assert_eq!(settings.shortcut.as_deref(), Some(DEFAULT_SHORTCUT));
        assert!(settings.agents_off.is_empty() && settings.from_sessions);
        assert!(settings.icon && Kind::ALL.iter().all(|kind| settings.tells(*kind)));
    }
}
