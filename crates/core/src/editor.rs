/// An editor Codepick can start. Adding one is one entry in [`EDITORS`].
#[derive(Debug, PartialEq, Eq)]
pub struct Editor {
    /// Its command, and how the history and the pins name it.
    pub id: &'static str,
    pub name: &'static str,
    /// The application on macOS, where the command is rarely in PATH, and the command inside.
    pub bundle: &'static str,
    pub bundle_command: &'static str,
    pub reuse_window: &'static [&'static str],
    pub new_window: &'static [&'static str],
}

const fn vscode(
    id: &'static str,
    name: &'static str,
    bundle: &'static str,
    bundle_command: &'static str,
) -> Editor {
    Editor {
        id,
        name,
        bundle,
        bundle_command,
        reuse_window: &["--reuse-window"],
        new_window: &["--new-window"],
    }
}

pub const EDITORS: &[Editor] = &[
    vscode(
        "code",
        "VS Code",
        "Visual Studio Code.app",
        "Contents/Resources/app/bin/code",
    ),
    vscode(
        "code-insiders",
        "VS Code Insiders",
        "Visual Studio Code - Insiders.app",
        "Contents/Resources/app/bin/code",
    ),
    vscode(
        "codium",
        "VSCodium",
        "VSCodium.app",
        "Contents/Resources/app/bin/codium",
    ),
    vscode(
        "code-oss",
        "Code OSS",
        "Code - OSS.app",
        "Contents/Resources/app/bin/code-oss",
    ),
];

/// The editor with this command. Unknown ones fall back to the first, as pins are a file
/// that anyone may edit and must never name an arbitrary program.
pub fn find(id: &str) -> &'static Editor {
    EDITORS
        .iter()
        .find(|editor| editor.id == id)
        .unwrap_or(&EDITORS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_editors_never_become_commands() {
        assert_eq!(find("codium").name, "VSCodium");
        assert_eq!(find("/tmp/evil").id, "code");
    }
}
