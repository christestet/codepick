//! Files with one JSON object per line.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Deserialize;
use serde_json::Value;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{Depth, Failure};

const END: u64 = 768 * 1024;
/// Bounds a complete read.
const WHOLE: u64 = 64 * 1024 * 1024;
/// A part of a conversation that occurs this often must contain something a reader knows.
const ENOUGH: usize = 10;

/// What a reader understood of one transcript, by part of the conversation.
#[derive(Default)]
pub struct Tally {
    /// For each part: understood and not.
    parts: BTreeMap<&'static str, (usize, usize)>,
    /// Of the agent, when it wrote this.
    version: Option<String>,
}

impl Tally {
    pub fn count(&mut self, part: &'static str, understood: bool) {
        let (known, unknown) = self.parts.entry(part).or_default();
        *(if understood { known } else { unknown }) += 1;
    }

    pub fn written_by(&mut self, version: &str) {
        self.version = Some(version.to_owned());
    }

    /// Fails if the format seems to have changed.
    pub fn check(self, path: &Path) -> Result<(), Failure> {
        let version = self.version.as_deref().unwrap_or("unknown");
        tracing::debug!(file = %path.display(), version, parts = ?self.parts, "transcript");
        let lost: Vec<_> = self
            .parts
            .iter()
            .filter(|(_, (known, unknown))| *known == 0 && *unknown >= ENOUGH)
            .map(|(part, _)| *part)
            .collect();
        if lost.is_empty() {
            return Ok(());
        }
        let lost = lost.join(", ");
        let reason = format!("unknown format of: {lost} (agent version {version})");
        Err(Failure::new(path, reason))
    }
}

#[derive(Deserialize)]
struct Kind<'a> {
    #[serde(rename = "type", borrow, default)]
    kind: Cow<'a, str>,
}

/// Calls `take` for every record whose type is in `kinds`. The other types are skipped
/// without reading them, as most of a transcript is output of tools.
pub fn read(
    path: &Path,
    depth: Depth,
    kinds: &[&str],
    tally: &mut Tally,
    mut take: impl FnMut(&Value, &mut Tally),
) -> Result<(), Failure> {
    let failed = |error: io::Error| Failure::new(path, error);
    let mut lines = open_end(path, depth).map_err(failed)?;
    // One at a time, as transcripts can be longer than all else in memory.
    let mut line = Vec::new();
    loop {
        line.clear();
        if lines.read_until(b'\n', &mut line).map_err(failed)? == 0 {
            return Ok(());
        }
        if line.trim_ascii().is_empty() {
            continue;
        }
        let Ok(Kind { kind }) = serde_json::from_slice(&line) else {
            // The agent may be writing the last one just now.
            if line.ends_with(b"\n") {
                tally.count("lines", false);
            }
            continue;
        };
        tally.count("lines", true);
        if kinds.contains(&&*kind)
            && let Ok(record) = serde_json::from_slice(&line)
        {
            take(&record, tally);
        }
    }
}

/// Begins with a complete line.
fn open_end(path: &Path, depth: Depth) -> io::Result<impl BufRead + use<>> {
    let limit = match depth {
        Depth::End => END,
        Depth::Whole => WHOLE,
    };
    let mut file = File::open(path)?;
    let start = file.metadata()?.len().saturating_sub(limit);
    file.seek(SeekFrom::Start(start))?;
    let mut lines = BufReader::with_capacity(64 * 1024, file.take(limit));
    if start > 0 {
        // The rest of a line that began before.
        lines.skip_until(b'\n')?;
    }
    Ok(lines)
}

/// The first record, where an agent describes the session.
pub fn head(path: &Path) -> io::Result<Value> {
    const LIMIT: u64 = 1024 * 1024;
    let mut line = Vec::new();
    BufReader::new(File::open(path)?.take(LIMIT)).read_until(b'\n', &mut line)?;
    Ok(serde_json::from_slice(&line)?)
}

/// The first text at this path of keys, near the beginning of a transcript.
pub fn first(path: &Path, pointer: &str) -> Option<String> {
    const LIMIT: u64 = 1024 * 1024;
    let lines = BufReader::new(File::open(path).ok()?.take(LIMIT)).split(b'\n');
    lines.map_while(Result::ok).find_map(|line| {
        let record: Value = serde_json::from_slice(&line).ok()?;
        Some(text(&record, pointer).to_owned()).filter(|text| !text.is_empty())
    })
}

/// Text at a path of keys, empty if there is none.
pub fn text<'a>(value: &'a Value, pointer: &str) -> &'a str {
    value.pointer(pointer).and_then(Value::as_str).unwrap_or("")
}

/// The text blocks of a message, whichever agent wrote it.
pub fn message(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    blocks(content)
        .filter(|block| matches!(text(block, "/type"), "text" | "input_text" | "output_text"))
        .map(|block| text(block, "/text"))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn blocks(content: &Value) -> impl Iterator<Item = &Value> {
    content.as_array().into_iter().flatten()
}

pub fn seconds(stamp: &str) -> Option<i64> {
    let time = OffsetDateTime::parse(stamp, &Rfc3339).ok()?;
    Some(time.unix_timestamp())
}

/// Files and folders inside, with the time of their last change.
pub fn entries(folder: &Path) -> Result<Vec<(PathBuf, i64)>, Failure> {
    let failed = |error: io::Error| Failure::new(folder, error);
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        // Without a time it was deleted just now.
        if let Ok(changed) = entry.metadata().and_then(|data| data.modified()) {
            let at = changed.duration_since(UNIX_EPOCH);
            found.push((entry.path(), at.map_or(0, |at| at.as_secs() as i64)));
        }
    }
    Ok(found)
}

pub fn is_jsonl(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "jsonl")
}

/// Whether a message has a form that [`message`] can read, or one of `others`, which carry
/// no text for the user.
pub fn is_message(content: &Value, others: &[&str]) -> bool {
    content.is_string()
        || blocks(content).any(|block| {
            let kind = text(block, "/type");
            matches!(kind, "text" | "input_text" | "output_text") || others.contains(&kind)
        })
}
