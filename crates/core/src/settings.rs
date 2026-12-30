//! What the user can choose.

/// As in the GTK app.
pub const DEFAULT_SHORTCUT: &str = "Ctrl+Alt+O";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    /// The keys that call Codepick from anywhere, such as `Ctrl+Alt+O`. After an `@` may
    /// follow the place of the last key, for keyboards on which it differs from its letter.
    pub shortcut: Option<String>,
    /// Id of the agent that summarizes; `None` takes the first one found.
    pub agent: Option<String>,
    /// Id of the terminal; `None` takes the first one found.
    pub terminal: Option<String>,
    /// Ids of agents that are left alone. Named like this, new ones take part by themselves.
    pub agents_off: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Change {
    Shortcut(Option<String>),
    Agent(Option<String>),
    Terminal(Option<String>),
    UseAgent {
        id: String,
        used: bool,
    },
    /// Not one of [`Settings`]: the system itself remembers it.
    StartAtLogin(bool),
}

/// Names under which settings are stored. All but the first are those of the GTK app.
pub const SHORTCUT: &str = "shortcut_everywhere";
pub const AGENT: &str = "agent";
pub const TERMINAL: &str = "terminal";
pub const AGENTS_OFF: &str = "agents_off";
const NO_SHORTCUT: &str = "none";

impl Settings {
    /// `stored` gives the text of a setting, if it was ever changed.
    pub fn read(stored: impl Fn(&str) -> Option<String>) -> Self {
        let chosen = |name| stored(name).filter(|text| !text.is_empty());
        let shortcut = chosen(SHORTCUT).unwrap_or_else(|| DEFAULT_SHORTCUT.to_owned());
        let agents_off = chosen(AGENTS_OFF).unwrap_or_default();
        let agents_off = agents_off.split(',').map(str::trim);
        Self {
            shortcut: (!shortcut.eq_ignore_ascii_case(NO_SHORTCUT)).then_some(shortcut),
            agent: chosen(AGENT),
            terminal: chosen(TERMINAL),
            agents_off: agents_off
                .filter(|id| !id.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    /// Takes over the change and tells what to store for it.
    pub fn apply(&mut self, change: &Change) -> Option<(&'static str, String)> {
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
            Change::StartAtLogin(_) => None,
        }
    }

    pub fn uses(&self, agent: &crate::Agent) -> bool {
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
        for change in [
            Change::Shortcut(None),
            Change::Shortcut(Some("Cmd+Shift+Z@KeyY".to_owned())),
            Change::Agent(Some("codex".to_owned())),
            Change::Agent(None),
            Change::Terminal(Some("kitty".to_owned())),
            agent("claude", false),
            agent("codex", false),
            agent("codex", false),
            agent("claude", true),
        ] {
            stored.extend(settings.apply(&change));
            let read = Settings::read(|name| stored.get(name).cloned());
            assert_eq!(read, settings, "{change:?}");
        }
        assert_eq!(settings.agents_off, ["codex"]);
        assert_eq!(settings.agent, None);
    }

    #[test]
    fn without_any_choice_everything_takes_part() {
        let settings = Settings::default();
        assert_eq!(settings.shortcut.as_deref(), Some(DEFAULT_SHORTCUT));
        assert!(settings.agents_off.is_empty());
    }
}
