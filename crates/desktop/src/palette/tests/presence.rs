//! The window comes and goes while the program stays.

use std::sync::atomic::{AtomicUsize, Ordering};

use codepick_system::Call;

use super::*;
use crate::presence::{Presence, Wish};
use crate::trace::Failure;

struct Background<'a> {
    computer: Arc<Computer>,
    presence: Entity<Presence>,
    cx: &'a mut TestAppContext,
}

impl<'a> Background<'a> {
    fn start(computer: Computer, failure: Option<Failure>, cx: &'a mut TestAppContext) -> Self {
        Log::shared();
        cx.update(app::init);
        let computer = Arc::new(computer);
        let services = services(&computer);
        let store = cx.new(|cx| ProjectStore::new(services, cx));
        let settings = cx.new(|_| settings_store(&computer));
        let presence = cx.new(|_| Presence::new(store, settings, failure, |_| {}));
        presence.update(cx, |presence, cx| presence.show(None, cx));
        cx.run_until_parked();
        Self {
            computer,
            presence,
            cx,
        }
    }

    fn wish(&mut self, wish: Wish) {
        self.presence
            .update(self.cx, |presence, cx| presence.fulfil(wish, cx));
        self.cx.run_until_parked();
    }

    fn windows(&self) -> usize {
        self.cx.windows().len()
    }

    fn press(&mut self, keys: &str) {
        let window = self.cx.windows()[0];
        let secondary = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        self.cx
            .simulate_keystrokes(window, &keys.replace("secondary", secondary));
        self.cx.run_until_parked();
    }

    fn palette<T>(&mut self, read: impl FnOnce(&Palette, &gpui::App) -> T) -> T {
        let window = self.cx.windows()[0].downcast::<Palette>().unwrap();
        window
            .update(self.cx, |palette, _, cx| read(palette, cx))
            .unwrap()
    }
}

#[gpui::test]
fn closing_leaves_it_in_the_background_until_it_is_called(cx: &mut TestAppContext) {
    let mut codepick = Background::start(three(), None, cx);
    for wish in [
        Wish::Shortcut,
        Wish::Reopen,
        Wish::Call(Call::Show { token: None }),
    ] {
        assert_eq!(codepick.windows(), 1);
        codepick.press("s i g escape");
        assert_eq!(codepick.windows(), 0);
        codepick.wish(wish);
        // A new window, with nothing left in the search field.
        assert_eq!(codepick.palette(|palette, _| palette.results.len()), 3);
    }
    // Opening a project is a way to be done, too.
    codepick.press("enter");
    assert_eq!(codepick.windows(), 0);
    assert_eq!(codepick.computer.opened.lock().unwrap().len(), 1);
}

#[gpui::test]
fn there_is_never_more_than_one_window(cx: &mut TestAppContext) {
    let mut codepick = Background::start(three(), None, cx);
    codepick.wish(Wish::Reopen);
    codepick.wish(Wish::Call(Call::Show { token: None }));
    assert_eq!(codepick.windows(), 1);
    // The shortcut takes it away if it is in front.
    codepick.wish(Wish::Shortcut);
    assert_eq!(codepick.windows(), 0);
    // Pressed twice before the window is there.
    codepick.presence.update(codepick.cx, |presence, cx| {
        presence.fulfil(Wish::Reopen, cx);
        presence.fulfil(Wish::Reopen, cx);
    });
    codepick.cx.run_until_parked();
    assert_eq!(codepick.windows(), 1);
}

#[gpui::test]
fn a_window_closed_by_the_desktop_comes_back(cx: &mut TestAppContext) {
    let mut codepick = Background::start(three(), None, cx);
    codepick.cx.windows()[0]
        .update(codepick.cx, |_, window, _| window.remove_window())
        .unwrap();
    codepick.cx.run_until_parked();
    assert_eq!(codepick.windows(), 0);
    codepick.wish(Wish::Shortcut);
    assert_eq!(codepick.windows(), 1);
}

#[gpui::test]
fn a_summary_outlives_the_window(cx: &mut TestAppContext) {
    let mut codepick = Background::start(with_history(), None, cx);
    codepick.press("down secondary-b");
    // The window closes before the agent gets to answer.
    let window = codepick.cx.windows()[0];
    let summarize = if cfg!(target_os = "macos") {
        "cmd-r"
    } else {
        "ctrl-r"
    };
    for key in [summarize, "escape", "escape"] {
        let key = gpui::Keystroke::parse(key).unwrap();
        window
            .update(codepick.cx, |_, window, cx| {
                window.dispatch_keystroke(key, cx)
            })
            .unwrap();
    }
    assert_eq!(codepick.windows(), 0);
    codepick.cx.run_until_parked();
    codepick.wish(Wish::Shortcut);
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 1);
    let step = codepick.palette(|palette, cx| {
        let store = palette.store.read(cx);
        store.items()[1].next_step().map(str::to_owned)
    });
    assert_eq!(step.as_deref(), Some("Test the search"));
}

#[gpui::test]
fn the_first_window_says_what_went_wrong_before(cx: &mut TestAppContext) {
    let failure = Failure {
        error: Error::ShortcutUnavailable {
            keys: "Ctrl+Alt+O".to_owned(),
            reason: "taken".to_owned(),
        },
        operation: 7,
    };
    let mut codepick = Background::start(three(), Some(failure), cx);
    let notice = codepick.palette(|palette, _| palette.notice.clone().unwrap());
    let text = "Ctrl+Alt+O is not available, another program may use it · #7";
    assert_eq!(&*notice, text);
}

/// Without a background to stay in, closing the window ends the program.
#[gpui::test]
fn what_closing_means_is_decided_outside(cx: &mut TestAppContext) {
    static CLOSED: AtomicUsize = AtomicUsize::new(0);
    cx.update(app::init);
    let computer = Arc::new(three());
    let settings = cx.new(|_| settings_store(&computer));
    let services = services(&computer);
    let store = cx.new(|cx| ProjectStore::new(services, cx));
    let presence = cx.new(|_| {
        Presence::new(store, settings, None, |_| {
            CLOSED.fetch_add(1, Ordering::Relaxed);
        })
    });
    presence.update(cx, |presence, cx| presence.show(None, cx));
    cx.run_until_parked();
    cx.simulate_keystrokes(cx.windows()[0], "escape");
    cx.run_until_parked();
    assert_eq!(CLOSED.load(Ordering::Relaxed), 1);
}
