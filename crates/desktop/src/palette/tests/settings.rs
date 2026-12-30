//! The settings page, by keys.

use codepick_core::{Change, Settings};

use super::*;

impl Window<'_> {
    fn chosen(&self) -> Settings {
        self.computer.settings.lock().unwrap().clone()
    }

    fn keys(&self) -> Option<String> {
        self.computer.keys.lock().unwrap().clone()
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
    // Below the shortcut and the start at login: who summarizes, then the terminal.
    window.press("down");
    window.press("right");
    assert!(window.computer.options().starts_at_login);
    window.press("down");
    window.press("right");
    assert_eq!(window.chosen().agent.as_deref(), Some("agent"));
    // There is nothing beyond the last one.
    window.press("right");
    assert_eq!(window.chosen().agent.as_deref(), Some("agent"));
    window.press("left");
    assert_eq!(window.chosen().agent, None);
    window.press("down");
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
