//! Finding and starting programs.

use std::env;
#[cfg(not(unix))]
use std::ffi::OsStr;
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
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    start_connected(command, name)
}

/// The same, with the input and output of Codepick, which usually has none.
pub fn start_connected(command: &mut Command, name: &str) -> Result<(), Error> {
    tracing::debug!(program = %command.get_program().display(), "starting");
    let mut child = quiet(command)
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
    // On Windows, editors put a script next to their Unix one. The user may name the whole file.
    let suffixes: &[&str] = if cfg!(windows) {
        &["", ".exe", ".cmd"]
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
    if cfg!(windows) {
        // Installers put most of these on PATH, but some only if asked to.
        const HOME: &[&str] = &[
            r".local\bin",
            r".opencode\bin",
            r".bun\bin",
            r".cargo\bin",
            r"scoop\shims",
        ];
        const LOCAL: &[&str] = &[
            r"Microsoft\WindowsApps",
            r"Microsoft\WinGet\Links",
            r"Volta\bin",
            r"JetBrains\Toolbox\scripts",
            r"Programs\Microsoft VS Code\bin",
            r"Programs\Microsoft VS Code Insiders\bin",
            r"Programs\VSCodium\bin",
            r"Programs\cursor\resources\app\bin",
            r"Programs\Windsurf\bin",
            r"Programs\Zed\bin",
        ];
        const SHARED: &[&str] = &[
            r"Microsoft VS Code\bin",
            r"Microsoft VS Code Insiders\bin",
            r"VSCodium\bin",
            r"Sublime Text",
        ];
        let variable = |name| env::var_os(name).map(PathBuf::from);
        for (base, below) in [
            (home.map(Path::to_owned), HOME),
            (variable("APPDATA"), &["npm"]),
            (variable("LOCALAPPDATA"), LOCAL),
            (variable("ProgramFiles"), SHARED),
        ] {
            folders.extend(
                base.iter()
                    .flat_map(|base| below.iter().map(|f| base.join(f))),
            );
        }
    }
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
        let runs = |extension: &OsStr| {
            ["exe", "cmd", "bat", "com"]
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        };
        file.extension().is_some_and(runs) && file.is_file()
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[cfg(windows)]
    #[test]
    fn finds_what_windows_can_start() {
        let folder = tempfile::tempdir().unwrap();
        let search = |name| find_in([folder.path().into()], name);
        // Next to it lies the script for Unix.
        for name in ["code", "code.cmd", "zed.exe"] {
            fs::write(folder.path().join(name), "").unwrap();
        }
        assert_eq!(search("code"), Some(folder.path().join("code.cmd")));
        assert_eq!(search("zed"), Some(folder.path().join("zed.exe")));
        assert_eq!(search("zed.exe"), Some(folder.path().join("zed.exe")));
        assert_eq!(search("vim"), None);
    }

    #[cfg(unix)]
    #[test]
    fn finds_only_programs_and_only_in_absolute_folders() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("code");
        let search = || find_in([PathBuf::from("."), folder.path().into()], "code");
        fs::write(&file, "").unwrap();
        assert_eq!(search(), None);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        assert_eq!(search(), Some(file.clone()));
    }
}
