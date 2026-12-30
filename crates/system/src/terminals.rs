//! Running an agent in a terminal window.

use std::env;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

use codepick_core::{Agent, Error, Session};

use crate::programs::{locate_agent, locate_command, start, start_connected};

/// Those of Windows, by their commands.
const WINDOWS_TERMINAL: &str = "wt";
const WINDOWS_CONSOLE: &str = "conhost";

/// A terminal and how it is told what to do. The first one found is used, unless
/// the user chose another.
struct Terminal {
    id: &'static str,
    name: &'static str,
    /// Arguments that choose the folder, `{}` stands for it.
    folder: &'static [&'static str],
    /// Arguments before the command.
    run: &'static [&'static str],
    /// The application on macOS that opens a script by itself.
    app: Option<&'static str>,
}

const fn command(
    id: &'static str,
    name: &'static str,
    folder: &'static [&'static str],
    run: &'static [&'static str],
) -> Terminal {
    Terminal {
        id,
        name,
        folder,
        run,
        app: None,
    }
}

#[cfg(target_os = "macos")]
const fn app(id: &'static str, name: &'static str, app: &'static str) -> Terminal {
    Terminal {
        id,
        name,
        folder: &[],
        run: &[],
        app: Some(app),
    }
}

#[cfg(windows)]
const TERMINALS: &[Terminal] = &[
    command(WINDOWS_TERMINAL, "Windows Terminal", &["-d", "{}"], &[]),
    command(
        "alacritty",
        "Alacritty",
        &["--working-directory", "{}"],
        &["-e"],
    ),
    command("wezterm", "WezTerm", &["start", "--cwd", "{}"], &["--"]),
    // Part of every Windows.
    command(WINDOWS_CONSOLE, "Windows Console", &[], &[]),
];

#[cfg(not(any(windows, target_os = "macos")))]
const TERMINALS: &[Terminal] = &[
    command("ghostty", "Ghostty", &["--working-directory={}"], &["-e"]),
    command("kitty", "kitty", &["--directory", "{}"], &[]),
    command(
        "alacritty",
        "Alacritty",
        &["--working-directory", "{}"],
        &["-e"],
    ),
    command("wezterm", "WezTerm", &["start", "--cwd", "{}"], &["--"]),
    command("foot", "foot", &["--working-directory={}"], &[]),
    command(
        "ptyxis",
        "Ptyxis",
        &["--new-window", "--working-directory={}"],
        &["--"],
    ),
    command(
        "gnome-terminal",
        "GNOME Terminal",
        &["--working-directory={}"],
        &["--"],
    ),
    command("konsole", "Konsole", &["--workdir", "{}"], &["-e"]),
    command("xdg-terminal-exec", "xdg-terminal-exec", &[], &[]),
    command("xterm", "XTerm", &[], &["-e"]),
];

#[cfg(target_os = "macos")]
const TERMINALS: &[Terminal] = &[
    command("kitty", "kitty", &["--directory", "{}"], &[]),
    command(
        "alacritty",
        "Alacritty",
        &["--working-directory", "{}"],
        &["-e"],
    ),
    command("wezterm", "WezTerm", &["start", "--cwd", "{}"], &["--"]),
    app("terminal", "Terminal", "Terminal"),
    // Only if asked for: it wants a confirmation for every script.
    app("iterm", "iTerm", "iTerm"),
];

/// Name and place of the terminal that is used, if the user wants the one with this id.
pub fn terminal(wanted: Option<&str>) -> Option<(&'static str, PathBuf)> {
    find(wanted).map(|(terminal, program)| (terminal.name, program))
}

pub(crate) fn installed() -> impl Iterator<Item = codepick_core::Terminal> {
    TERMINALS
        .iter()
        .filter(|terminal| locate(terminal).is_some())
        .map(|terminal| codepick_core::Terminal {
            id: terminal.id,
            name: terminal.name,
        })
}

fn find(wanted: Option<&str>) -> Option<(&'static Terminal, PathBuf)> {
    let found = |terminal: &'static Terminal| Some((terminal, locate(terminal)?));
    TERMINALS
        .iter()
        .filter(|terminal| Some(terminal.id) == wanted)
        .find_map(found)
        .or_else(|| TERMINALS.iter().find_map(found))
}

fn locate(terminal: &Terminal) -> Option<PathBuf> {
    let Some(app) = terminal.app else {
        return locate_command(terminal.id);
    };
    ["/Applications", "/System/Applications/Utilities"]
        .into_iter()
        .map(|folder| Path::new(folder).join(app).with_extension("app"))
        .find(|bundle| bundle.is_dir())
}

pub fn resume(folder: &Path, session: &Session, wanted: Option<&str>) -> Result<(), Error> {
    let agent = session.agent;
    if !is_plain(&session.id) {
        return Err(Error::SessionIdInvalid { agent: agent.name });
    }
    let mut arguments: Vec<_> = agent.resume.iter().map(OsStr::new).collect();
    arguments.push(session.id.as_ref());
    run_agent(folder, agent, &arguments, wanted)
}

/// Without arguments, the agent begins a new session.
pub fn run_agent(
    folder: &Path,
    agent: &'static Agent,
    arguments: &[&OsStr],
    wanted: Option<&str>,
) -> Result<(), Error> {
    let program = locate_agent(agent).ok_or(Error::AgentMissing { name: agent.name })?;
    run(folder, &program, arguments, wanted)
}

pub fn run(
    folder: &Path,
    program: &Path,
    arguments: &[&OsStr],
    wanted: Option<&str>,
) -> Result<(), Error> {
    let (terminal, place) = find(wanted).ok_or(Error::TerminalMissing)?;
    let mut run: Vec<&OsStr> = vec![program.as_os_str()];
    run.extend(arguments);

    let failed = |error: std::io::Error| Error::LaunchFailed {
        name: terminal.name.to_owned(),
        reason: error.to_string(),
    };
    let mut command = if terminal.app.is_some() {
        let script = write_script(folder, &run).map_err(failed)?;
        let mut open = Command::new("open");
        open.arg("-a").arg(place).arg(script);
        open
    } else {
        let mut command = Command::new(place);
        command.args(command_line(terminal, folder, &run));
        command
    };
    command.current_dir(folder);
    if terminal.id == WINDOWS_CONSOLE {
        // With any input or output of its own, it believes another terminal shows it, and
        // opens no window.
        start_connected(&mut command, terminal.name)
    } else {
        start(&mut command, terminal.name)
    }
}

/// The id comes from a file and becomes an argument, so it must not look like an option.
fn is_plain(id: &str) -> bool {
    id.starts_with(|c: char| c.is_ascii_alphanumeric())
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Puts the agent's folder on PATH, as it may need its neighbours, and keeps the window
/// usable after the agent ends.
const WRAP: &str = r#"PATH="$1:$PATH"; export PATH; shift; "$@"; exec "${SHELL:-sh}""#;

fn command_line(terminal: &Terminal, folder: &Path, run: &[&OsStr]) -> Vec<OsString> {
    let folder_text = folder.to_string_lossy();
    let mut arguments: Vec<OsString> = terminal
        .folder
        .iter()
        .map(|argument| argument.replace("{}", &folder_text).into())
        .collect();
    arguments.extend(terminal.run.iter().map(OsString::from));
    if cfg!(windows) {
        // Programs find their neighbours without help there.
        arguments.extend(["powershell.exe", "-NoLogo", "-NoExit", "-Command"].map(OsString::from));
        arguments.push(powershell(run).into());
    } else {
        arguments.extend(["sh", "-c", WRAP, "codepick"].map(OsString::from));
        arguments.push(neighbours(run).into());
        arguments.extend(run.iter().map(OsString::from));
    }
    if terminal.id == WINDOWS_TERMINAL {
        // It begins another tab at a semicolon, wherever that is.
        for argument in &mut arguments {
            *argument = argument.to_string_lossy().replace(';', r"\;").into();
        }
    }
    arguments
}

/// Runs a program and stays. Paths on Windows cannot contain the quotes that would end this
/// argument for the terminal.
fn powershell(run: &[&OsStr]) -> String {
    let mut line = "&".to_owned();
    for word in run {
        line += " '";
        for c in word.to_string_lossy().chars() {
            line.push(c);
            // PowerShell takes the typographic ones for the same.
            if matches!(c, '\'' | '\u{2018}'..='\u{201b}') {
                line.push(c);
            }
        }
        line.push('\'');
    }
    line
}

fn neighbours<'a>(run: &[&'a OsStr]) -> &'a Path {
    run.first()
        .and_then(|program| Path::new(*program).parent())
        .unwrap_or(Path::new("/usr/bin"))
}

/// Terminal and iTerm take no command, but they run a script they are asked to open.
fn write_script(folder: &Path, run: &[&OsStr]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o700);
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos());
    let name = format!("codepick-{}-{time}.command", std::process::id());
    let file = env::temp_dir().join(name);
    options
        .open(&file)?
        .write_all(script(folder, run).as_bytes())?;
    Ok(file)
}

fn script(folder: &Path, run: &[&OsStr]) -> String {
    let words: Vec<_> = run
        .iter()
        .map(|word| quote(&word.to_string_lossy()))
        .collect();
    format!(
        "#!/bin/sh\nrm -f -- \"$0\"\ncd {} || exit 1\nset -- {} {}\n{WRAP}\n",
        quote(&folder.to_string_lossy()),
        quote(&neighbours(run).to_string_lossy()),
        words.join(" ")
    )
}

/// One word for the shell, whatever is in it.
fn quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn every_argument_stays_separate() {
        let run = ["/opt/bin/claude", "--resume", "id"].map(OsStr::new);
        for terminal in TERMINALS.iter().filter(|terminal| terminal.app.is_none()) {
            let arguments = command_line(terminal, Path::new("/tmp/a b; $x"), &run);
            let end = &arguments[arguments.len() - 4..];
            assert_eq!(end, ["/opt/bin", "/opt/bin/claude", "--resume", "id"]);
        }
    }

    #[test]
    fn no_word_ends_the_quotes_of_powershell() {
        let run = [
            "C:\\it's a \u{2019}test\u{2019}; $x\\claude.exe",
            "--resume",
            "id",
        ];
        assert_eq!(
            powershell(&run.map(OsStr::new)),
            "& 'C:\\it''s a \u{2019}\u{2019}test\u{2019}\u{2019}; $x\\claude.exe' '--resume' 'id'"
        );
    }

    /// The real one, up to the quotes that the terminal passes on.
    #[cfg(windows)]
    #[test]
    fn powershell_runs_the_agent_in_its_folder() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("it's $HOME; & 100%");
        std::fs::create_dir(&folder).unwrap();
        let agent = folder.join("agent.cmd");
        std::fs::write(&agent, "@cd > out\r\n@echo %1 %2>> out\r\n").unwrap();
        let run = [agent.as_os_str(), OsStr::new("--resume"), OsStr::new("id")];
        let status = Command::new("powershell.exe")
            .args(["-NoProfile", "-Command", &powershell(&run)])
            .current_dir(&folder)
            .status()
            .unwrap();
        assert!(status.success());
        let out = std::fs::read_to_string(folder.join("out")).unwrap();
        let lines: Vec<_> = out.lines().map(str::trim).collect();
        assert!(lines[0].ends_with("it's $HOME; & 100%"), "{out}");
        assert_eq!(lines[1], "--resume id");
    }

    #[cfg(windows)]
    #[test]
    fn a_semicolon_begins_no_other_tab() {
        let terminal = TERMINALS
            .iter()
            .find(|terminal| terminal.id == "wt")
            .unwrap();
        let run = [OsStr::new(r"C:\a;b\claude.exe")];
        let line = command_line(terminal, Path::new(r"C:\x;y"), &run);
        assert_eq!(line[..2], ["-d", r"C:\x\;y"]);
        assert_eq!(line.last().unwrap(), r"& 'C:\a\;b\claude.exe'");
    }

    #[cfg(unix)]
    #[test]
    fn the_script_runs_the_agent_in_its_folder_and_removes_itself() {
        use std::fs;
        use std::os::unix::fs::PermissionsExt;
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("it's $HOME; \"x\"");
        fs::create_dir(&folder).unwrap();
        let agent = folder.join("agent");
        fs::write(
            &agent,
            "#!/bin/sh\npwd > out; printf '%s\\n' \"$@\" >> out\n",
        )
        .unwrap();
        fs::set_permissions(&agent, fs::Permissions::from_mode(0o755)).unwrap();
        let run = [agent.as_os_str(), OsStr::new("--resume"), OsStr::new("a b")];
        let script = write_script(&folder, &run).unwrap();
        let status = Command::new(&script).env("SHELL", "true").status().unwrap();
        assert!(status.success());
        assert!(!script.exists());
        let out = fs::read_to_string(folder.join("out")).unwrap();
        let lines: Vec<_> = out.lines().collect();
        assert!(lines[0].ends_with("it's $HOME; \"x\""), "{out}");
        assert_eq!(lines[1..], ["--resume", "a b"]);
    }

    #[test]
    fn ids_never_become_options() {
        assert!(is_plain("ses_1") && is_plain("1111-22.a"));
        for id in ["", "--yolo", "a b", "a;b", "$x"] {
            assert!(!is_plain(id), "{id}");
        }
    }
}
