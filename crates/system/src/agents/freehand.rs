//! Freehand: a folder for each session, with `session.json` that names the project and a
//! journal of what happened.
//!
//! It changes files only through its shell, so which ones is not known. It never asks for
//! permission either.

use std::cmp::Reverse;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use codepick_core::session::belongs;
use codepick_core::{Agent, Session};
use serde_json::Value;

use super::records::{self, blocks, entries, text};
use super::{Adapter, Failure, Reader, Store, Tally, Wanted};

pub static ADAPTER: Adapter = Adapter {
    agent: Agent {
        id: "freehand",
        name: "Freehand",
        resume: &["--resume"],
    },
    variable: "FREEHAND_HOME",
    below_home: ".freehand",
    // It cannot do without its shell.
    summarize: None,
    signal: None,
    store: "sessions",
    open: |store| Ok(Box::new(Freehand::open(store)?)),
    #[cfg(test)]
    sample: tests::sample,
};

/// The tool that puts questions to the user.
const QUESTION: &str = "request_user_input";

struct Freehand {
    home: Option<PathBuf>,
    /// Newest first.
    runs: Vec<Run>,
    /// Found while listing, told with the first answer.
    problems: Vec<Failure>,
}

struct Run {
    id: String,
    folder: PathBuf,
    title: String,
    journal: PathBuf,
    at: i64,
}

impl Freehand {
    fn open(store: Store) -> Result<Self, Failure> {
        // Where it works without a project.
        let nowhere = store.path.with_file_name("workspaces");
        let (mut runs, mut problems) = (Vec::new(), Vec::new());
        for (folder, _) in entries(&store.path)? {
            let journal = folder.join("log").join("journal.jsonl");
            // Without a journal nothing was said yet.
            let changed = journal.metadata().and_then(|data| data.modified());
            let Ok(changed) = changed else { continue };
            let about = folder.join("session.json");
            let read = fs::read(&about).map_err(|error| Failure::new(&about, error));
            let read = read.and_then(|json| {
                serde_json::from_slice::<Value>(&json).map_err(|error| Failure::new(&about, error))
            });
            let data = match read {
                Ok(data) => data,
                Err(failure) => {
                    problems.push(failure);
                    continue;
                }
            };
            let (id, cwd) = (text(&data, "/id"), text(&data, "/cwd"));
            if id.is_empty() || cwd.is_empty() {
                problems.push(Failure::new(&about, "unknown format of: session"));
            } else if !Path::new(cwd).starts_with(&nowhere) {
                let at = changed.duration_since(UNIX_EPOCH);
                runs.push(Run {
                    id: id.to_owned(),
                    folder: cwd.into(),
                    title: text(&data, "/title").to_owned(),
                    journal,
                    at: at.map_or(0, |at| at.as_secs() as i64),
                });
            }
        }
        runs.sort_by_key(|run| Reverse(run.at));
        Ok(Self {
            home: store.home,
            runs,
            problems,
        })
    }
}

impl Reader for Freehand {
    fn folders(&mut self, problems: &mut Vec<Failure>) -> Vec<(PathBuf, i64)> {
        problems.append(&mut self.problems);
        let folders = self.runs.iter();
        folders.map(|run| (run.folder.clone(), run.at)).collect()
    }

    fn read(&mut self, wanted: Wanted, problems: &mut Vec<Failure>) -> Vec<Session> {
        problems.append(&mut self.problems);
        let own = |run: &&Run| belongs(&run.folder, wanted.folder, self.home.as_deref());
        self.runs
            .iter()
            .filter(own)
            .filter_map(|run| {
                let mut tally = Tally::default();
                let mut events = Vec::new();
                // Its records have a kind, but no type.
                let read = records::read(
                    &run.journal,
                    wanted.depth,
                    &[""],
                    &mut tally,
                    |event, tally| collect(&mut events, event, tally),
                );
                problems.extend(read.and_then(|()| tally.check(&run.journal)).err());
                let mut session = Session::new(&ADAPTER.agent, &run.id, run.at);
                session.title.clone_from(&run.title);
                tell(&mut session, &events);
                session.finish()
            })
            .take(wanted.limit)
            .collect()
    }
}

/// Keeps what belongs to the conversation. The user can go back in it, and what was said
/// after that point does not count any more. If the beginning was not read, too little is
/// taken back, never too much.
fn collect(events: &mut Vec<Value>, event: &Value, tally: &mut Tally) {
    match text(event, "/kind") {
        kind @ ("user" | "assistant") => {
            let part = if kind == "user" {
                "requests"
            } else {
                "answers"
            };
            tally.count(part, event["text"].is_string());
            events.push(event.clone());
        }
        "tool_call" | "tool_result" => events.push(event.clone()),
        "rewind" => {
            let kept = event["users"].as_u64().unwrap_or(0) as usize;
            let mut turns = events.iter().enumerate().filter(|(_, event)| {
                text(event, "/kind") == "user"
                    && event["queued"] != true
                    && event["context_only"] != true
            });
            if let Some((at, _)) = turns.nth(kept) {
                events.truncate(at);
            }
        }
        _ => {}
    }
}

fn tell(session: &mut Session, events: &[Value]) {
    // Everything asked so far, as the answers may come later, in a message.
    let mut asked: Vec<String> = Vec::new();
    for event in events {
        if let Some(at) = event["ts"].as_f64() {
            session.spoke_at(at as i64);
        }
        let said = text(event, "/text");
        match text(event, "/kind") {
            "user" if event["context_only"] == true => {}
            "user" => {
                let answers = late_answers(said, &asked);
                if answers.is_empty() {
                    session.asked(without_context(said));
                }
                for (question, answer) in answers {
                    session.decided(question, &answer);
                }
            }
            "assistant" => session.replied(said),
            "tool_call" => {
                let asks = text(event, "/tool") == QUESTION;
                session.used_tool(asks);
                if asks {
                    let call: Value =
                        serde_json::from_str(text(event, "/args")).unwrap_or_default();
                    let titles = blocks(&call["questions"]).map(|one| text(one, "/title"));
                    let titles: Vec<_> = titles.map(str::to_owned).collect();
                    session.asking = Some(titles.join("\n")).filter(|all| !all.is_empty());
                    asked.extend(titles);
                }
            }
            _ => {
                session.tool_finished();
                if text(event, "/tool") == QUESTION {
                    let result: Value =
                        serde_json::from_str(text(event, "/result")).unwrap_or_default();
                    for one in blocks(&result["answers"]) {
                        session.decided(text(one, "/question"), text(one, "/answer"));
                    }
                }
            }
        }
    }
}

/// It puts what it knows about the project before the first request.
fn without_context(said: &str) -> &str {
    if !said.starts_with("<context>") {
        return said;
    }
    said.split_once("</context>").map_or("", |(_, rest)| rest)
}

/// Answers to questions it did not wait for come as a message: `Reply to <id>:`, and then
/// each question on a line of its own with the answer below.
fn late_answers<'a>(said: &'a str, asked: &[String]) -> Vec<(&'a str, String)> {
    let mut answers: Vec<(&str, String)> = Vec::new();
    let mut lines = said.lines();
    let first = lines.next().unwrap_or_default();
    if !first.starts_with("Reply to ") || !first.ends_with(':') {
        return answers;
    }
    for line in lines {
        if asked.iter().any(|question| question == line) {
            answers.push((line, String::new()));
        } else if let Some((_, answer)) = answers.last_mut() {
            answer.push_str(line);
            answer.push('\n');
        }
    }
    answers
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conversation, Home, TALK, write_lines};
    use super::*;
    use serde_json::json;

    const START: f64 = 1_767_348_000.5; // 2026-01-02 10:00

    fn event(minute: u32, kind: &str, mut fields: Value) -> Value {
        fields["ts"] = json!(START + f64::from(minute) * 60.);
        fields["kind"] = json!(kind);
        fields
    }

    fn said(minute: u32, kind: &str, text: &str) -> Value {
        event(minute, kind, json!({"text": text}))
    }

    fn asks(minute: u32, wait: bool, titles: &[&str]) -> Value {
        let questions: Vec<_> = titles.iter().map(|title| json!({"title": title})).collect();
        let args = json!({"questions": questions, "wait": wait}).to_string();
        event(minute, "tool_call", json!({"tool": QUESTION, "args": args}))
    }

    fn result(minute: u32, result: &Value) -> Value {
        let fields = json!({"tool": QUESTION, "result": result.to_string()});
        event(minute, "tool_result", fields)
    }

    fn write(store: &Path, talk: &Conversation, events: &[Value]) {
        let folder = store.join(talk.id);
        write_lines(&folder.join("log/journal.jsonl"), events);
        let about = json!({"id": talk.id, "cwd": talk.folder, "title": talk.title});
        fs::write(folder.join("session.json"), about.to_string()).unwrap();
    }

    pub fn sample(store: &Path, talk: &Conversation) {
        let ask = format!("<context>\nAGENTS.md\n</context>\n\n{}", talk.ask);
        let call = json!({"tool": "bash", "args": "{\"command\": \"ls\"}"});
        let events = [
            said(0, "user", &ask),
            event(1, "reasoning", json!({"text": "hm"})),
            event(1, "tool_call", call),
            event(2, "tool_result", json!({"tool": "bash", "exit_code": 0})),
            said(5, "assistant", talk.reply),
        ];
        write(store, talk, &events);
    }

    fn read(events: &[Value]) -> Session {
        let home = Home::new();
        write(&home.store(&ADAPTER), &TALK, events);
        let (mut sessions, problems) = home.history(TALK.folder);
        assert_eq!(problems, []);
        sessions.remove(0)
    }

    fn made(session: &Session) -> Vec<(&str, &str)> {
        let made = session.decisions.iter();
        made.map(|d| (&*d.question, &*d.answer)).collect()
    }

    #[test]
    fn a_question_put_with_the_tool_waits_until_it_is_answered() {
        let mut events = vec![said(0, "user", "Store it"), asks(1, true, &["Which one?"])];
        let session = read(&events);
        assert!(session.question);
        assert_eq!(session.asking.as_deref(), Some("Which one?"));
        let answers = json!({"status": "answered",
            "answers": [{"question": "Which one?", "answer": "SQLite"}]});
        events.push(result(2, &answers));
        let session = read(&events);
        assert!(!session.question);
        assert_eq!(made(&session), [("Which one?", "SQLite")]);
        assert_eq!(session.decisions[0].at, START as i64 + 120);
    }

    #[test]
    fn a_late_answer_is_a_decision_and_no_request() {
        let pending = json!({"status": "pending", "request_id": "ab12"});
        let reply = "Reply to ab12:\nWhich one?\nSQLite,\nencrypted\nWhich name?\nlog";
        let session = read(&[
            said(0, "user", "Store it"),
            asks(1, false, &["Which one?", "Which name?"]),
            result(1, &pending),
            said(2, "user", reply),
            said(3, "user", "Reply to them: we are late"),
        ]);
        assert_eq!(
            made(&session),
            [("Which one?", "SQLite,\nencrypted"), ("Which name?", "log")]
        );
        assert_eq!(session.asks, ["Store it", "Reply to them: we are late"]);
    }

    #[test]
    fn what_the_user_took_back_does_not_count() {
        let session = read(&[
            said(0, "user", "Store it"),
            said(1, "assistant", "JSON or SQLite?"),
            said(2, "user", "JSON"),
            event(3, "rewind", json!({"users": 1})),
            said(4, "user", "SQLite"),
        ]);
        assert_eq!(made(&session), [("JSON or SQLite?", "SQLite")]);
        assert_eq!(session.asks, ["Store it", "SQLite"]);
    }

    #[test]
    fn work_without_a_project_is_left_out() {
        let home = Home::new();
        let store = home.store(&ADAPTER);
        write(&store, &TALK, &[said(0, "user", "Hello")]);
        let cwd = store.with_file_name("workspaces").join("one");
        let about = json!({"id": TALK.id, "cwd": cwd}).to_string();
        fs::write(store.join(TALK.id).join("session.json"), about).unwrap();
        assert_eq!(home.transcripts().folders(), (vec![], vec![]));
    }
}
