//! OpenCode: one SQLite database for everything.

use std::path::{Path, PathBuf};
use std::time::Duration;

use codepick_core::session::belongs;
use codepick_core::{Agent, Session};
use rusqlite::{Connection, OpenFlags, params};
use serde_json::Value;

use super::records::{blocks, is_message, message, text};
use super::{Adapter, Depth, Failure, Reader, Signal, Store, Tally, Wanted};

pub static ADAPTER: Adapter = Adapter {
    agent: Agent {
        id: "opencode",
        name: "OpenCode",
        resume: &["--session"],
    },
    variable: "XDG_DATA_HOME",
    below_home: ".local/share",
    summarize: None,
    signal: Some(signal),
    store: "opencode/opencode.db",
    open: |store| Ok(Box::new(OpenCode::open(store)?)),
    #[cfg(test)]
    sample: tests::sample,
};

const LIMIT: i64 = 400;

/// Tools that put a question to the user.
const QUESTIONS: &[&str] = &["question"];

/// It has events instead of hooks; a plugin passes them on.
fn signal(event: &Value) -> Option<Signal> {
    let session = Some(text(event, "/data/sessionID")).filter(|id| !id.is_empty())?;
    match text(event, "/type") {
        "permission.asked" => Some(Signal::Asks(session.to_owned())),
        "permission.replied" => Some(Signal::Settled(session.to_owned())),
        _ => None,
    }
}

struct OpenCode {
    path: PathBuf,
    home: Option<PathBuf>,
    database: Connection,
    sessions: Vec<Row>,
}

struct Row {
    folder: PathBuf,
    id: String,
    title: String,
    started: i64,
    at: i64,
}

impl OpenCode {
    fn open(Store { path, home }: Store) -> Result<Self, Failure> {
        let connect = || -> rusqlite::Result<(Connection, Vec<Row>)> {
            let database = Connection::open_with_flags(
                &path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
            )?;
            database.busy_timeout(Duration::from_millis(500))?;
            let sessions = database
                .prepare(
                    "SELECT directory, id, coalesce(title, ''), time_created, time_updated \
                     FROM session_v2 WHERE parent_id IS NULL ORDER BY time_updated DESC LIMIT ?1",
                )?
                .query_map([LIMIT], |row| {
                    Ok(Row {
                        folder: row.get::<_, String>(0)?.into(),
                        id: row.get(1)?,
                        title: row.get(2)?,
                        started: row.get::<_, i64>(3)? / 1000,
                        at: row.get::<_, i64>(4)? / 1000,
                    })
                })?
                .collect::<Result<_, _>>()?;
            Ok((database, sessions))
        };
        let (database, sessions) = connect().map_err(|error| Failure::new(&path, error))?;
        Ok(Self {
            path,
            home,
            database,
            sessions,
        })
    }

    fn session(
        &self,
        row: &Row,
        project: &Path,
        depth: Depth,
        tally: &mut Tally,
    ) -> rusqlite::Result<Session> {
        // The newest messages, in the order they were written.
        const MESSAGES: &str = "SELECT type, data FROM (SELECT type, data, seq FROM session_message \
             WHERE session_id = ?1 AND type IN ('user', 'assistant') ORDER BY seq DESC LIMIT ?2) \
             ORDER BY seq";
        let limit = match depth {
            Depth::End => 40,
            Depth::Whole => 20_000,
        };
        let mut session = Session::new(&ADAPTER.agent, &row.id, row.started);
        session.title.clone_from(&row.title);
        session.started = row.started;
        let mut messages = self.database.prepare_cached(MESSAGES)?;
        let mut messages = messages.query(params![row.id, limit])?;
        while let Some(line) = messages.next()? {
            let (kind, data): (String, String) = (line.get(0)?, line.get(1)?);
            match serde_json::from_str::<Value>(&data) {
                Ok(data) if kind == "user" => {
                    spoke(&mut session, &data["time"]["created"]);
                    tally.count("requests", data["text"].is_string());
                    session.asked(text(&data, "/text"));
                }
                Ok(data) => {
                    spoke(&mut session, &data["time"]["created"]);
                    tally.count(
                        "answers",
                        is_message(&data["content"], &["tool", "reasoning"]),
                    );
                    answer(&mut session, &data, project);
                }
                Err(error) => tracing::debug!(id = row.id, %error, "message skipped"),
            }
        }
        session.spoke_at(row.at);
        if session.reply.is_empty() {
            self.older_reply(&mut session, tally)?;
        }
        Ok(session)
    }

    /// Versions before the answer moved into the message kept it in a table of its own.
    fn older_reply(&self, session: &mut Session, tally: &mut Tally) -> rusqlite::Result<()> {
        if !self.database.table_exists(None, "session_part")? {
            return Ok(());
        }
        let mut parts = self.database.prepare_cached(
            "SELECT data FROM session_part WHERE session_id = ?1 AND type = 'text' \
             ORDER BY time_created DESC, ordinal DESC LIMIT 1",
        )?;
        let mut parts = parts.query([&session.id])?;
        if let Some(part) = parts.next()? {
            let data: String = part.get(0)?;
            if let Ok(data) = serde_json::from_str::<Value>(&data) {
                tally.count("answers", data["text"].is_string());
                session.replied(text(&data, "/text"));
            }
        }
        Ok(())
    }
}

/// Its times are in milliseconds.
fn spoke(session: &mut Session, time: &Value) {
    if let Some(at) = time.as_i64() {
        session.spoke_at(at / 1000);
    }
}

fn answer(session: &mut Session, data: &Value, project: &Path) {
    for file in blocks(&data["snapshot"]["files"]).filter_map(Value::as_str) {
        session.edited(file, project);
    }
    let content = &data["content"];
    session.replied(&message(content));
    for tool in blocks(content).filter(|block| is_question(block)) {
        // The answers are in the order of the questions, and each can be several.
        let answers = blocks(&tool["state"]["metadata"]["answers"]);
        for (question, answer) in blocks(&tool["state"]["input"]["questions"]).zip(answers) {
            spoke(session, &tool["time"]["completed"]);
            let answer: Vec<_> = blocks(answer).filter_map(Value::as_str).collect();
            session.decided(text(question, "/question"), &answer.join(", "));
        }
    }
    // A tool after the text means that it went on.
    let last = blocks(content)
        .filter(|block| matches!(text(block, "/type"), "text" | "tool"))
        .last();
    if let Some(tool) = last.filter(|block| text(block, "/type") == "tool") {
        let open = !matches!(text(tool, "/state/status"), "completed" | "error");
        let asks = open && is_question(tool);
        session.used_tool(asks);
        if asks {
            let questions = blocks(&tool["state"]["input"]["questions"]);
            let questions: Vec<_> = questions.map(|one| text(one, "/question")).collect();
            session.asking = Some(questions.join("\n")).filter(|all| !all.is_empty());
        }
    }
}

fn is_question(block: &Value) -> bool {
    text(block, "/type") == "tool" && QUESTIONS.contains(&text(block, "/name"))
}

impl Reader for OpenCode {
    fn folders(&mut self, _: &mut Vec<Failure>) -> Vec<(PathBuf, i64)> {
        let folders = self.sessions.iter();
        folders.map(|row| (row.folder.clone(), row.at)).collect()
    }

    fn read(&mut self, wanted: Wanted, problems: &mut Vec<Failure>) -> Vec<Session> {
        let own = |row: &&Row| belongs(&row.folder, wanted.folder, self.home.as_deref());
        self.sessions
            .iter()
            .filter(own)
            .filter_map(|row| {
                let mut tally = Tally::default();
                let read = self
                    .session(row, wanted.folder, wanted.depth, &mut tally)
                    .map_err(|error| Failure::new(&self.path, error));
                problems.extend(tally.check(&self.path).err());
                read.map_err(|failure| problems.push(failure))
                    .ok()?
                    .finish()
            })
            .take(wanted.limit)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conversation, Home, TALK};
    use super::*;
    use serde_json::json;

    const START: i64 = 1_767_348_000_000; // 2026-01-02 10:00

    fn create(store: &Path, talk: &Conversation) -> Connection {
        std::fs::create_dir_all(store.parent().unwrap()).unwrap();
        let database = Connection::open(store).unwrap();
        database
            .execute_batch(
                "pragma journal_mode=wal;
                create table session_v2(id text primary key, parent_id text, directory text,
                    title text, time_created integer, time_updated integer);
                create table session_message(session_id text, type text, seq integer, data text);",
            )
            .unwrap();
        for (id, parent) in [(talk.id, None), ("sub", Some(talk.id))] {
            let row = params![id, parent, talk.folder, talk.title, START, START + 300_000];
            let sql = "insert into session_v2 values(?1, ?2, ?3, ?4, ?5, ?6)";
            database.execute(sql, row).unwrap();
        }
        say(&database, talk, 1, "user", &json!({"text": talk.ask}));
        database
    }

    fn say(database: &Connection, talk: &Conversation, order: u32, kind: &str, data: &Value) {
        let row = params![talk.id, kind, order, data.to_string()];
        let sql = "insert into session_message values(?1, ?2, ?3, ?4)";
        database.execute(sql, row).unwrap();
    }

    pub fn sample(store: &Path, talk: &Conversation) {
        let database = create(store, talk);
        let content = json!([{"type": "tool", "name": "edit", "state": {"status": "completed"}},
            {"type": "text", "text": talk.reply}]);
        let data = json!({"snapshot": {"files": [talk.file]}, "content": content});
        say(&database, talk, 2, "assistant", &data);
    }

    #[test]
    fn a_question_put_with_a_tool_waits_while_opencode_is_running() {
        let home = Home::new();
        // Stays open, as it is while the agent runs.
        let database = create(&home.store(&ADAPTER), &TALK);
        let tool = |status: &str| json!({"content": [{"type": "tool", "name": "question", "state": {"status": status}}]});
        say(&database, &TALK, 2, "assistant", &tool("running"));
        assert!(home.history(TALK.folder).0[0].question);
        say(&database, &TALK, 3, "assistant", &tool("completed"));
        assert!(!home.history(TALK.folder).0[0].question);
    }

    #[test]
    fn answers_to_questions_put_with_a_tool_are_decisions() {
        let home = Home::new();
        let database = create(&home.store(&ADAPTER), &TALK);
        let input = json!({"questions": [{"question": "JSON or SQLite?"}, {"question": "Name?"}]});
        let tool = |state: Value| {
            json!({"time": {"created": START + 60_000}, "content": [{"type": "tool",
                "name": "question", "state": state, "time": {"completed": START + 120_000}}]})
        };
        let open = tool(json!({"status": "running", "input": input}));
        say(&database, &TALK, 2, "assistant", &open);
        let session = home.history(TALK.folder).0.remove(0);
        assert_eq!(session.asking.as_deref(), Some("JSON or SQLite?\nName?"));
        let answers = json!({"answers": [["SQLite", "encrypted"], []]});
        let done = json!({"status": "completed", "input": input, "metadata": answers});
        say(&database, &TALK, 3, "assistant", &tool(done));
        let session = home.history(TALK.folder).0.remove(0);
        assert_eq!(session.decisions.len(), 1);
        assert_eq!(session.decisions[0].answer, "SQLite, encrypted");
        assert_eq!(session.decisions[0].at, START / 1000 + 120);
        assert_eq!(session.at, START / 1000 + 300);
    }

    #[test]
    fn reads_answers_of_older_versions() {
        let home = Home::new();
        let database = create(&home.store(&ADAPTER), &TALK);
        database
            .execute_batch(
                "create table session_part(session_id text, ordinal integer, type text,
                    time_created integer, data text);",
            )
            .unwrap();
        let row = params![TALK.id, json!({"text": "Which blue?"}).to_string()];
        let sql = "insert into session_part values(?1, 0, 'text', 1, ?2)";
        database.execute(sql, row).unwrap();
        let (sessions, _) = home.history(TALK.folder);
        assert_eq!(sessions[0].reply, "Which blue?");
        assert!(sessions[0].question);
    }
}
