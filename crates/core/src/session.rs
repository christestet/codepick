//! Conversations with coding agents, whatever agent held them.

use std::path::Path;

use crate::decision::{Decision, closing_question};
use crate::git::Commit;

/// A coding agent that runs in a terminal. The known ones are listed by `codepick-system`;
/// nothing else may depend on a certain one.
#[derive(Debug, PartialEq, Eq)]
pub struct Agent {
    /// Its command.
    pub id: &'static str,
    pub name: &'static str,
    /// Arguments before the id of a session to continue.
    pub resume: &'static [&'static str],
}

/// How many requests, files and commits one session keeps.
const KEEP: usize = 60;
/// Decisions are what remains of a session, so there is room for those of a long one.
const DECISIONS: usize = 500;
/// A question nobody answered for two weeks is not waiting any more.
const FORGOTTEN: i64 = 14 * 24 * 3600;
/// Work is often committed shortly after the last answer.
const AFTERWARDS: i64 = 15 * 60;

/// One conversation. A reader starts it with [`Session::new`], tells it what happened in
/// order, and ends with [`Session::finish`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub agent: &'static Agent,
    pub id: String,
    pub title: String,
    /// Seconds since 1970.
    pub started: i64,
    pub at: i64,
    /// What the user asked for, oldest first. `turns` counts also those not kept.
    pub asks: Vec<String>,
    pub turns: u32,
    /// The last answer.
    pub reply: String,
    /// Edited with the agent's own tools, relative to the project. Edits through a shell
    /// are not recorded by any agent.
    pub files: Vec<String>,
    /// Subjects of the commits made meanwhile, see [`Session::attach`].
    pub commits: Vec<String>,
    /// The agent handed the turn back with a question.
    pub question: bool,
    /// What it asked, as long as that is open. A tool may ask without saying what.
    pub asking: Option<String>,
    /// What the user decided when asked, oldest first.
    pub decisions: Vec<Decision>,
    /// It asked for permission to use a tool and did not go on since, see
    /// [`Session::asked_permission`].
    pub permission: bool,
}

impl Session {
    pub fn new(agent: &'static Agent, id: impl Into<String>, at: i64) -> Self {
        Self {
            agent,
            id: id.into(),
            title: String::new(),
            started: 0,
            at,
            asks: Vec::new(),
            turns: 0,
            reply: String::new(),
            files: Vec::new(),
            commits: Vec::new(),
            question: false,
            asking: None,
            decisions: Vec::new(),
            permission: false,
        }
    }

    /// Something was said at this time. Agents do not always write in the order of time.
    pub fn spoke_at(&mut self, at: i64) {
        if self.started == 0 {
            self.started = at;
            self.at = at;
        }
        self.at = self.at.max(at);
    }

    /// The user typed something. Context that programs put in is not a request.
    pub fn asked(&mut self, text: &str) {
        const INJECTED: [&str; 3] = ["<", "# AGENTS.md", "[Request interrupted"];
        let text = text.trim();
        if text.is_empty() || INJECTED.iter().any(|start| text.starts_with(start)) {
            return;
        }
        self.question = false;
        if let Some(question) = self.asking.take() {
            self.decided(&question, text);
        }
        self.turns += 1;
        if self.asks.len() < KEEP {
            self.asks.push(clip(text, 1200));
        }
    }

    pub fn replied(&mut self, text: &str) {
        if let Some(last) = text.trim().lines().last() {
            self.reply = clip(text.trim(), 4000);
            self.question = last.contains('?');
            self.asking = closing_question(text);
        }
    }

    /// The user answered a question, at the time something was last said.
    pub fn decided(&mut self, question: &str, answer: &str) {
        if self.decisions.len() < DECISIONS {
            self.decisions
                .extend(Decision::new(question, answer, self.at));
        }
    }

    /// The agent went on with a tool; some tools put a question to the user.
    pub fn used_tool(&mut self, asks: bool) {
        self.question = asks;
        self.asking = None;
    }

    /// A tool gave its result, so a question put with it is answered.
    pub fn tool_finished(&mut self) {
        self.question = false;
        self.asking = None;
    }

    /// The agent said at this time that it needs permission to use a tool. Transcripts do not
    /// show that, only that something follows: then the user has answered.
    pub fn asked_permission(&mut self, at: i64) {
        self.permission = at >= self.at;
    }

    pub fn edited(&mut self, file: &str, project: &Path) {
        let file = Path::new(file.trim());
        let name = file.strip_prefix(project).unwrap_or(file);
        let name = name.to_string_lossy();
        if !name.is_empty() && self.files.len() < KEEP && !self.files.iter().any(|f| *f == name) {
            self.files.push(name.into_owned());
        }
    }

    /// `None` if nobody said anything.
    pub fn finish(mut self) -> Option<Self> {
        if self.asks.is_empty() && self.reply.is_empty() {
            return None;
        }
        if self.title.trim().is_empty() {
            self.title = self.asks.first().cloned().unwrap_or_default();
        }
        self.title = clip(&one_line(&self.title), 120);
        if self.started == 0 {
            self.started = self.at;
        }
        for decision in &mut self.decisions {
            self.agent.id.clone_into(&mut decision.agent);
            decision.session.clone_from(&self.id);
            decision.topic.clone_from(&self.title);
        }
        Some(self)
    }

    /// Whether the agent is waiting for the user.
    pub fn waits(&self, now: i64) -> bool {
        (self.question || self.permission) && now - self.at < FORGOTTEN
    }

    /// Takes the commits that were made while it ran. By time, so an approximation.
    pub fn attach(&mut self, log: &[Commit]) {
        self.commits = log
            .iter()
            .filter(|commit| commit.at >= self.started && commit.at <= self.at + AFTERWARDS)
            .take(KEEP)
            .map(|commit| commit.subject.clone())
            .collect();
    }
}

/// Whether a session held in `folder` belongs to `project`. Everything lies below the home
/// folder, so there only the folder itself counts.
pub fn belongs(folder: &Path, project: &Path, home: Option<&Path>) -> bool {
    folder == project || (Some(project) != home && folder.starts_with(project))
}

pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most `max` bytes, cut between characters.
pub(crate) fn clip(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    format!("{}…", &text[..text.floor_char_boundary(max)])
}

#[cfg(test)]
mod tests {
    use super::*;

    static AGENT: Agent = Agent {
        id: "agent",
        name: "Agent",
        resume: &[],
    };

    fn session() -> Session {
        Session::new(&AGENT, "1", 100)
    }

    #[test]
    fn requests_keep_their_order_without_injected_text() {
        let mut s = session();
        for text in [
            "Build search",
            "<system-reminder>x</system-reminder>",
            "[Request interrupted by user]",
            " Now\ntest it ",
        ] {
            s.asked(text);
        }
        assert_eq!(s.asks, ["Build search", "Now\ntest it"]);
        assert_eq!(s.turns, 2);
        assert_eq!(s.finish().unwrap().title, "Build search");
        assert_eq!(session().finish(), None);
    }

    #[test]
    fn waits_only_while_a_question_is_open() {
        let mut s = session();
        s.replied("Done.\nShall I test it?\n");
        assert!(s.waits(100));
        assert!(!s.waits(100 + FORGOTTEN));
        // It went on by itself.
        s.used_tool(false);
        assert!(!s.waits(100));
        s.used_tool(true);
        assert!(s.waits(100));
        s.tool_finished();
        assert!(!s.waits(100));
        s.replied("Which one?");
        s.asked("The first");
        assert!(!s.waits(100));
        s.replied("Why? Because.\nDone.");
        assert!(!s.waits(100));
    }

    #[test]
    fn an_answer_to_a_question_is_a_decision() {
        let mut s = session();
        s.asked("Build search");
        s.replied("Done.\n\nRank by name or by date?");
        assert_eq!(
            s.asking.as_deref(),
            Some("Done.\n\nRank by name or by date?")
        );
        s.spoke_at(200);
        s.asked("By date, names are all alike");
        assert_eq!(s.asking, None);
        // It went on by itself, so nobody decided this.
        s.replied("Shall I go on?");
        s.used_tool(false);
        s.replied("Ready.");
        s.asked("Thanks");
        let s = s.finish().unwrap();
        assert_eq!(
            s.decisions,
            [Decision {
                agent: "agent".into(),
                session: "1".into(),
                topic: "Build search".into(),
                at: 200,
                question: "Done.\n\nRank by name or by date?".into(),
                answer: "By date, names are all alike".into(),
            }]
        );
    }

    #[test]
    fn waits_for_permission_until_the_transcript_goes_on() {
        let mut s = session();
        s.spoke_at(100);
        s.used_tool(false);
        // The call is written first, often in the same second.
        s.asked_permission(100);
        assert!(s.waits(100));
        assert!(!s.waits(100 + FORGOTTEN));
        // The result of the call, or that the user said no.
        s.spoke_at(101);
        s.asked_permission(100);
        assert!(!s.waits(101));
        // Claude Code writes the call after its start, with the time before.
        s.spoke_at(100);
        s.asked_permission(100);
        assert!(!s.waits(101));
    }

    #[test]
    fn files_are_relative_and_unique() {
        let mut s = session();
        for file in ["/p/src/a.c", "/p/src/a.c", "src/b.c", "/other/c.c", ""] {
            s.edited(file, Path::new("/p"));
        }
        assert_eq!(s.files, ["src/a.c", "src/b.c", "/other/c.c"]);
    }

    #[test]
    fn takes_the_commits_made_meanwhile() {
        let commit = |at, subject: &str| Commit {
            at,
            subject: subject.into(),
            ..Commit::default()
        };
        let mut s = session();
        s.spoke_at(100);
        s.spoke_at(200);
        s.attach(&[commit(5000, "late"), commit(150, "in"), commit(50, "early")]);
        assert_eq!(s.commits, ["in"]);
    }

    #[test]
    fn a_project_owns_what_happened_below_it() {
        let belongs = |folder: &str, project: &str| {
            super::belongs(
                Path::new(folder),
                Path::new(project),
                Some(Path::new("/home/me")),
            )
        };
        assert!(belongs("/home/me/a/sub", "/home/me/a"));
        assert!(!belongs("/home/me/ab", "/home/me/a"));
        assert!(belongs("/home/me", "/home/me"));
        assert!(!belongs("/home/me/a", "/home/me"));
    }

    #[test]
    fn cuts_between_characters() {
        assert_eq!(clip("aäöü", 4), "aä…");
        assert_eq!(clip("abc", 3), "abc");
    }
}
