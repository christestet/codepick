//! The settings page, by keys.

use codepick_core::{Change, Settings};

use super::*;
use crate::wording;

impl Window<'_> {
    fn chosen(&self) -> Settings {
        self.computer.settings.lock().unwrap().clone()
    }

    fn keys(&self) -> Option<String> {
        self.computer.keys.lock().unwrap().clone()
    }

    /// Goes to the row with this title.
    pub(super) fn go_to(&mut self, title: &str) {
        for _ in 0..30 {
            let selected = self.palette.read_with(self.cx, |palette, cx| {
                match palette.page.as_ref().map(|page| &page.view) {
                    Some(PageView::Settings(view)) => view.read(cx).selected_title(cx),
                    _ => panic!("the settings are not open"),
                }
            });
            if selected == title {
                return;
            }
            self.press("down");
        }
        panic!("no setting {title:?}");
    }

    fn is_capturing(&self) -> bool {
        self.palette.read_with(self.cx, |palette, cx| {
            let page = palette.page.as_ref().map(|page| &page.view);
            matches!(page, Some(PageView::Settings(view)) if view.read(cx).is_capturing())
        })
    }
}

#[gpui::test]
fn arrows_choose_and_count_at_once(cx: &mut TestAppContext) {
    let mut window = Window::open(with_sessions(), cx);
    window.press("secondary-,");
    window.go_to(wording::texts().start_at_login);
    window.press("right");
    assert!(window.computer.options().starts_at_login);
    window.go_to(wording::texts().icon);
    window.press("left");
    assert!(!*window.computer.icon.lock().unwrap());
    window.press("right");
    assert!(*window.computer.icon.lock().unwrap());
    window.go_to(wording::texts().preferred_agent);
    window.press("right");
    assert_eq!(window.chosen().agent.as_deref(), Some("agent"));
    // There is nothing beyond the last one.
    window.press("right");
    assert_eq!(window.chosen().agent.as_deref(), Some("agent"));
    window.press("left");
    assert_eq!(window.chosen().agent, None);
    window.go_to(wording::texts().terminal);
    for expected in [Some("one"), Some("two"), None] {
        window.press("enter");
        assert_eq!(window.chosen().terminal.as_deref(), expected);
    }
    window.press("escape");
    assert!(!window.page_is_open());
    window.write("not");
    assert_eq!(window.hits(), ["notes"]);
}

#[gpui::test]
fn details_of_notices_are_there_only_if_there_are_any(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-,");
    window.go_to(wording::texts().notify_waiting);
    window.press("left");
    assert!(!window.chosen().notify_waiting && window.chosen().notify_review);
    window.press("up");
    window.press("left");
    assert!(!window.chosen().notify);
    // The next row is now where to search.
    window.press("down");
    window.press("left");
    assert!(!window.chosen().from_sessions);
}

#[gpui::test]
fn another_language_counts_at_once(cx: &mut TestAppContext) {
    let mut window = Window::open(with_history(), cx);
    window.press("secondary-,");
    window.go_to("Language");
    window.press("right");
    window.press("right");
    assert_eq!(window.chosen().language.as_deref(), Some("de"));
    // The page itself, and what a search goes by.
    window.go_to("Sprache");
    window.press("escape");
    window.write("neuer agenten-commit");
    assert_eq!(window.hits(), ["signal"]);
    window.press("secondary-,");
    window.go_to("Sprache");
    window.press("left");
    window.press("left");
    assert_eq!(window.chosen().language, None);
    window.go_to("Language");
}

#[gpui::test]
fn an_icon_the_desktop_cannot_show_is_not_chosen(cx: &mut TestAppContext) {
    let computer = Computer {
        no_panel: true,
        settings: Mutex::new(Settings {
            icon: false,
            ..Settings::default()
        }),
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-,");
    window.go_to(wording::texts().icon);
    window.press("right");
    let notice = window.notice().unwrap();
    assert!(notice.starts_with("This desktop shows no such icons · #"));
    assert!(!window.chosen().icon);
}

#[gpui::test]
fn an_agent_left_out_disappears_from_the_list(cx: &mut TestAppContext) {
    let mut window = Window::open(with_sessions(), cx);
    let sessions = |window: &Window| {
        window.store.read_with(window.cx, |store, _| {
            store.items().iter().filter(|i| i.session.is_some()).count()
        })
    };
    assert_eq!(sessions(&window), 1);
    // The last row, from above.
    window.press("secondary-,");
    window.press("up");
    window.press("left");
    assert_eq!(window.chosen().agents_off, ["agent"]);
    assert_eq!(sessions(&window), 0);
    window.press("right");
    assert_eq!(sessions(&window), 1);
}

#[gpui::test]
fn pressed_keys_become_the_shortcut_whatever_they_mean(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    assert_eq!(window.keys().as_deref(), Some("Ctrl+Alt+O"));
    window.press("secondary-,");
    window.press("enter");
    // Otherwise the keys that are in use could not be pressed.
    assert_eq!((window.is_capturing(), window.keys()), (true, None));
    // Would quit.
    window.press("ctrl-alt-q");
    assert!(!window.is_capturing());
    assert_eq!(window.keys().as_deref(), Some("Ctrl+Alt+Q"));
    assert_eq!(window.chosen().shortcut, window.keys());
    // The three choices are off, the usual one, and the own one.
    window.press("left");
    assert_eq!(window.keys().as_deref(), Some("Ctrl+Alt+O"));
    window.press("left");
    assert_eq!((window.keys(), window.chosen().shortcut), (None, None));
}

#[gpui::test]
fn the_menu_of_the_icon_names_the_keys_that_work(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    let menu = |window: &Window| window.computer.menu.lock().unwrap().clone();
    let held = if cfg!(target_os = "macos") {
        "Super"
    } else {
        "Ctrl"
    };
    let expected = |search: &str| {
        [
            format!("Search projects …: {search}"),
            format!("Settings …: {held}+,"),
            format!("Quit Codepick: {held}+Q"),
        ]
    };
    assert_eq!(menu(&window), expected("Ctrl+Alt+O"));
    window.press("secondary-,");
    window.press("enter");
    window.press("ctrl-alt-j");
    assert_eq!(menu(&window), expected("Ctrl+Alt+J"));
    // One that cannot be used is not promised.
    window.press("enter");
    window.press("x");
    assert_eq!(menu(&window), expected("Ctrl+Alt+J"));
    window.press("left");
    window.press("left");
    assert_eq!(menu(&window), expected(""));
}

#[gpui::test]
fn a_shortcut_that_does_not_work_changes_nothing(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-,");
    window.press("enter");
    window.press("x");
    let notice = window.notice().unwrap();
    assert!(
        notice.starts_with("“X” cannot be a shortcut · #"),
        "{notice}"
    );
    // Changed one's mind, once with Esc and once by closing the window.
    window.press("enter");
    window.press("escape");
    assert!(window.page_is_open() && !window.is_capturing());
    assert_eq!(window.keys().as_deref(), Some("Ctrl+Alt+O"));
    window.press("enter");
    assert_eq!(window.keys(), None);
    let Window {
        computer,
        palette,
        cx,
        ..
    } = window;
    drop(palette);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    let keys = computer.keys.lock().unwrap().clone();
    assert_eq!(keys.as_deref(), Some("Ctrl+Alt+O"));
}

#[gpui::test]
fn what_cannot_be_saved_is_told_and_undone(cx: &mut TestAppContext) {
    let computer = Computer {
        notes_are_locked: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-,");
    window.press("left");
    let notice = window.notice().unwrap();
    assert!(
        notice.starts_with("This could not be saved · #"),
        "{notice}"
    );
    assert_eq!(window.keys().as_deref(), Some("Ctrl+Alt+O"));
}

#[gpui::test]
fn keys_the_user_bound_in_the_desktop_are_named(cx: &mut TestAppContext) {
    let computer = Computer {
        keys_of_desktop: true,
        bound: Mutex::new(Some("Ctrl+Alt+P".to_owned())),
        settings: Mutex::new(Settings {
            shortcut: None,
            ..Settings::default()
        }),
        ..three()
    };
    let mut window = Window::open(computer, cx);
    let search = |window: &Window| window.computer.menu.lock().unwrap()[0].clone();
    assert_eq!(search(&window), "Search projects …: Ctrl+Alt+P");
    // Bound to others meanwhile.
    *window.computer.bound.lock().unwrap() = Some("Super+C".to_owned());
    window.press("secondary-,");
    assert_eq!(search(&window), "Search projects …: Super+C");
}

#[gpui::test]
fn where_the_desktop_has_the_keys_there_is_nothing_to_press(cx: &mut TestAppContext) {
    let computer = Computer {
        keys_of_desktop: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-,");
    window.press("enter right left secondary-r");
    assert!(!window.is_capturing());
    assert_eq!(window.chosen(), Settings::default());
    // The rest works all the same.
    window.press("down");
    window.press("enter");
    assert!(window.computer.options().starts_at_login);
    let change = Change::StartAtLogin(false);
    window.computer.change(&change).unwrap();
}

#[gpui::test]
fn a_folder_that_is_searched_brings_its_projects(cx: &mut TestAppContext) {
    let computer = Computer {
        on_disk: vec!["attic", "barn"],
        ..three()
    };
    let mut window = Window::open(computer, cx);
    let before = window.hits();
    window.press("secondary-,");
    window.go_to("/disk");
    window.press("right");
    assert_eq!(window.chosen().roots, [PathBuf::from("/disk")]);
    let expected = [&*before, &["attic".to_owned(), "barn".to_owned()]].concat();
    assert_eq!(window.hits(), expected);
    window.press("left");
    assert_eq!(window.hits(), before);
}

#[gpui::test]
fn any_other_folder_can_be_chosen(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-,");
    window.go_to(wording::texts().other_folder);
    // Changed one's mind first.
    window.press("enter");
    window.cx.simulate_path_prompt_response(|_| None);
    window.cx.run_until_parked();
    assert!(window.chosen().roots.is_empty());
    window.press("enter");
    window.cx.simulate_path_prompt_response(|options| {
        assert!(options.directories && !options.files);
        Some(vec!["/else/where".into()])
    });
    window.cx.run_until_parked();
    assert_eq!(window.chosen().roots, [PathBuf::from("/else/where")]);
}

#[gpui::test]
fn a_hidden_project_is_away_until_the_settings_bring_it_back(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    let before = window.hits();
    window.press("down");
    window.press("secondary-shift-h");
    assert_eq!(window.hits(), [&before[..1], &before[2..]].concat());
    assert!(window.notice().unwrap().starts_with("Hidden."));
    // The next one takes its place.
    let selected = window
        .palette
        .read_with(window.cx, |palette, _| palette.selected().unwrap());
    assert_eq!(selected.name, before[2]);
    // The last row, from above.
    window.press("secondary-,");
    window.press("up");
    window.press("enter");
    assert_eq!(window.hits(), before);
    window.press("escape");
    assert!(!window.page_is_open());
}

#[gpui::test]
fn a_pinned_project_cannot_be_hidden(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    let before = window.hits();
    window.press("secondary-p");
    let pinned = window.hits();
    let position = pinned.iter().position(|name| *name == before[0]).unwrap();
    for _ in 0..position {
        window.press("down");
    }
    window.press("secondary-shift-h");
    assert_eq!(window.notice().as_deref(), Some("Unpin it first"));
    assert_eq!(window.hits(), pinned);
}
