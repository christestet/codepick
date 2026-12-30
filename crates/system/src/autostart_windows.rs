//! Starting Codepick at login, in the background. Windows starts what is in a list in the
//! registry, and has a second list of what the user turned off in the Task Manager.

use codepick_core::Error;
use windows_registry::{CURRENT_USER, Result};

/// Tells the program not to open its window.
pub const IN_BACKGROUND: &str = "--background";
const NAME: &str = "Codepick";
const VERSION: &str = r"Software\Microsoft\Windows\CurrentVersion";

pub fn is_on() -> bool {
    is_on_below(VERSION)
}

pub fn set(on: bool) -> std::result::Result<(), Error> {
    let failed = |reason: String| Error::AutostartFailed { reason };
    let program = std::env::current_exe().map_err(|error| failed(error.to_string()))?;
    let program = program
        .to_str()
        .ok_or_else(|| failed("the program is in a folder with a strange name".to_owned()))?;
    let command = on.then(|| format!("\"{program}\" {IN_BACKGROUND}"));
    set_below(VERSION, command.as_deref()).map_err(|error| failed(error.to_string()))
}

fn started(version: &str) -> String {
    format!(r"{version}\Run")
}

fn turned_off(version: &str) -> String {
    format!(r"{version}\Explorer\StartupApproved\Run")
}

fn is_on_below(version: &str) -> bool {
    let is_there = CURRENT_USER
        .open(started(version))
        .and_then(|list| list.get_string(NAME))
        .is_ok();
    // The first byte is odd if it is off.
    let is_off = CURRENT_USER
        .open(turned_off(version))
        .and_then(|list| list.get_value(NAME))
        .is_ok_and(|value| value.first().is_some_and(|byte| byte & 1 == 1));
    is_there && !is_off
}

fn set_below(version: &str, command: Option<&str>) -> Result<()> {
    let list = CURRENT_USER.create(started(version))?;
    match command {
        Some(command) => {
            list.set_string(NAME, command)?;
            remove(&turned_off(version))
        }
        None => remove(&started(version)),
    }
}

fn remove(list: &str) -> Result<()> {
    let list = CURRENT_USER.options().read().write().create().open(list)?;
    if list.get_type(NAME).is_err() {
        return Ok(());
    }
    list.remove_value(NAME)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows_registry::Type;

    /// A part of the registry that is gone afterwards.
    struct Place(String);

    impl Drop for Place {
        fn drop(&mut self) {
            CURRENT_USER.remove_tree(&self.0).ok();
        }
    }

    #[test]
    fn it_can_be_turned_on_and_off_twice() {
        let place = Place(format!(r"Software\Codepick-Test-{}", std::process::id()));
        let version = &place.0;
        assert!(!is_on_below(version));
        for _ in 0..2 {
            set_below(version, Some(r#""C:\a b\codepick.exe" --background"#)).unwrap();
            assert!(is_on_below(version));
        }
        // By the user in the Task Manager.
        let list = CURRENT_USER.create(turned_off(version)).unwrap();
        list.set_bytes(NAME, Type::Bytes, &[3, 0, 0, 0]).unwrap();
        assert!(!is_on_below(version));
        set_below(version, Some("x")).unwrap();
        assert!(is_on_below(version));
        for _ in 0..2 {
            set_below(version, None).unwrap();
            assert!(!is_on_below(version));
        }
    }
}
