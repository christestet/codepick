//! The contract every adapter keeps. It runs for all of [`ADAPTERS`], so a new agent is
//! tested by being listed. What is special about one agent is tested in its own file.

use std::fs;

use serde_json::Value;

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
    folder: "/work/atlas",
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
            files: vec![TALK.file.into()],
            commits: vec![],
            question: true,
        };
        assert_eq!(sessions, std::slice::from_ref(&expected));

        let (folders, problems) = home.transcripts().folders();
        assert_eq!(problems, []);
        let folders: Vec<_> = folders.into_iter().map(|(folder, _)| folder).collect();
        assert_eq!(folders, [PathBuf::from(TALK.folder)]);

        // The quick look finds the same, and only in its own folder.
        let other = PathBuf::from("/work/atlas-two");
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
    let transcripts = AgentTranscripts::at(None, choices.clone(), |_| Some(moved.clone()));
    let count = || {
        let history = transcripts.history(Path::new(TALK.folder), 20);
        history.sessions.len()
    };
    for adapter in ADAPTERS {
        (adapter.sample)(&moved.join(adapter.store), &TALK);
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
