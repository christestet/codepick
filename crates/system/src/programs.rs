//! Finding and starting programs.

use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;

use codepick_core::{Agent, Error};

use crate::process::quiet;

pub fn locate_agent(agent: &Agent) -> Option<PathBuf> {
    locate_command(agent.id)
}

/// PATH first, then the usual places: programs started from a desktop get a short PATH.
pub fn locate_command(command: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH").unwrap_or_default();
    find_in(env::split_paths(&path), command)
        .or_else(|| find_in(common_folders(env::home_dir().as_deref()), command))
}

/// Starts a program that lives on by itself.
pub fn start(command: &mut Command, name: &str) -> Result<(), Error> {
    tracing::debug!(program = %command.get_program().display(), "starting");
    let mut child = quiet(command)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| Error::LaunchFailed {
            name: name.to_owned(),
            reason: error.to_string(),
        })?;
    let name = name.to_owned();
    // Collect it when it ends, in case Codepick keeps running.
    thread::spawn(move || match child.wait() {
        Ok(status) if status.success() => {}
        Ok(status) => tracing::warn!(name, %status, "ended with an error"),
        Err(error) => tracing::warn!(name, %error, "was lost"),
    });
    Ok(())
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
        const BELOW_HOME: [&str; 7] = [
            ".local/bin",
            ".opencode/bin",
            ".bun/bin",
            ".npm-global/bin",
            ".cargo/bin",
            ".local/share/mise/shims",
            ".volta/bin",
        ];
        folders.extend(
            home.into_iter()
                .flat_map(|home| BELOW_HOME.map(|folder| home.join(folder))),
        );
        folders.extend(["/usr/local/bin", "/opt/homebrew/bin"].map(PathBuf::from));
    }
    folders
}

pub fn is_program(file: &Path) -> bool {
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

/// Whether the system shows notices of this program. macOS does so only for apps, not for a
/// program that was started on its own.
pub fn shows_notices() -> bool {
    !cfg!(target_os = "macos")
        || std::env::current_exe()
            .is_ok_and(|path| path.to_string_lossy().contains(".app/Contents/"))
}

/// Whether Codepick may listen for keys from anywhere.
///
/// Wayland leaves such keys to the desktop: there the user binds them to this program. Its
/// X11 emulation would accept them, but only deliver them while an X11 window has the focus.
pub fn shortcut_is_possible() -> bool {
    !cfg!(any(target_os = "linux", target_os = "freebsd"))
        || (env::var_os("WAYLAND_DISPLAY").is_none_or(|name| name.is_empty())
            && env::var_os("DISPLAY").is_some())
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
