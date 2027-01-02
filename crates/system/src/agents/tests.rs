//! The contract every adapter keeps. It runs for all of [`ADAPTERS`], so a new agent is
//! tested by being listed. What is special about one agent is tested in its own file.

use std::fs;

use serde_json::{Value, json};

use super::*;

/// One conversation that every agent stores in its own way: a request at 10:00, a new file,
/// and an answer at 10:05 that ends with a question.
pub struct Conversation {
    pub folder: &'static str,
    pub id: &'static str,
    pub title: &'static str,
    pub ask: &'static str,
    pub file: &'static str,
    pub reply: &'static str,
}

pub const TALK: Conversation = Conversation {
    // Only absolute folders count.
    folder: if cfg!(windows) {
        r"C:\work\atlas"
    } else {
        "/work/atlas"
    },
    id: "session-1",
    title: "Search with ranking",
    ask: "Build search",
    file: "src/a.rs",
    reply: "Done.\nTest it too?",
};

/// A temporary home folder.
pub struct Home(tempfile::TempDir);

impl Home {
    pub fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }

    pub fn store(&self, adapter: &Adapter) -> PathBuf {
        self.0.path().join(adapter.below_home).join(adapter.store)
    }

    pub fn transcripts(&self) -> AgentTranscripts {
        AgentTranscripts::below(self.0.path(), Choices::default())
    }

    pub fn history(&self, folder: &str) -> (Vec<Session>, Vec<Error>) {
        let history = self.transcripts().history(Path::new(folder), 20);
        (history.sessions, history.problems)
    }
}

pub fn write_lines(path: &Path, records: &[Value]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let lines: String = records.iter().map(|record| format!("{record}\n")).collect();
    fs::write(path, lines).unwrap();
}

pub fn stamp(minute: u32) -> String {
    format!("2026-01-02T10:{minute:02}:00.000Z")
}

#[test]
fn every_agent_tells_the_same_story() {
    for adapter in ADAPTERS {
        let home = Home::new();
        (adapter.sample)(&home.store(adapter), &TALK);
        let (sessions, problems) = home.history(TALK.folder);
        assert_eq!(problems, [], "{}", adapter.agent.id);
        let expected = Session {
            agent: &adapter.agent,
            id: TALK.id.into(),
            title: TALK.title.into(),
            started: 1_767_348_000,
            at: 1_767_348_300,
            asks: vec![TALK.ask.into()],
            turns: 1,
            reply: TALK.reply.into(),
            files: match adapter.agent.id {
                // Not to be seen in its journal.
                "freehand" => vec![],
                _ => vec![TALK.file.into()],
            },
            commits: vec![],
            question: true,
            asking: Some(TALK.reply.into()),
            decisions: vec![],
            permission: false,
        };
        assert_eq!(sessions, std::slice::from_ref(&expected));

        let (folders, problems) = home.transcripts().folders();
        assert_eq!(problems, []);
        let folders: Vec<_> = folders.into_iter().map(|(folder, _)| folder).collect();
        assert_eq!(folders, [PathBuf::from(TALK.folder)]);

        // The quick look finds the same, and only in its own folder.
        let other = PathBuf::from(format!("{}-two", TALK.folder));
        let latest = home.transcripts().latest(&[TALK.folder.into(), other]);
        assert_eq!(latest.problems, []);
        assert_eq!(latest.sessions.len(), 1);
        assert_eq!(latest.sessions[Path::new(TALK.folder)], expected);
    }
}

#[test]
fn every_agent_reports_what_it_cannot_read_and_hides_no_other() {
    for broken in ADAPTERS {
        let home = Home::new();
        for adapter in ADAPTERS {
            (adapter.sample)(&home.store(adapter), &TALK);
        }
        // Every file of this one becomes something else.
        spoil(&home.store(broken));
        let (sessions, problems) = home.history(TALK.folder);
        assert_eq!(sessions.len(), ADAPTERS.len() - 1, "{}", broken.agent.id);
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert_eq!(problems[0].code(), "sessions_unreadable");
        assert!(problems[0].to_string().contains(broken.agent.name));
        let (folders, problems) = home.transcripts().folders();
        assert_eq!((folders.len(), problems.len()), (ADAPTERS.len() - 1, 1));
    }
}

/// As the agents sent them when this was written, without what is not read.
#[test]
fn every_agent_can_say_that_it_asks_for_permission() {
    let hook =
        |event: &str| json!({"session_id": TALK.id, "hook_event_name": event, "tool_name": "Bash"});
    let event = |kind: &str| json!({"type": kind, "data": {"id": "per_1", "sessionID": TALK.id}});
    // When the conversation ends, see `TALK`.
    let end = 1_767_348_300;
    for adapter in ADAPTERS.iter().filter(|adapter| adapter.signal.is_some()) {
        let agent = adapter.agent.id;
        let (asks, answered, other) = match agent {
            "opencode" => (
                event("permission.asked"),
                event("permission.replied"),
                event("x"),
            ),
            _ => (hook("PermissionRequest"), hook("Stop"), hook("PreToolUse")),
        };
        let home = Home::new();
        (adapter.sample)(&home.store(adapter), &TALK);
        let signals = Signals::at(Some(home.0.path().join("projects.sqlite3")));
        let asking = || {
            let latest = home.transcripts().latest(&[TALK.folder.into()]);
            let history = home.history(TALK.folder).0;
            assert_eq!(
                latest.sessions[Path::new(TALK.folder)].permission,
                history[0].permission
            );
            history[0].permission
        };
        assert!(!asking());
        assert!(!signals.take(agent, &other, end).unwrap());
        assert!(!asking());
        assert!(signals.take(agent, &asks, end).unwrap(), "{agent}");
        assert!(asking(), "{agent}");
        assert!(!signals.take(agent, &other, end).unwrap());
        assert!(asking(), "{agent}");
        assert!(!signals.take(agent, &answered, end).unwrap());
        assert!(!asking(), "{agent}");
        // Asked before the last answer, so that is over.
        signals.take(agent, &asks, end - 1).unwrap();
        assert!(!asking(), "{agent}");
    }
}

#[test]
fn a_hook_of_somebody_else_leaves_no_trace() {
    let home = tempfile::tempdir().unwrap();
    let database = home.path().join("projects.sqlite3");
    let signals = Signals::at(Some(database.clone()));
    let below = json!({"session_id": "1", "hook_event_name": "PermissionRequest", "agent_id": "a"});
    for (agent, said) in [
        (
            "nobody",
            json!({"session_id": "1", "hook_event_name": "PermissionRequest"}),
        ),
        ("claude", json!({"hook_event_name": "PermissionRequest"})),
        ("claude", json!(["nonsense"])),
        ("claude", below),
    ] {
        assert!(!signals.take(agent, &said, 1).unwrap(), "{said}");
    }
    assert!(!database.exists());
}

fn spoil(path: &Path) {
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            spoil(&entry.unwrap().path());
        }
    } else {
        fs::write(path, "not what it was\n".repeat(30)).unwrap();
    }
}

#[test]
fn agents_never_used_are_no_problem() {
    assert_eq!(Home::new().history(TALK.folder), (vec![], vec![]));
}

#[test]
fn an_agent_can_be_left_out_or_moved() {
    let home = Home::new();
    let moved = home.0.path().join("moved");
    let choices = Choices::default();
    let transcripts = AgentTranscripts::at(None, None, choices.clone(), |adapter| {
        Some(moved.join(adapter.agent.id))
    });
    let count = || {
        let history = transcripts.history(Path::new(TALK.folder), 20);
        history.sessions.len()
    };
    for adapter in ADAPTERS {
        (adapter.sample)(&moved.join(adapter.agent.id).join(adapter.store), &TALK);
    }
    assert_eq!(count(), ADAPTERS.len());
    // Counts at once, without a new start.
    let mut settings = choices.get();
    settings.agents_off = agents().skip(1).map(|agent| agent.id.to_owned()).collect();
    choices.set(settings);
    assert_eq!(count(), 1);
}

#[test]
fn agents_have_their_own_ids() {
    let mut ids: Vec<_> = agents().map(|agent| agent.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), ADAPTERS.len());
}
