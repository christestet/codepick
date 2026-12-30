//! Starting Codepick at login, in the background. The file for it is all there is to know:
//! if it exists, Codepick starts.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use codepick_core::Error;

/// Tells the program not to open its window.
pub const IN_BACKGROUND: &str = "--background";
const ID: &str = "io.codepick.Desktop";

pub fn is_on() -> bool {
    file().is_some_and(|file| file.exists())
}

pub fn set(on: bool) -> Result<(), Error> {
    let changed = file()
        .ok_or_else(|| io::Error::from(io::ErrorKind::Unsupported))
        .and_then(|file| if on { write(&file) } else { remove(&file) });
    changed.map_err(|error| Error::AutostartFailed {
        reason: error.to_string(),
    })
}

fn file() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        let agents = env::home_dir()?.join("Library/LaunchAgents");
        Some(agents.join(format!("{ID}.plist")))
    } else if cfg!(unix) {
        let config = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| Some(env::home_dir()?.join(".config")))?;
        Some(config.join("autostart").join(format!("{ID}.desktop")))
    } else {
        None
    }
}

fn write(file: &Path) -> io::Result<()> {
    let program = env::current_exe()?;
    let program = program
        .to_str()
        .ok_or_else(|| io::Error::other("the program is in a folder with a strange name"))?;
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)?;
    }
    fs::write(
        file,
        if cfg!(target_os = "macos") {
            launch_agent(program)
        } else {
            desktop_entry(program)
        },
    )
}

fn remove(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn launch_agent(program: &str) -> String {
    let program = program
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>{ID}</string>
	<key>ProgramArguments</key>
	<array>
		<string>{program}</string>
		<string>{IN_BACKGROUND}</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
	<key>ProcessType</key>
	<string>Interactive</string>
</dict>
</plist>
"#
    )
}

/// Desktop entries quote like a shell inside of a string with escapes, and know `%` as well.
fn desktop_entry(program: &str) -> String {
    let mut quoted = String::new();
    for c in program.chars() {
        match c {
            '\\' => quoted += r"\\\\",
            '"' | '`' | '$' => quoted.extend([r"\\", c.encode_utf8(&mut [0; 4])]),
            '%' => quoted += "%%",
            c => quoted.push(c),
        }
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Codepick\n\
         Exec=\"{quoted}\" {IN_BACKGROUND}\nIcon=io.codepick.Launcher\nTerminal=false\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_can_be_turned_on_and_off_twice() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("new/folder/entry");
        for _ in 0..2 {
            write(&file).unwrap();
        }
        let text = fs::read_to_string(&file).unwrap();
        assert!(text.contains(IN_BACKGROUND));
        for _ in 0..2 {
            remove(&file).unwrap();
        }
        assert!(!file.exists());
    }

    #[test]
    fn strange_folders_stay_one_word() {
        let entry = desktop_entry("/a b/50%/$x/c\\d");
        let line = r#"Exec="/a b/50%%/\\$x/c\\\\d" --background"#;
        assert!(entry.contains(line), "{entry}");
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_understands_the_file() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("entry.plist");
        fs::write(&file, launch_agent("/a & b/<c>")).unwrap();
        let read = std::process::Command::new("plutil")
            .args(["-extract", "ProgramArguments.0", "raw", "-o", "-"])
            .arg(&file)
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&read.stdout).trim(), "/a & b/<c>");
    }
}
