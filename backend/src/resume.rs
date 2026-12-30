//! The file to continue in, from the workspace storage of VS Code and its
//! relatives. The port of Codepick's `resume.py`: no network, no shell, and no
//! file contents — only paths, cursor lines and what Git already knows.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::{editor_config_root, local_path, read_keys};

/// Editors with a workspace storage under the config home. The first entry is
/// the one the user asked for, so it is searched first; `"Code"` is reported
/// as "VS Code", the others under their own name.
const PROFILES: [(&str, &str); 6] = [
    ("code", "Code"),
    ("code-oss", "Code - OSS"),
    ("code-insiders", "Code - Insiders"),
    ("codium", "VSCodium"),
    ("cursor", "Cursor"),
    ("windsurf", "Windsurf"),
];

const WORKSPACES_PER_EDITOR: usize = 500;
const MAX_WORKSPACE_JSON_BYTES: u64 = 32 * 1024;
const ENTRIES_LIMIT: usize = 80;
const DIRTY_LIMIT: usize = 200;
const MAX_LINE: i64 = 10_000_000;

const ENTRIES_KEY: &str = "history.entries";
const VIEWS_KEY: &str = "memento/workbench.editors.files.textFileEditor";

/// What the editor's own storage says about where the user left off.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hit {
    /// Resolved, inside the project.
    pub path: PathBuf,
    /// The cursor line, one-based.
    pub line: u32,
    /// Who says so: "VS Code" or the profile folder of another editor.
    pub source: String,
    /// When the editor's database was last written, seconds since 1970.
    pub seen: i64,
}

/// A `folder` or `workspace` value from workspace.json: an object with a
/// `path`, or a file URI, or a plain path. `None` unless it is local.
fn local(value: &Value) -> Option<PathBuf> {
    match value {
        Value::Object(map) => {
            if map.get("scheme")?.as_str()? == "file" {
                local_path(map.get("path")?.as_str()?).map(PathBuf::from)
            } else {
                None
            }
        }
        Value::String(string) => local_path(string).map(PathBuf::from),
        _ => None,
    }
}

/// The file itself, resolved, within the project, never out of `.git`.
pub fn inside(root: &Path, file: Option<&Path>) -> Option<PathBuf> {
    let file = file?;
    if !file.is_absolute() || !file.is_file() {
        return None;
    }
    let resolved = dunce::canonicalize(file).ok()?;
    let relative = resolved.strip_prefix(root).ok()?;
    if relative.components().any(|part| part.as_os_str() == ".git") {
        return None;
    }
    Some(resolved)
}

/// When `path` was last written, seconds since 1970; 0 when it cannot be said.
pub fn modified(path: &Path) -> i64 {
    fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_secs() as i64)
}

/// The cursor line the editor stored for this file. A view state is keyed by
/// the file's URI, which is not written in one canonical spelling; so every
/// key is decoded and compared as a path instead of matched literally.
fn cursor_line(views: &Value, path: &Path) -> u32 {
    let Some(groups) = views.as_object() else {
        return 0;
    };
    for (uri, group) in groups {
        if local(&Value::String(uri.clone())).as_deref() != Some(path) {
            continue;
        }
        let Some(cursors) = group.get("cursorState").and_then(Value::as_array) else {
            continue;
        };
        if let Some(cursor) = cursors.first() {
            let line = cursor
                .get("position")
                .and_then(|position| position.get("lineNumber"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            return line.clamp(0, MAX_LINE) as u32;
        }
    }
    0
}

/// The newest workspaces of one editor, newest first, as workspace.json paths.
fn workspaces(folder: &Path) -> Vec<(PathBuf, SystemTime)> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut workspaces: Vec<(PathBuf, SystemTime)> = entries
        .flatten()
        .filter_map(|entry| {
            let item = entry.path().join("workspace.json");
            let modified = fs::metadata(&item)
                .and_then(|metadata| metadata.modified())
                .ok()?;
            Some((item, modified))
        })
        .collect();
    workspaces.sort_by_key(|&(_, time)| std::cmp::Reverse(time));
    workspaces
}

/// Asks every editor of the family where the user left off in `project`,
/// starting with the one named by `editor` (a command such as "cursor").
/// `None` if none of them remembers, or nothing usable is stored.
pub fn workspace_hit(project: &Path, editor: &str) -> Option<Hit> {
    workspace_hit_with_roots(&editor_config_root(), project, editor)
}

fn workspace_hit_with_roots(base: &Path, project: &Path, editor: &str) -> Option<Hit> {
    let project = dunce::canonicalize(project).ok()?;
    let root = if project.is_dir() {
        project.clone()
    } else {
        project.parent()?.to_path_buf()
    };
    let mut folders: Vec<&str> = PROFILES.iter().map(|(_, folder)| *folder).collect();
    if let Some((_, wanted)) = PROFILES.iter().find(|(command, _)| *command == editor)
        && let Some(at) = folders.iter().position(|folder| folder == wanted)
    {
        folders.remove(at);
        folders.insert(0, wanted);
    }
    for app in folders {
        for (item, _) in workspaces(&base.join(app).join("User/workspaceStorage"))
            .into_iter()
            .take(WORKSPACES_PER_EDITOR)
        {
            let hit = workspace_entry(&item, app, &project, &root);
            if hit.is_some() {
                return hit;
            }
        }
    }
    None
}

/// One workspace storage: does its workspace.json name the project, and if so,
/// what does its database say the user had open?
fn workspace_entry(item: &Path, app: &str, project: &Path, root: &Path) -> Option<Hit> {
    let metadata = fs::metadata(item).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_WORKSPACE_JSON_BYTES {
        return None;
    }
    let meta: Value = serde_json::from_slice(&fs::read(item).ok()?).ok()?;
    let workspace = local(meta.get("folder").unwrap_or(&Value::Null))
        .or_else(|| local(meta.get("workspace").unwrap_or(&Value::Null)))?;
    if dunce::canonicalize(&workspace).ok().as_deref() != Some(project) {
        return None;
    }
    let database = item.parent()?.join("state.vscdb");
    let seen = modified(&database);
    let values = read_keys(&database, &[ENTRIES_KEY, VIEWS_KEY]).ok()?;
    let views = values
        .get(1)
        .and_then(Option::as_ref)
        .and_then(|memento| memento.get("textEditorViewState"))
        .cloned()
        .unwrap_or_default();
    for row in values
        .first()
        .and_then(Option::as_ref)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(ENTRIES_LIMIT)
    {
        let resource = row.get("editor").and_then(|editor| editor.get("resource"));
        let Some(resource) = resource.and_then(local) else {
            continue;
        };
        let path = inside(root, Some(&resource))?;
        let line = cursor_line(&views, &path);
        return Some(Hit {
            path,
            line,
            source: if app == "Code" { "VS Code" } else { app }.to_owned(),
            seen,
        });
    }
    None
}

/// The files `git status --porcelain=v1 -z` reports, as absolute paths under
/// `top`, in its order. A rename is followed by its old name, which is not a
/// path of its own.
pub fn dirty_files(top: &Path, raw: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    let mut records = raw.split('\0');
    while let Some(record) = records.next() {
        if record.len() < 4 {
            continue;
        }
        files.push(top.join(&record[3..]));
        if record.as_bytes()[..2]
            .iter()
            .any(|code| matches!(code, b'R' | b'C'))
        {
            records.next();
        }
        if files.len() >= DIRTY_LIMIT {
            break;
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{ROOT, ROOT_FOLDER, uri};
    use rusqlite::{Connection, params};
    use serde_json::json;

    fn tempdir() -> tempfile::TempDir {
        tempfile::Builder::new()
            .prefix("resume-test-")
            .tempdir()
            .unwrap()
    }

    #[test]
    fn local_reads_objects_uris_and_paths() {
        assert_eq!(
            local(
                &json!({"scheme": "file", "path": if cfg!(windows) { "/c:/a b/x" } else { "/a b/x" }})
            ),
            Some(Path::new(ROOT_FOLDER).join("a b/x"))
        );
        assert_eq!(local(&json!({"scheme": "https", "path": "/x"})), None);
        assert_eq!(
            local(&json!(format!("file://{ROOT}/a%20b/x"))),
            Some(Path::new(ROOT_FOLDER).join("a b/x"))
        );
        assert_eq!(local(&json!("https://x")), None);
        assert_eq!(local(&Value::Null), None);
    }

    #[test]
    fn inside_resolves_and_keeps_out_of_git() {
        let base = tempdir();
        let base = base.path();
        fs::create_dir_all(base.join("project/src")).unwrap();
        fs::create_dir_all(base.join("project/.git/objects")).unwrap();
        fs::write(base.join("project/src/main.rs"), "fn main() {}").unwrap();
        let project = dunce::canonicalize(base.join("project")).unwrap();
        let file = inside(&project, Some(&project.join("src/main.rs"))).unwrap();
        assert_eq!(file, project.join("src/main.rs"));
        assert_eq!(
            inside(&project, Some(&project.join("src/missing.rs"))),
            None
        );
        assert_eq!(inside(&project, Some(&project.join(".git/objects"))), None);
        assert_eq!(inside(&project, Some(Path::new("relative.rs"))), None);
        assert_eq!(inside(&project, None), None);
    }

    #[test]
    fn cursor_line_finds_the_file_under_any_spelling() {
        let place = |name: &str| Path::new(ROOT_FOLDER).join(name);
        let views = json!({
            format!("file://{ROOT}/a%20b/one.rs"): {"cursorState": [{"position": {"lineNumber": 7}}]},
            format!("file://{ROOT}/two.rs"): {"cursorState": []},
        });
        assert_eq!(cursor_line(&views, &place("a b/one.rs")), 7);
        assert_eq!(cursor_line(&views, &place("two.rs")), 0);
        assert_eq!(cursor_line(&json!([]), &place("two.rs")), 0);
        let clamped = json!({format!("file://{ROOT}/x"): {"cursorState": [{"position": {"lineNumber": 99_999_999}}]}});
        assert_eq!(cursor_line(&clamped, &place("x")), 10_000_000);
    }

    #[test]
    fn dirty_files_skips_rename_origins_and_stops_at_the_limit() {
        let raw = " M src/main.rs\0 M a.rs\0R  b.rs\0a.rs\0";
        let files = dirty_files(Path::new("/top"), raw);
        assert_eq!(
            files,
            vec![
                PathBuf::from("/top/src/main.rs"),
                PathBuf::from("/top/a.rs"),
                PathBuf::from("/top/b.rs"),
            ]
        );
        assert_eq!(dirty_files(Path::new("/top"), "ab\0").len(), 0);
        assert_eq!(
            dirty_files(Path::new("/top"), &" M x\0".repeat(DIRTY_LIMIT + 10)).len(),
            DIRTY_LIMIT
        );
    }

    /// A workspace storage as a running editor would leave it behind.
    fn store(base: &Path, editor: &str, folder: &Path, entries: Value, views: Value) {
        let storage = base.join(editor).join("User/workspaceStorage/ws");
        fs::create_dir_all(&storage).unwrap();
        fs::write(
            storage.join("workspace.json"),
            json!({ "folder": folder }).to_string(),
        )
        .unwrap();
        let database = Connection::open(storage.join("state.vscdb")).unwrap();
        database
            .execute(
                "CREATE TABLE IF NOT EXISTS ItemTable (key TEXT PRIMARY KEY, value BLOB)",
                [],
            )
            .unwrap();
        for (key, value) in [(ENTRIES_KEY, entries), (VIEWS_KEY, views)] {
            database
                .execute(
                    "INSERT OR REPLACE INTO ItemTable (key, value) VALUES (?1, ?2)",
                    params![key, value.to_string()],
                )
                .unwrap();
        }
    }

    #[test]
    fn workspace_hit_reads_where_the_editor_left_off() {
        let base = tempdir();
        let project = base.path().join("project/src");
        fs::create_dir_all(&project).unwrap();
        let project = dunce::canonicalize(&project).unwrap();
        let file = project.join("main.rs");
        fs::write(&file, "fn main() {}").unwrap();
        let uri = uri(&file);
        let config = base.path().join("config");
        store(
            &config,
            "Code",
            &project,
            json!([{ "editor": { "resource": uri } }]),
            json!({ "textEditorViewState": { uri.clone(): {"cursorState": [{"position": {"lineNumber": 42}}]} } }),
        );
        let hit = workspace_hit_with_roots(&config, &project, "code").unwrap();
        assert_eq!(hit.path, dunce::canonicalize(&file).unwrap());
        assert_eq!(hit.line, 42);
        assert_eq!(hit.source, "VS Code");
        assert!(hit.seen > 0);
    }

    #[test]
    fn workspace_hit_prefers_the_asked_editor_and_skips_the_rest() {
        let base = tempdir();
        let project = base.path().join("project");
        fs::create_dir_all(&project).unwrap();
        let project = dunce::canonicalize(&project).unwrap();
        let config = base.path().join("config");
        // An editor that does not know the project must not win.
        store(&config, "Code", &project, json!([]), json!({}));
        assert_eq!(workspace_hit_with_roots(&config, &project, "code"), None);
        // The asked editor is searched first, whatever is newer on disk.
        let first = project.join("one.rs");
        fs::write(&first, "").unwrap();
        let second = project.join("two.rs");
        fs::write(&second, "").unwrap();
        store(
            &config,
            "Code",
            &project,
            json!([{ "editor": { "resource": uri(&second) } }]),
            json!({}),
        );
        store(
            &config,
            "Cursor",
            &project,
            json!([{ "editor": { "resource": uri(&first) } }]),
            json!({}),
        );
        let hit = workspace_hit_with_roots(&config, &project, "cursor").unwrap();
        assert_eq!(hit.source, "Cursor");
        assert_eq!(hit.path, first);
        assert_eq!(hit.line, 0);
        // The other way round, the editor of the question changes with it.
        assert_eq!(
            workspace_hit_with_roots(&config, &project, "code")
                .unwrap()
                .source,
            "VS Code"
        );
    }
}
