//! What a project is opened with.

use std::ffi::OsStr;
use std::path::Path;

use crate::{Agent, Settings};

/// An editor Codepick can start. Adding one is one entry in [`EDITORS`].
#[derive(Debug, PartialEq, Eq)]
pub struct Editor {
    /// Its command, and how the history, the pins and the settings name it.
    pub id: &'static str,
    pub name: &'static str,
    /// The application on macOS, where the command is rarely in PATH. Empty if there is none.
    pub bundle: &'static str,
    /// The command inside of it. Without one, macOS is asked to open the project with it.
    pub bundle_command: &'static str,
    pub reuse_window: &'static [&'static str],
    pub new_window: &'static [&'static str],
    pub in_terminal: bool,
}

const fn app(id: &'static str, name: &'static str, bundle: &'static str) -> Editor {
    Editor {
        id,
        name,
        bundle,
        bundle_command: "",
        reuse_window: &[],
        new_window: &[],
        in_terminal: false,
    }
}

const fn vscode(
    id: &'static str,
    name: &'static str,
    bundle: &'static str,
    bundle_command: &'static str,
) -> Editor {
    Editor {
        bundle_command,
        reuse_window: &["--reuse-window"],
        new_window: &["--new-window"],
        ..app(id, name, bundle)
    }
}

const fn in_terminal(id: &'static str, name: &'static str) -> Editor {
    Editor {
        in_terminal: true,
        ..app(id, name, "")
    }
}

/// Those of the GTK app, in its order.
pub const EDITORS: &[Editor] = &[
    vscode(
        "code",
        "VS Code",
        "Visual Studio Code.app",
        "Contents/Resources/app/bin/code",
    ),
    vscode(
        "codium",
        "VSCodium",
        "VSCodium.app",
        "Contents/Resources/app/bin/codium",
    ),
    vscode(
        "code-insiders",
        "VS Code Insiders",
        "Visual Studio Code - Insiders.app",
        "Contents/Resources/app/bin/code",
    ),
    vscode(
        "code-oss",
        "Code OSS",
        "Code - OSS.app",
        "Contents/Resources/app/bin/code-oss",
    ),
    vscode(
        "cursor",
        "Cursor",
        "Cursor.app",
        "Contents/Resources/app/bin/cursor",
    ),
    vscode(
        "windsurf",
        "Windsurf",
        "Windsurf.app",
        "Contents/Resources/app/bin/windsurf",
    ),
    Editor {
        bundle_command: "Contents/MacOS/cli",
        new_window: &["-n"],
        ..app("zed", "Zed", "Zed.app")
    },
    // The same under the name some distributions give it.
    Editor {
        new_window: &["-n"],
        ..app("zeditor", "Zed", "")
    },
    app("idea", "IntelliJ IDEA", "IntelliJ IDEA.app"),
    app("pycharm", "PyCharm", "PyCharm.app"),
    app("webstorm", "WebStorm", "WebStorm.app"),
    app("goland", "GoLand", "GoLand.app"),
    app("clion", "CLion", "CLion.app"),
    app("rustrover", "RustRover", "RustRover.app"),
    app("phpstorm", "PhpStorm", "PhpStorm.app"),
    app("rider", "Rider", "Rider.app"),
    Editor {
        bundle_command: "Contents/SharedSupport/bin/subl",
        new_window: &["-n"],
        ..app("subl", "Sublime Text", "Sublime Text.app")
    },
    app("kate", "Kate", "kate.app"),
    in_terminal("nvim", "Neovim"),
    in_terminal("vim", "Vim"),
    app("emacs", "Emacs", "Emacs.app"),
    in_terminal("hx", "Helix"),
    in_terminal("micro", "micro"),
    in_terminal("nano", "nano"),
    app("kiro", "Kiro", "Kiro.app"),
    app("antigravity", "Antigravity", "Antigravity.app"),
    app("studio", "Android Studio", "Android Studio.app"),
];

pub fn known(id: &str) -> Option<&'static Editor> {
    EDITORS.iter().find(|editor| editor.id == id)
}

/// The editor with this command. Unknown ones fall back to the first, as pins are a file
/// that anyone may edit and must never name an arbitrary program.
pub fn find(id: &str) -> &'static Editor {
    known(id).unwrap_or(&EDITORS[0])
}

/// What Enter opens a project with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Opener {
    Editor(&'static Editor),
    /// A new session in a terminal.
    Agent(&'static Agent),
    /// A command or an absolute path, on macOS also of an app. Has no arguments.
    Program(String),
}

/// As the GTK app stores it.
const AGENT: &str = "agent:";

impl Opener {
    /// How the settings name it.
    pub fn id(&self) -> String {
        match self {
            Self::Editor(editor) => editor.id.to_owned(),
            Self::Agent(agent) => format!("{AGENT}{}", agent.id),
            Self::Program(command) => command.clone(),
        }
    }

    pub fn name(&self) -> &str {
        match self {
            Self::Editor(editor) => editor.name,
            Self::Agent(agent) => agent.name,
            Self::Program(command) => {
                let path = Path::new(command);
                let is_app = |extension: &OsStr| {
                    extension == "app"
                        || (cfg!(windows)
                            && ["exe", "cmd", "bat"]
                                .iter()
                                .any(|known| extension.eq_ignore_ascii_case(known)))
                };
                let file = if path.extension().is_some_and(is_app) {
                    path.file_stem()
                } else {
                    path.file_name()
                };
                file.and_then(|name| name.to_str()).unwrap_or(command)
            }
        }
    }

    /// The one with this id, whether or not it is installed: a choice that does not work any
    /// more should say so. `None` if the user has left it out since. `agents` are all there are.
    pub fn named(id: &str, settings: &Settings, agents: &[&'static Agent]) -> Option<Self> {
        if let Some(id) = id.strip_prefix(AGENT) {
            let agent = agents.iter().find(|agent| agent.id == id)?;
            return settings.uses(agent).then_some(Self::Agent(agent));
        }
        if !settings.offers(id) {
            return None;
        }
        if let Some(editor) = known(id) {
            return Some(Self::Editor(editor));
        }
        let path = Path::new(id);
        let is_command = path.is_absolute() || path.file_name() == Some(OsStr::new(id));
        is_command.then(|| Self::Program(id.to_owned()))
    }

    /// What the user chose for this project, else for all, else the editor it was last seen
    /// in, else the first of those that are `installed`. `None` if there is nothing: a guess
    /// would only fail.
    pub fn choose(
        own: Option<&str>,
        last: &str,
        settings: &Settings,
        installed: &[&'static Editor],
        agents: &[&'static Agent],
    ) -> Option<Self> {
        let named = |id: &str| Self::named(id, settings, agents);
        let chosen = own.and_then(named);
        let chosen = chosen.or_else(|| settings.opener.as_deref().and_then(named));
        chosen.or_else(|| {
            let mut offered = installed.iter().filter(|editor| settings.offers(editor.id));
            let first = offered.clone().next();
            let editor = offered.find(|editor| editor.id == last).or(first);
            editor.map(|editor| Self::Editor(editor))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static AGENT: Agent = Agent {
        id: "claude",
        name: "Claude Code",
        resume: &[],
    };

    #[test]
    fn unknown_editors_never_become_commands() {
        assert_eq!(find("codium").name, "VSCodium");
        assert_eq!(find("/tmp/evil").id, "code");
        let settings = Settings::default();
        let choose = |installed: &[_]| Opener::choose(None, "/tmp/evil", &settings, installed, &[]);
        assert_eq!(choose(&[find("zed")]).unwrap().id(), "zed");
        // Nothing is installed, so nothing is promised.
        assert_eq!(choose(&[]), None);
    }

    #[test]
    fn the_closest_choice_wins() {
        let installed = ["codium", "zed"].map(find);
        let choose = |own, all: Option<&str>, last| {
            let settings = Settings {
                opener: all.map(str::to_owned),
                ..Settings::default()
            };
            let opener = Opener::choose(own, last, &settings, &installed, &[&AGENT]);
            opener.unwrap().id()
        };
        assert_eq!(choose(Some("subl"), Some("zed"), "codium"), "subl");
        assert_eq!(choose(None, Some("agent:claude"), "codium"), "agent:claude");
        assert_eq!(choose(None, None, "zed"), "zed");
        // What it was seen in is gone.
        assert_eq!(choose(None, None, "code"), "codium");
        // No such agent, and no command.
        assert_eq!(choose(Some("agent:x"), None, "zed"), "zed");
        assert_eq!(choose(Some("../evil"), None, "zed"), "zed");
    }

    #[test]
    fn what_the_user_left_out_is_not_used() {
        let settings = Settings {
            editors_off: vec!["zed".to_owned()],
            agents_off: vec!["claude".to_owned()],
            ..Settings::default()
        };
        let installed = ["zed", "codium"].map(find);
        for own in ["zed", "agent:claude"] {
            let opener = Opener::choose(Some(own), "zed", &settings, &installed, &[&AGENT]);
            assert_eq!(opener.unwrap().id(), "codium", "{own}");
        }
    }

    #[test]
    fn every_opener_is_found_again_by_its_id() {
        let settings = Settings::default();
        let agents = [&AGENT];
        let own = if cfg!(windows) {
            r"C:\opt\my editor"
        } else {
            "/opt/my editor"
        };
        for id in ["subl", "agent:claude", own, "ed"] {
            assert_eq!(Opener::named(id, &settings, &agents).unwrap().id(), id);
        }
        let own = Opener::named(own, &settings, &agents).unwrap();
        assert_eq!(own.name(), "my editor");
        let app = Opener::Program("/Applications/Nova.app".to_owned());
        assert_eq!(app.name(), "Nova");
        if cfg!(windows) {
            let program = Opener::Program(r"C:\opt\Cursor.EXE".to_owned());
            assert_eq!(program.name(), "Cursor");
            assert_eq!(Opener::named(r"..\evil", &settings, &agents), None);
        }
    }
}
