use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use codepick_core::{Editor, Error, Launcher, OpenIn, Project};

use crate::process::quiet;

/// Starts the editor a project belongs to.
#[derive(Default)]
pub struct EditorLauncher;

impl Launcher for EditorLauncher {
    #[tracing::instrument(level = "debug", skip_all, fields(editor = project.editor().id))]
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error> {
        let editor = project.editor();
        let program = locate(editor).ok_or(Error::EditorMissing { name: editor.name })?;
        tracing::debug!(program = %program.display(), "starting");
        let mut child = quiet(
            Command::new(program)
                .args(arguments(editor, how))
                .arg(&project.path)
                .current_dir(project.folder()),
        )
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Error::LaunchFailed {
            name: editor.name,
            reason: error.to_string(),
        })?;
        // Collect it when it ends, in case Codepick keeps running.
        let name = editor.name;
        thread::spawn(move || match child.wait() {
            Ok(status) if status.success() => {}
            Ok(status) => tracing::warn!(name, %status, "editor ended with an error"),
            Err(error) => tracing::warn!(name, %error, "editor was lost"),
        });
        Ok(())
    }
}

fn arguments(editor: &Editor, how: OpenIn) -> &'static [&'static str] {
    match how {
        OpenIn::SameWindow => editor.reuse_window,
        OpenIn::NewWindow => editor.new_window,
    }
}

/// PATH first, then the usual places: programs started from a desktop get a short PATH.
pub fn locate(editor: &Editor) -> Option<PathBuf> {
    let home = env::home_dir();
    let path = env::var_os("PATH").unwrap_or_default();
    find_in(env::split_paths(&path), editor.id)
        .or_else(|| find_in(common_folders(home.as_deref()), editor.id))
        .or_else(|| in_bundle(editor, home.as_deref()))
}

fn find_in(folders: impl IntoIterator<Item = PathBuf>, command: &str) -> Option<PathBuf> {
    // On Windows, editors put a script next to their Unix one.
    let suffixes: &[&str] = if cfg!(windows) {
        &[".exe", ".cmd"]
    } else {
        &[""]
    };
    folders
        .into_iter()
        .filter(|folder| folder.is_absolute())
        .flat_map(|folder| {
            suffixes
                .iter()
                .map(move |suffix| folder.join(format!("{command}{suffix}")))
        })
        .find(|file| is_program(file))
}

fn common_folders(home: Option<&Path>) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = Vec::new();
    if cfg!(unix) {
        folders.extend(home.map(|home| home.join(".local/bin")));
        folders.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    folders
}

fn in_bundle(editor: &Editor, home: Option<&Path>) -> Option<PathBuf> {
    if !cfg!(target_os = "macos") {
        return None;
    }
    [
        Some(PathBuf::from("/Applications")),
        home.map(|home| home.join("Applications")),
    ]
    .into_iter()
    .flatten()
    .map(|folder| folder.join(editor.bundle).join(editor.bundle_command))
    .find(|file| is_program(file))
}

fn is_program(file: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.metadata()
            .is_ok_and(|data| data.is_file() && data.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        file.is_file()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn finds_only_programs_and_only_in_absolute_folders() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("code");
        let search = || find_in([PathBuf::from("."), folder.path().into()], "code");
        fs::write(&file, "").unwrap();
        assert_eq!(search(), None);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(search(), Some(file.clone()));
    }
}
