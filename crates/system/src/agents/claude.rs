//! Claude Code: one folder per project, one JSONL file per session.

use std::cmp::Reverse;
use std::path::{Path, PathBuf};

use codepick_core::{Agent, Session};
use serde_json::Value;

use super::records::{self, blocks, entries, is_jsonl, is_message, message, seconds, text};
use super::{Adapter, Depth, Failure, Reader, Tally, Wanted, common_signal};

pub static ADAPTER: Adapter = Adapter {
    agent: Agent {
        id: "claude",
        name: "Claude Code",
        resume: &["--resume"],
    },
    variable: "CLAUDE_CONFIG_DIR",
    below_home: ".claude",
    summarize: Some(&[
        "-p",
        "--model",
        "haiku",
        "--safe-mode",
        "--tools",
        "",
        "--strict-mcp-config",
        "--no-session-persistence",
        "--output-format",
        "text",
    ]),
    signal: Some(common_signal),
    store: "projects",
    open: |store| {
        Ok(Box::new(Claude {
            projects: store.path,
        }))
    },
    #[cfg(test)]
    sample: tests::sample,
};

struct Claude {
    projects: PathBuf,
}

/// Records that are read, of about twenty types.
const KINDS: &[&str] = &[
    "user",
    "assistant",
    "ai-title",
    "custom-title",
    "last-prompt",
    "call-started",
];
/// Tools that put a question to the user.
const QUESTIONS: &[&str] = &["AskUserQuestion", "ExitPlanMode"];
/// Blocks of a message without text for the user.
const SILENT: &[&str] = &[
    "tool_use",
    "tool_result",
    "thinking",
    "redacted_thinking",
    "image",
    "document",
];

/// Newest first.
fn transcripts(folder: &Path, problems: &mut Vec<Failure>) -> Vec<(PathBuf, i64)> {
    let mut files = entries(folder).unwrap_or_else(|failure| {
        problems.push(failure);
        Vec::new()
    });
    files.retain(|(path, _)| is_jsonl(path));
    files.sort_by_key(|(_, at)| Reverse(*at));
    files
}

impl Reader for Claude {
    /// The names of its folders are ambiguous, so the transcripts tell.
    fn folders(&mut self, problems: &mut Vec<Failure>) -> Vec<(PathBuf, i64)> {
        let stores = entries(&self.projects).unwrap_or_else(|failure| {
            problems.push(failure);
            Vec::new()
        });
        let mut folders = Vec::new();
        let mut silent = None;
        for (store, _) in stores.into_iter().filter(|(path, _)| path.is_dir()) {
            let files = transcripts(&store, problems);
            let Some(&(ref newest, at)) = files.first() else {
                continue;
            };
            // The newest may be just beginning.
            let mut files = files.iter().take(3);
            match files.find_map(|(path, _)| records::first(path, "/cwd")) {
                Some(folder) => folders.push((folder.into(), at)),
                None => silent = Some(newest.clone()),
            }
        }
        if let Some(path) = silent.filter(|_| folders.is_empty()) {
            problems.push(Failure::new(&path, "unknown format of: folders"));
        }
        folders
    }

    fn read(&mut self, wanted: Wanted, problems: &mut Vec<Failure>) -> Vec<Session> {
        let store = self.projects.join(slug(wanted.folder));
        if !store.is_dir() {
            return Vec::new();
        }
        let files = transcripts(&store, problems);
        files
            .into_iter()
            .filter_map(|(path, at)| session(&path, at, wanted.folder, wanted.depth, problems))
            .take(wanted.limit)
            .collect()
    }
}

fn session(
    path: &Path,
    at: i64,
    project: &Path,
    depth: Depth,
    problems: &mut Vec<Failure>,
) -> Option<Session> {
    let id = path.file_stem().unwrap_or_default().to_string_lossy();
    let mut session = Session::new(&ADAPTER.agent, id, at);
    let mut last_prompt = String::new();
    // Different folders can have the same slug.
    let mut foreign = false;
    let mut tally = Tally::default();
    let read = records::read(path, depth, KINDS, &mut tally, |record, tally| {
        match text(record, "/type") {
            "ai-title" => session.title = text(record, "/aiTitle").to_owned(),
            "custom-title" => session.title = text(record, "/customTitle").to_owned(),
            // The user allowed it, if that was needed. Its result can take long.
            "call-started" => {
                if let Some(at) = seconds(text(record, "/timestamp")) {
                    session.spoke_at(at);
                }
            }
            "last-prompt" => last_prompt = text(record, "/lastPrompt").to_owned(),
            _ => {
                let folder = text(record, "/cwd");
                if folder.is_empty() || Path::new(folder).starts_with(project) {
                    exchange(&mut session, record, project, tally);
                } else {
                    foreign = true;
                }
            }
        }
    });
    if foreign {
        return None;
    }
    problems.extend(read.and_then(|()| tally.check(path)).err());
    if session.asks.is_empty() {
        // The request lies before the part that was read.
        let question = session.question;
        session.asked(&last_prompt);
        session.question = question;
    }
    session.finish()
}

fn exchange(session: &mut Session, record: &Value, project: &Path, tally: &mut Tally) {
    let is = |key: &str| record.get(key).and_then(Value::as_bool).unwrap_or(false);
    if is("isSidechain") || is("isMeta") || is("isCompactSummary") {
        return;
    }
    let content = &record["message"]["content"];
    let by_user = text(record, "/type") == "user";
    let part = if by_user { "requests" } else { "answers" };
    tally.count(part, is_message(content, SILENT));
    tally.written_by(text(record, "/version"));
    if let Some(at) = seconds(text(record, "/timestamp")) {
        session.spoke_at(at);
    }
    if by_user {
        if blocks(content).any(|block| text(block, "/type") == "tool_result") {
            session.tool_finished();
            // The answers to `AskUserQuestion`, by question.
            let answers = record["toolUseResult"]["answers"].as_object();
            for (question, answer) in answers.into_iter().flatten() {
                session.decided(question, answer.as_str().unwrap_or_default());
            }
        }
        // Other agents and finished background tasks also write here.
        if matches!(text(record, "/origin/kind"), "" | "human") {
            session.asked(&message(content));
        }
        return;
    }
    session.replied(&message(content));
    for block in blocks(content).filter(|block| text(block, "/type") == "tool_use") {
        let tool = text(block, "/name");
        session.used_tool(QUESTIONS.contains(&tool));
        let questions = blocks(&block["input"]["questions"]).map(|asked| text(asked, "/question"));
        let questions = questions.collect::<Vec<_>>().join("\n");
        if tool == "AskUserQuestion" && !questions.is_empty() {
            session.asking = Some(questions);
        }
        match tool {
            "Edit" | "Write" | "MultiEdit" => {
                session.edited(text(block, "/input/file_path"), project);
            }
            "NotebookEdit" => session.edited(text(block, "/input/notebook_path"), project),
            _ => {}
        }
    }
}

/// The folder name Claude Code derives from a working directory.
fn slug(folder: &Path) -> String {
    folder
        .to_string_lossy()
        .encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(byte) if byte.is_ascii_alphanumeric() => char::from(byte),
            _ => '-',
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::tests::{Conversation, Home, stamp, write_lines};
    use super::*;
    use serde_json::json;

    fn record(kind: &str, minute: u32, content: Value) -> Value {
        json!({"type": kind, "cwd": "/work/atlas", "version": "2.1.0", "timestamp": stamp(minute),
            "message": {"role": kind, "content": content}})
    }

    pub fn sample(store: &Path, talk: &Conversation) {
        let mut records = vec![
            record("user", 0, json!(talk.ask)),
            record(
                "assistant",
                1,
                json!([{"type": "tool_use", "name": "Write",
                "input": {"file_path": format!("{}/{}", talk.folder, talk.file)}}]),
            ),
            record("user", 2, json!([{"type": "tool_result", "content": "ok"}])),
            json!({"type": "ai-title", "aiTitle": talk.title}),
            json!({"type": "something-new", "x": 1}),
            record(
                "assistant",
                5,
                json!([{"type": "text", "text": talk.reply}]),
            ),
        ];
        for record in &mut records {
            record["cwd"] = json!(talk.folder);
        }
        let name = format!("{}/{}.jsonl", slug(Path::new(talk.folder)), talk.id);
        write_lines(&store.join(name), &records);
    }

    fn read(records: &[Value]) -> (Vec<Session>, Vec<codepick_core::Error>) {
        let home = Home::new();
        write_lines(&home.store(&ADAPTER).join("-work-atlas/one.jsonl"), records);
        home.history("/work/atlas")
    }

    #[test]
    fn only_what_the_user_wrote_is_a_request() {
        let mut peer = record("user", 1, json!("from another agent"));
        peer["origin"] = json!({"kind": "peer"});
        let mut meta = record("user", 2, json!("put in by the program"));
        meta["isMeta"] = json!(true);
        let (sessions, _) = read(&[record("user", 0, json!("Build search")), peer, meta]);
        assert_eq!(sessions[0].asks, ["Build search"]);
    }

    #[test]
    fn a_question_put_with_a_tool_waits_until_it_is_answered() {
        let ask = json!([{"type": "tool_use", "name": "AskUserQuestion", "input": {}}]);
        let mut records = vec![
            record("user", 0, json!("Plan it")),
            record(
                "assistant",
                1,
                json!([{"type": "text", "text": "One thing first."}]),
            ),
            record("assistant", 1, ask),
        ];
        assert!(read(&records).0[0].question);
        records.push(record(
            "user",
            2,
            json!([{"type": "tool_result", "content": "A"}]),
        ));
        assert!(!read(&records).0[0].question);
    }

    #[test]
    fn answers_to_questions_put_with_a_tool_are_decisions() {
        let questions = json!({"questions": [{"question": "JSON or SQLite?"}]});
        let ask = json!([{"type": "tool_use", "name": "AskUserQuestion", "input": questions}]);
        let mut records = vec![
            record("user", 0, json!("Store it")),
            record("assistant", 1, ask),
        ];
        let asking = read(&records).0.remove(0).asking;
        assert_eq!(asking.as_deref(), Some("JSON or SQLite?"));
        let content = json!([{"type": "tool_result", "content": "answered"}]);
        let mut answer = record("user", 2, content);
        answer["toolUseResult"] = json!({"answers": {"JSON or SQLite?": "SQLite"}});
        records.push(answer);
        let session = read(&records).0.remove(0);
        assert_eq!(session.asking, None);
        assert_eq!(session.decisions[0].question, "JSON or SQLite?");
        assert_eq!(session.decisions[0].answer, "SQLite");
    }

    #[test]
    fn another_folder_with_the_same_slug_is_left_out() {
        let mut foreign = record("user", 0, json!("foreign"));
        foreign["cwd"] = json!("/work-atlas");
        assert_eq!(read(&[foreign]), (vec![], vec![]));
    }

    /// The requests are still fine, so the session is shown, but not in silence.
    #[test]
    fn a_new_form_of_the_answers_alone_is_noticed() {
        let mut records = vec![record("user", 0, json!("Build search"))];
        let new = record("assistant", 1, json!([{"type": "prose", "value": "Done."}]));
        records.extend(vec![new; 10]);
        let (sessions, problems) = read(&records);
        assert_eq!(sessions[0].asks, ["Build search"]);
        let problem = problems[0].to_string();
        assert!(
            problem.contains("unknown format of: answers (agent version 2.1.0)"),
            "{problem}"
        );
    }

    #[test]
    fn a_line_that_is_being_written_is_skipped() {
        let home = Home::new();
        let file = home.store(&ADAPTER).join("-work-atlas/one.jsonl");
        write_lines(&file, &[record("user", 0, json!("Build"))]);
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, text + "{\"type\":\"assis").unwrap();
        assert_eq!(home.history("/work/atlas").0[0].asks, ["Build"]);
    }

    #[test]
    fn slugs_are_those_of_claude_code() {
        assert_eq!(slug(Path::new("/home/a.b/Größe")), "-home-a-b-Gr--e");
    }
}
