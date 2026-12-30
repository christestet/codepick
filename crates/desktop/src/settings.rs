//! What the user chose, shared by all views.

use std::sync::Arc;

use codepick_core::{Agent, Change, Error, Opener, Options, Preferences, Settings};
use codepick_system::TrayTexts;
use gpui::{AppContext, Context, EventEmitter, Keystroke, Task};

use crate::trace::{Failure, Operation};
use crate::wording;

/// The keys that work everywhere. Only on the main thread.
pub trait Keys {
    /// Listens for these instead of the ones before, which stay if that fails.
    fn set(&mut self, keys: Option<&str>) -> Result<(), Error>;
}

impl Keys for codepick_system::Shortcut {
    fn set(&mut self, keys: Option<&str>) -> Result<(), Error> {
        self.set(keys)
    }
}

/// The icon in the menu bar or panel. Only on the main thread.
pub trait TrayIcon {
    /// With this menu; `None` takes it away.
    fn show(&mut self, menu: Option<TrayTexts>) -> Result<(), Error>;
}

impl TrayIcon for codepick_system::Tray {
    fn show(&mut self, menu: Option<TrayTexts>) -> Result<(), Error> {
        self.show(menu)
    }
}

pub enum SettingsEvent {
    Changed(Change),
    Failed(Failure),
}

pub struct SettingsStore {
    preferences: Arc<dyn Preferences>,
    /// `None` if this Codepick does not stay to be called.
    keys: Option<Box<dyn Keys>>,
    /// The ones that work right now.
    listening: Option<String>,
    /// The same.
    icon: Option<Box<dyn TrayIcon>>,
    settings: Settings,
    options: Options,
    reading: Task<()>,
}

impl EventEmitter<SettingsEvent> for SettingsStore {}

impl SettingsStore {
    pub fn new(preferences: Arc<dyn Preferences>, keys: Option<Box<dyn Keys>>) -> Self {
        Self {
            settings: preferences.settings(),
            options: Options::default(),
            reading: Task::ready(()),
            preferences,
            keys,
            listening: None,
            icon: None,
        }
    }

    pub fn with_icon(mut self, icon: Option<Box<dyn TrayIcon>>) -> Self {
        self.icon = icon;
        self
    }

    /// Shows the icon if the user wants it. Not every desktop can, so this is no failure.
    pub fn show_icon(&mut self) {
        let operation = Operation::start("icon");
        let shown = operation.run(|| self.set_icon(self.settings.icon));
        // It was logged.
        operation.finish(shown).ok();
    }

    fn set_icon(&mut self, on: bool) -> Result<(), Error> {
        let of_desktop = self.options.shortcut_of_desktop.as_deref();
        let menu = on.then(|| wording::tray(self.listening.as_deref().or(of_desktop)));
        self.icon.as_mut().map_or(Ok(()), |icon| icon.show(menu))
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn options(&self) -> &Options {
        &self.options
    }

    /// Agents a session can begin with, the preferred one first.
    pub fn agents(&self) -> Vec<&'static Agent> {
        let installed = || self.options.installed.iter().copied();
        let preferred = self.settings.preferred(installed());
        let others = installed().filter(|agent| self.settings.uses(agent));
        let others = others.filter(|agent| Some(*agent) != preferred);
        preferred.into_iter().chain(others).collect()
    }

    /// What the user chose to open all projects with.
    pub fn opener(&self) -> Option<Opener> {
        Opener::named(
            self.settings.opener.as_deref()?,
            &self.settings,
            &self.options.agents,
        )
    }

    /// What projects can be opened with. The `chosen` one is always there, even if it is not
    /// installed any more.
    pub fn openers(&self, chosen: Option<&str>) -> Vec<Opener> {
        let editors = self.options.editors.iter();
        let editors = editors.filter(|editor| self.settings.offers(editor.id));
        let agents = self.agents().into_iter().map(Opener::Agent);
        let mut openers: Vec<_> = editors
            .map(|editor| Opener::Editor(editor))
            .chain(agents)
            .collect();
        let named = |id| Opener::named(id, &self.settings, &self.options.agents);
        let chosen = chosen.and_then(named);
        openers.extend(chosen.filter(|chosen| !openers.contains(chosen)));
        openers
    }

    /// Looks up what there is to choose from; programs come and go.
    pub fn look_around(&mut self, cx: &mut Context<Self>) {
        let preferences = self.preferences.clone();
        let reading = cx.background_spawn(async move { preferences.options() });
        self.reading = cx.spawn(async move |this, cx| {
            let options = reading.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| {
                let before = std::mem::replace(&mut this.options, options);
                if before.shortcut_of_desktop != this.options.shortcut_of_desktop {
                    this.renew_menu();
                }
                cx.notify();
            })
            .ok();
        });
    }

    /// Starts to listen for the user's keys.
    pub fn listen(&mut self) -> Result<(), Failure> {
        let operation = Operation::start("shortcut");
        let set = operation.run(|| self.set_keys(self.settings.shortcut.clone().as_deref()));
        operation.finish(set)
    }

    /// While the user presses new keys, the ones before must do nothing.
    pub fn pause_listening(&mut self) {
        if let Err(error) = self.set_keys(None) {
            tracing::warn!(%error, "the shortcut is still on");
        }
    }

    fn set_keys(&mut self, keys: Option<&str>) -> Result<(), Error> {
        if let Some(own) = &mut self.keys {
            own.set(keys)?;
            self.listening = keys.map(str::to_owned);
        }
        Ok(())
    }

    pub fn change(&mut self, change: Change, cx: &mut Context<Self>) {
        let operation = Operation::start("change setting");
        // Whether these work shows only when trying.
        let tried = operation.run(|| match &change {
            Change::Shortcut(keys) => self.set_keys(keys.as_deref()),
            Change::Icon(on) => self.set_icon(*on),
            _ => Ok(()),
        });
        if let Err(error) = tried {
            let failure = operation.failed(error);
            self.undo();
            cx.emit(SettingsEvent::Failed(failure));
            return;
        }
        let preferences = self.preferences.clone();
        let saving = cx.background_spawn(async move {
            let saved = operation.run(|| preferences.change(&change));
            operation.finish(saved.map(|()| change))
        });
        cx.spawn(async move |this, cx| {
            let saved = saving.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| {
                this.settings = this.preferences.settings();
                match saved {
                    Ok(change) => {
                        match &change {
                            Change::StartAtLogin(on) => this.options.starts_at_login = *on,
                            Change::Hide {
                                project,
                                hidden: false,
                            } => this.options.hidden.retain(|other| other != project),
                            // It may be one that was not offered.
                            Change::SearchIn { on: true, .. } => this.look_around(cx),
                            Change::Language(_) => this.speak(),
                            Change::Shortcut(_) => this.renew_menu(),
                            _ => {}
                        }
                        cx.emit(SettingsEvent::Changed(change));
                    }
                    Err(failure) => {
                        this.undo();
                        cx.emit(SettingsEvent::Failed(failure));
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn speak(&mut self) {
        let of_system = self.preferences.languages();
        wording::speak(self.settings.language.as_deref(), &of_system);
        self.renew_menu();
    }

    fn renew_menu(&mut self) {
        if let Err(error) = self.set_icon(self.settings.icon) {
            tracing::warn!(%error, "the menu of the icon is as before");
        }
    }

    /// Back to what is stored, after a try that led nowhere.
    fn undo(&mut self) {
        self.listen_again();
        if let Err(error) = self.set_icon(self.settings.icon) {
            tracing::warn!(%error, "the icon is not as before");
        }
    }

    /// The keys of before, after others were pressed or tried.
    pub fn listen_again(&mut self) {
        if let Err(error) = self.set_keys(self.settings.shortcut.clone().as_deref()) {
            tracing::warn!(%error, "the shortcut before is lost");
        }
    }
}

/// Pressed keys in the form of [`Settings::shortcut`]. `place` is the name of the last key
/// by its place, if that is what counts.
pub fn keys_of(pressed: &Keystroke, place: Option<&str>) -> String {
    let held = &pressed.modifiers;
    let mut keys = String::new();
    for (is_held, name) in [
        (held.control, "Ctrl+"),
        (held.alt, "Alt+"),
        (held.shift, "Shift+"),
        (held.platform, "Super+"),
    ] {
        if is_held {
            keys += name;
        }
    }
    let key = pressed.key.to_uppercase();
    keys += &key;
    let writes = pressed.key.chars().count() == 1;
    if let Some(place) = place.filter(|_| writes)
        && place != format!("Key{key}")
        && place != format!("Digit{key}")
    {
        keys += "@";
        keys += place;
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressed_keys_name_their_place_only_if_it_matters() {
        let keys =
            |pressed: &'static str, place| keys_of(&Keystroke::parse(pressed).unwrap(), place);
        assert_eq!(keys("ctrl-alt-o", Some("KeyO")), "Ctrl+Alt+O");
        assert_eq!(keys("ctrl-alt-z", Some("KeyY")), "Ctrl+Alt+Z@KeyY");
        assert_eq!(keys("ctrl-alt-z", None), "Ctrl+Alt+Z");
        assert_eq!(keys("cmd-shift-1", Some("Digit1")), "Shift+Super+1");
        assert_eq!(keys("ctrl-ö", Some("Semicolon")), "Ctrl+Ö@Semicolon");
        assert_eq!(keys("alt-space", None), "Alt+SPACE");
    }
}
