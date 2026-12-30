use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

use codepick_core::editor::{self, EDITORS};
use codepick_core::{Agent, Editor, Error, Launcher, OpenIn, Opener, Project, Session};

use crate::Choices;
use crate::programs::{is_program, locate_command, start};
use crate::terminals;

/// Starts editors, and agents in a terminal.
pub struct ProgramLauncher {
    choices: Choices,
}

impl ProgramLauncher {
    pub fn new(choices: Choices) -> Self {
        Self { choices }
    }
}

impl Launcher for ProgramLauncher {
    #[tracing::instrument(level = "debug", skip_all, fields(opener = project.opener.as_ref().map(Opener::id)))]
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error> {
        let opener = project.opener.as_ref().ok_or(Error::OpenerMissing)?;
        let (editor, place) = match opener {
            Opener::Agent(agent) => return self.start(project, agent),
            Opener::Editor(editor) => (Some(*editor), locate(editor)),
            Opener::Program(command) => (editor::known(opener.name()), locate_own(command)),
        };
        let place = place.ok_or_else(|| Error::EditorMissing {
            name: opener.name().to_owned(),
        })?;
        let mut command = match &place {
            Place::Program(program) if editor.is_some_and(|editor| editor.in_terminal) => {
                let wanted = self.choices.get().terminal;
                let arguments = [project.path.as_os_str()];
                return terminals::run(project.folder(), program, &arguments, wanted.as_deref());
            }
            Place::Program(program) => {
                let mut command = Command::new(program);
                command.args(editor.map_or(&[][..], |editor| arguments(editor, how)));
                command
            }
            Place::App(bundle) => {
                let mut command = Command::new("open");
                command.arg("-a").arg(bundle);
                command
            }
        };
        command.arg(&project.path).current_dir(project.folder());
        start(&mut command, opener.name())
    }

    fn find(&self, typed: &str) -> Result<String, Error> {
        let settings = self.choices.get();
        named(typed, env::home_dir().as_deref(), |id| settings.offers(id)).ok_or_else(|| {
            Error::ProgramUnknown {
                command: typed.to_owned(),
            }
        })
    }

    #[tracing::instrument(level = "debug", skip_all, fields(agent = agent.id))]
    fn start(&self, project: &Project, agent: &'static Agent) -> Result<(), Error> {
        let wanted = self.choices.get().terminal;
        terminals::run_agent(project.folder(), agent, &[], wanted.as_deref())
    }

    #[tracing::instrument(level = "debug", skip_all, fields(agent = session.agent.id))]
    fn resume(&self, project: &Project, session: &Session) -> Result<(), Error> {
        let wanted = self.choices.get().terminal;
        terminals::resume(project.folder(), session, wanted.as_deref())
    }
}

fn arguments(editor: &Editor, how: OpenIn) -> &'static [&'static str] {
    match how {
        OpenIn::SameWindow => editor.reuse_window,
        OpenIn::NewWindow => editor.new_window,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Place {
    Program(PathBuf),
    /// Of macOS, without a command that is known.
    App(PathBuf),
}

/// Those that are installed. None has a namesake before it.
pub(crate) fn installed() -> impl Iterator<Item = &'static Editor> {
    let mut names = Vec::new();
    EDITORS.iter().filter(move |editor| {
        let new = !names.contains(&editor.name) && locate(editor).is_some();
        if new {
            names.push(editor.name);
        }
        new
    })
}

/// Those someone installed on purpose. macOS brings Vim and nano itself, so that they are
/// there does not mean that anybody wants projects to open in them.
pub(crate) fn installed_by_user() -> impl Iterator<Item = &'static Editor> {
    installed().filter(|editor| {
        !cfg!(target_os = "macos")
            || place_of(editor).is_some_and(|place| !place.starts_with("/usr/bin"))
    })
}

pub fn place_of(editor: &Editor) -> Option<PathBuf> {
    locate(editor).map(|place| match place {
        Place::Program(path) | Place::App(path) => path,
    })
}

fn locate(editor: &Editor) -> Option<Place> {
    locate_command(editor.id)
        .map(Place::Program)
        .or_else(|| in_bundle(editor, env::home_dir().as_deref()))
}

fn in_bundle(editor: &Editor, home: Option<&Path>) -> Option<Place> {
    if !cfg!(target_os = "macos") || editor.bundle.is_empty() {
        return None;
    }
    let mut folders = vec![PathBuf::from("/Applications")];
    folders.extend(home.map(|home| home.join("Applications")));
    let bundles = folders.iter().map(|folder| folder.join(editor.bundle));
    let bundle = bundles.into_iter().find(|bundle| bundle.is_dir())?;
    let command = bundle.join(editor.bundle_command);
    Some(if is_program(&command) {
        Place::Program(command)
    } else {
        Place::App(bundle)
    })
}

fn is_app(path: &Path) -> bool {
    let is_named_so = path.extension().is_some_and(|extension| extension == "app");
    cfg!(target_os = "macos") && is_named_so && path.is_dir()
}

/// How to keep what the user typed as their own program.
fn named(typed: &str, home: Option<&Path>, offers: impl Fn(&str) -> bool) -> Option<String> {
    // Windows copies a path with quotes around it.
    let typed = typed.trim().trim_matches('"');
    // As the shell would understand it.
    let below_home = typed.strip_prefix("~/").or_else(|| {
        let rest = typed.strip_prefix(r"~\");
        rest.filter(|_| cfg!(windows))
    });
    let command = match (below_home, home) {
        (Some(rest), Some(home)) => home.join(rest).to_str()?.to_owned(),
        _ => typed.to_owned(),
    };
    let place = editor::known(&command).and_then(locate);
    let place = place.or_else(|| locate_own(&command))?;
    if offers(&command) {
        return Some(command);
    }
    // Editors the user left out do not count by their name.
    let (Place::Program(path) | Place::App(path)) = place;
    Some(path.to_str()?.to_owned())
}

/// A command the user named, see [`Opener::Program`].
fn locate_own(command: &str) -> Option<Place> {
    let path = Path::new(command);
    let program = if path.is_absolute() {
        if is_app(path) {
            return Some(Place::App(path.to_owned()));
        }
        Some(path.to_owned()).filter(|path| is_program(path))
    } else if path.file_name() == Some(OsStr::new(command)) {
        locate_command(command)
    } else {
        None
    };
    program.map(Place::Program)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "helpers of tests")]
mod tests {
    use super::*;
    use codepick_core::{Kind, Section};
    use std::fs;
    use std::time::{Duration, Instant};

    /// Writes down its arguments.
    fn program(file: &Path) {
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let script = if cfg!(windows) {
            "@(for %%a in (%*) do @echo %%~a) > \"%~f0.tmp\"\r\n@move \"%~f0.tmp\" \"%~f0.out\" >nul\r\n"
        } else {
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$0.tmp\"; mv \"$0.tmp\" \"$0.out\"\n"
        };
        fs::write(file, script).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    fn arguments_of(file: &Path) -> Vec<String> {
        let out = PathBuf::from(format!("{}.out", file.display()));
        let start = Instant::now();
        while !out.exists() {
            assert!(start.elapsed() < Duration::from_secs(10), "never started");
            std::thread::sleep(Duration::from_millis(10));
        }
        let text = fs::read_to_string(out).unwrap();
        text.lines().map(str::to_owned).collect()
    }

    #[test]
    fn a_program_of_the_user_is_started_like_the_editor_it_is() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("my project");
        fs::create_dir(&folder).unwrap();
        let place = |name: &str| {
            let end = if cfg!(windows) { ".cmd" } else { "" };
            home.path().join(format!("{name}{end}"))
        };
        let open = |name: &str, how| {
            let file = place(name);
            let project = Project {
                path: folder.clone(),
                name: String::new(),
                editor: String::new(),
                own_opener: None,
                opener: Some(Opener::Program(file.to_string_lossy().into())),
                kind: Kind::Folder,
                section: Section::Recent,
            };
            let launcher = ProgramLauncher::new(Choices::default());
            launcher.open(&project, how).map(|()| arguments_of(&file))
        };
        let path = folder.to_str().unwrap();
        program(&place("own"));
        assert_eq!(open("own", OpenIn::NewWindow).unwrap(), [path]);
        program(&place("cursor"));
        assert_eq!(
            open("cursor", OpenIn::NewWindow).unwrap(),
            ["--new-window", path]
        );
        let gone = open("gone", OpenIn::SameWindow).unwrap_err();
        assert_eq!(gone.code(), "editor_missing");
        assert_eq!(locate_own("../own"), None);
    }

    #[cfg(unix)]
    #[test]
    fn only_a_program_that_is_there_can_be_named() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("tools/my editor");
        program(&file);
        fs::write(home.path().join("text"), "").unwrap();
        let named = |typed: &str| super::named(typed, Some(home.path()), |id| id != "sh");
        let path = file.to_str().unwrap();
        assert_eq!(named(path).as_deref(), Some(path));
        assert_eq!(named(" ~/tools/my editor ").as_deref(), Some(path));
        assert_eq!(named("ls").as_deref(), Some("ls"));
        // One that was left out.
        let place = named("sh").unwrap();
        assert!(place.starts_with('/') && place.ends_with("/sh"), "{place}");
        for wrong in ["", "~/text", "~/tools", "./sh", "ls -l", "agent:claude"] {
            assert_eq!(named(wrong), None, "{wrong}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_program_can_be_named_as_windows_writes_it() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join(r"tools\my editor.cmd");
        program(&file);
        fs::write(home.path().join("text"), "").unwrap();
        let named = |typed: &str| super::named(typed, Some(home.path()), |id| id != "cmd");
        let path = file.to_str().unwrap();
        for typed in [path, &format!("\"{path}\""), r"~\tools\my editor.cmd"] {
            assert_eq!(named(typed).as_deref(), Some(path));
        }
        assert_eq!(named("where").as_deref(), Some("where"));
        // One that was left out.
        assert!(Path::new(&named("cmd").unwrap()).is_absolute());
        for wrong in [
            "",
            r"~\text",
            r"~\tools",
            r".\cmd",
            "where /q",
            "agent:claude",
        ] {
            assert_eq!(named(wrong), None, "{wrong}");
        }
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_can_be_named() {
        let home = tempfile::tempdir().unwrap();
        let app = home.path().join("Nova.app");
        fs::create_dir(&app).unwrap();
        let path = app.to_str().unwrap();
        let named = named("~/Nova.app", Some(home.path()), |_| true);
        assert_eq!(named.as_deref(), Some(path));
        assert_eq!(locate_own(path), Some(Place::App(app)));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn an_app_without_a_known_command_is_opened_as_an_app() {
        let home = tempfile::tempdir().unwrap();
        let apps = home.path().join("Applications");
        let find = |id| in_bundle(editor::find(id), Some(home.path()));
        // Under names no real one has, as /Applications comes first.
        assert_eq!(find("nvim"), None);
        let zed = apps.join("Zed.app");
        fs::create_dir_all(&zed).unwrap();
        if Path::new("/Applications/Zed.app").exists() {
            return;
        }
        assert_eq!(find("zed"), Some(Place::App(zed.clone())));
        let command = zed.join("Contents/MacOS/cli");
        program(&command);
        assert_eq!(find("zed"), Some(Place::Program(command)));
    }
}
