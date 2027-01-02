//! Codex: JSONL files by date, whose first record names the folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use codepick_core::session::belongs;
use codepick_core::{Agent, Session};
use serde_json::Value;

use super::records::{self, blocks, entries, head, is_jsonl, is_message, message, seconds, text};
use super::{Adapter, Depth, Failure, Reader, Store, Tally, Wanted, common_signal};

pub static ADAPTER: Adapter = Adapter {
    agent: Agent {
        id: "codex",
        name: "Codex",
        resume: &["resume"],
    },
    variable: "CODEX_HOME",
    below_home: ".codex",
    summarize: Some(&[
        "exec",
        "--ephemeral",
        "--skip-git-repo-check",
        "--ignore-user-config",
        "--ignore-rules",
        "--sandbox",
        "read-only",
        "--color",
        "never",
        "-",
    ]),
    signal: Some(common_signal),
    store: "sessions",
    open: |store| Ok(Box::new(Codex::open(store)?)),
    #[cfg(test)]
    sample: tests::sample,
};

/// Transcripts looked at, newest first.
const LIMIT: usize = 400;
const KINDS: &[&str] = &["response_item"];

/// Tools that put a question to the user.
const QUESTIONS: &[&str] = &["request_user_input"];

struct Codex {
    home: Option<PathBuf>,
    rollouts: Vec<Rollout>,
    titles: HashMap<String, String>,
    /// Found while listing, told with the first answer.
    problem: Option<Failure>,
}

struct Rollout {
    folder: PathBuf,
    id: String,
    version: String,
    path: PathBuf,
    at: i64,
}

impl Codex {
    fn open(store: Store) -> Result<Self, Failure> {
        let mut titles = HashMap::new();
        let names = store.path.with_file_name("session_index.jsonl");
        if names.is_file() {
            // Its records have no type.
            let mut tally = Tally::default();
            records::read(&names, Depth::End, &[""], &mut tally, |record, tally| {
                let (id, name) = (text(record, "/id"), text(record, "/thread_name"));
                tally.count("titles", !id.is_empty());
                titles.insert(id.to_owned(), name.to_owned());
            })
            .and_then(|()| tally.check(&names))
            // Titles are not worth losing the sessions for.
            .unwrap_or_else(|failure| tracing::warn!(?failure, "no titles"));
        }
        let (rollouts, problem) = index(&store.path)?;
        Ok(Self {
            home: store.home,
            rollouts,
            titles,
            problem,
        })
    }
}

/// Year, month and day are folders, and names start with the time: newest first is
/// backwards by name.
fn index(sessions: &Path) -> Result<(Vec<Rollout>, Option<Failure>), Failure> {
    let newest = |folder: &Path| -> Result<Vec<(PathBuf, i64)>, Failure> {
        let mut found = entries(folder)?;
        found.sort_by(|a, b| b.0.cmp(&a.0));
        found.retain(|(path, _)| is_jsonl(path) || path.is_dir());
        Ok(found)
    };
    let mut rollouts = Vec::new();
    // The newest ones, up to the first that was understood. One may be just beginning.
    let mut unknown = Vec::new();
    let mut seen = 0;
    'all: for (year, _) in newest(sessions)? {
        for (month, _) in newest(&year)? {
            for (day, _) in newest(&month)? {
                for (path, at) in newest(&day)? {
                    if seen == LIMIT {
                        break 'all;
                    }
                    seen += 1;
                    let first = head(&path).unwrap_or_default();
                    let folder = text(&first, "/payload/cwd");
                    let id = text(&first, "/payload/id");
                    if folder.is_empty() || id.is_empty() {
                        tracing::debug!(file = %path.display(), "no folder or id");
                        if rollouts.is_empty() {
                            unknown.push(path);
                        }
                        continue;
                    }
                    // Agents started by agents are not conversations with the user.
                    if matches!(text(&first, "/payload/thread_source"), "" | "user") {
                        rollouts.push(Rollout {
                            folder: folder.into(),
                            id: id.to_owned(),
                            version: text(&first, "/payload/cli_version").to_owned(),
                            path,
                            at,
                        });
                    }
                }
            }
        }
    }
    let problem = unknown
        .first()
        .filter(|_| unknown.len() >= 3 || rollouts.is_empty())
        .map(|path| {
            let reason = format!("unknown format of: {} newest transcripts", unknown.len());
            Failure::new(path, reason)
        });
    Ok((rollouts, problem))
}

impl Reader for Codex {
    fn folders(&mut self, problems: &mut Vec<Failure>) -> Vec<(PathBuf, i64)> {
        problems.extend(self.problem.take());
        let folders = self.rollouts.iter();
        folders.map(|r| (r.folder.clone(), r.at)).collect()
    }

    fn read(&mut self, wanted: Wanted, problems: &mut Vec<Failure>) -> Vec<Session> {
        problems.extend(self.problem.take());
        let own =
            |rollout: &&Rollout| belongs(&rollout.folder, wanted.folder, self.home.as_deref());
        self.rollouts
            .iter()
            .filter(own)
            .filter_map(|rollout| {
                let mut session = Session::new(&ADAPTER.agent, &rollout.id, rollout.at);
                session.title = self.titles.get(&rollout.id).cloned().unwrap_or_default();
                let mut tally = Tally::default();
                tally.written_by(&rollout.version);
                let path = &rollout.path;
                let mut calls = HashMap::new();
                let read = records::read(path, wanted.depth, KINDS, &mut tally, |record, tally| {
                    exchange(&mut session, record, wanted.folder, &mut calls, tally);
                });
                problems.extend(read.and_then(|()| tally.check(path)).err());
                session.finish()
            })
            .take(wanted.limit)
            .collect()
    }
}

/// `calls` holds what was asked with a tool, by the id of the call.
fn exchange(
    session: &mut Session,
    record: &Value,
    project: &Path,
    calls: &mut HashMap<String, Value>,
    tally: &mut Tally,
) {
    match text(record, "/payload/type") {
        "message" => {
            let content = &record["payload"]["content"];
            let by_user = match text(record, "/payload/role") {
                "user" => true,
                "assistant" => false,
                _ => return,
            };
            let part = if by_user { "requests" } else { "answers" };
            tally.count(part, is_message(content, &["input_image"]));
            if let Some(at) = seconds(text(record, "/timestamp")) {
                session.spoke_at(at);
            }
            if by_user {
                session.asked(&message(content));
            } else {
                session.replied(&message(content));
            }
        }
        "custom_tool_call" | "function_call" => {
            let asks = QUESTIONS.contains(&text(record, "/payload/name"));
            session.used_tool(asks);
            if asks {
                let call = text(record, "/payload/arguments");
                let call: Value = serde_json::from_str(call).unwrap_or_default();
                let questions = blocks(&call["questions"]).map(|one| text(one, "/question"));
                let questions = questions.collect::<Vec<_>>().join("\n");
                session.asking = Some(questions).filter(|all| !all.is_empty());
                calls.insert(text(record, "/payload/call_id").to_owned(), call);
            }
            for input in ["/payload/input", "/payload/arguments"] {
                for file in patched(text(record, input)) {
                    session.edited(file, project);
                }
            }
        }
        "custom_tool_call_output" | "function_call_output" => {
            if let Some(at) = seconds(text(record, "/timestamp")) {
                session.spoke_at(at);
            }
            session.tool_finished();
            if let Some(call) = calls.remove(text(record, "/payload/call_id")) {
                answered(session, &call, text(record, "/payload/output"));
            }
        }
        _ => {}
    }
}

/// The answers come by the id of the question. Secret ones are none of our business.
fn answered(session: &mut Session, call: &Value, output: &str) {
    let output: Value = serde_json::from_str(output).unwrap_or_default();
    for question in blocks(&call["questions"]).filter(|one| one["isSecret"] != true) {
        let answers = &output["answers"][text(question, "/id")]["answers"];
        let answers: Vec<_> = blocks(answers).filter_map(Value::as_str).collect();
        session.decided(text(question, "/question"), &answers.join(", "));
    }
}

/// File names from an `apply_patch` call. The patch may itself be quoted inside a script.
fn patched(input: &str) -> impl Iterator<Item = &str> {
    ["*** Update File: ", "*** Add File: ", "*** Delete File: "]
        .into_iter()
        .flat_map(move |mark| input.split(mark).skip(1))
        .filter_map(|rest| rest.split(['\n', '\\', '"', '`']).next())
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conversation, Home, TALK, stamp, write_lines};
    use super::*;
    use serde_json::json;

    fn item(minute: u32, payload: Value) -> Value {
        json!({"type": "response_item", "timestamp": stamp(minute), "payload": payload})
    }

    fn said(minute: u32, role: &str, kind: &str, text: &str) -> Value {
        let content = json!([{"type": kind, "text": text}]);
        item(
            minute,
            json!({"type": "message", "role": role, "content": content}),
        )
    }

    /// The real first record is longer than 20 KB.
    fn meta(id: &str, folder: &str, source: &str) -> Value {
        json!({"type": "session_meta", "payload": {"base_instructions": "x".repeat(30_000),
            "id": id, "cwd": folder, "thread_source": source, "cli_version": "0.90.0"}})
    }

    pub fn sample(store: &Path, talk: &Conversation) {
        let patch = format!("*** Begin Patch\n*** Add File: {}\n+x", talk.file);
        write_lines(
            &store.join(format!("2026/01/02/rollout-{}.jsonl", talk.id)),
            &[
                meta(talk.id, talk.folder, "user"),
                said(
                    0,
                    "user",
                    "input_text",
                    "<environment_context>x</environment_context>",
                ),
                said(0, "user", "input_text", talk.ask),
                item(
                    1,
                    json!({"type": "custom_tool_call", "name": "exec", "input": patch}),
                ),
                item(
                    2,
                    json!({"type": "custom_tool_call_output", "output": "ok"}),
                ),
                said(5, "assistant", "output_text", talk.reply),
            ],
        );
        let name = json!({"id": talk.id, "thread_name": talk.title});
        write_lines(&store.with_file_name("session_index.jsonl"), &[name]);
    }

    #[test]
    fn agents_started_by_agents_are_left_out() {
        let home = Home::new();
        let records = [
            meta("sub", "/work/atlas", "subagent"),
            said(0, "user", "input_text", "not by the user"),
        ];
        write_lines(
            &home.store(&ADAPTER).join("2026/01/02/rollout-b.jsonl"),
            &records,
        );
        assert_eq!(home.history("/work/atlas"), (vec![], vec![]));
    }

    #[test]
    fn answers_to_questions_put_with_a_tool_are_decisions() {
        let questions = json!({"questions": [
            {"id": "store", "header": "Store", "question": "JSON or SQLite?"},
            {"id": "key", "header": "Key", "question": "Which password?", "isSecret": true}]});
        let call = json!({"type": "function_call", "name": "request_user_input", "call_id": "c",
            "arguments": questions.to_string()});
        let answers = json!({"answers": {"store": {"answers": ["SQLite", "encrypted"]},
            "key": {"answers": ["hunter2"]}}});
        let output = json!({"type": "function_call_output", "call_id": "c",
            "output": answers.to_string()});
        let mut records = vec![
            meta("one", TALK.folder, "user"),
            said(0, "user", "input_text", "Store it"),
            item(1, call),
        ];
        let home = Home::new();
        let file = home.store(&ADAPTER).join("2026/01/02/rollout-a.jsonl");
        write_lines(&file, &records);
        let asking = home.history(TALK.folder).0.remove(0).asking;
        assert_eq!(asking.as_deref(), Some("JSON or SQLite?\nWhich password?"));
        records.push(item(2, output));
        write_lines(&file, &records);
        let session = home.history(TALK.folder).0.remove(0);
        assert_eq!(session.asking, None);
        assert_eq!(session.decisions.len(), 1);
        assert_eq!(session.decisions[0].question, "JSON or SQLite?");
        assert_eq!(session.decisions[0].answer, "SQLite, encrypted");
    }

    #[test]
    fn a_new_format_is_noticed_even_if_old_files_can_be_read() {
        let home = Home::new();
        let store = home.store(&ADAPTER);
        sample(&store, &TALK);
        for day in 3..6 {
            let file = store.join(format!("2026/01/{day:02}/rollout-new.jsonl"));
            write_lines(&file, &[json!({"kind": "header", "where": TALK.folder})]);
        }
        let (sessions, problems) = home.history(TALK.folder);
        assert_eq!((sessions.len(), problems.len()), (1, 1));
        assert!(problems[0].to_string().contains("3 newest"));
    }

    #[test]
    fn finds_patched_files_however_they_are_quoted() {
        let plain = "*** Begin Patch\n*** Update File: src/a b.c\n@@\n*** Add File: new.md\n+x";
        assert_eq!(patched(plain).collect::<Vec<_>>(), ["src/a b.c", "new.md"]);
        let quoted = r#"run("*** Begin Patch\n*** Delete File: old.c\n")"#;
        assert_eq!(patched(quoted).collect::<Vec<_>>(), ["old.c"]);
        assert_eq!(patched("nothing").count(), 0);
    }
}
