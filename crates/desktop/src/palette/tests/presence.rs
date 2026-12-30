//! The window comes and goes while the program stays.

use std::sync::atomic::{AtomicUsize, Ordering};

use codepick_core::Change;
use codepick_system::{Call, Picked};
use gpui::{SystemNotification, SystemNotificationResponse};
use std::time::Duration;

use super::*;
use crate::presence::{Presence, Wish};
use crate::trace::Failure;
use crate::watch::{Pace, Watch};

const PACE: Pace = Pace {
    first: Duration::from_secs(60),
    then: Duration::from_secs(600),
};

struct Background<'a> {
    computer: Arc<Computer>,
    presence: Entity<Presence>,
    _watch: Entity<Watch>,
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
        let presence = cx.new(|_| Presence::new(store.clone(), settings, failure, |_| {}));
        let watch = cx.new(|cx| {
            let presence = presence.clone();
            let visit = move |place, cx: &mut gpui::App| {
                presence.update(cx, |presence, cx| presence.fulfil(Wish::Visit(place), cx));
            };
            Watch::new(store, PACE, visit, cx)
        });
        presence.update(cx, |presence, cx| presence.show(None, cx));
        cx.run_until_parked();
        Self {
            computer,
            presence,
            _watch: watch,
            cx,
        }
    }

    /// Lets time go by until it has looked again.
    fn wait(&mut self) {
        self.cx.executor().advance_clock(PACE.then);
        self.cx.run_until_parked();
    }

    fn notices(&self) -> Vec<SystemNotification> {
        self.cx.shown_system_notifications()
    }

    fn answer(&mut self, tag: &str) {
        self.cx
            .simulate_system_notification_response(SystemNotificationResponse {
                tag: tag.to_owned().into(),
                action_id: None,
            });
        self.cx.run_until_parked();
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
fn the_icon_brings_the_window_and_the_settings(cx: &mut TestAppContext) {
    let mut codepick = Background::start(three(), None, cx);
    assert!(*codepick.computer.icon.lock().unwrap());
    codepick.press("escape");
    codepick.wish(Wish::Tray(Picked::Open { token: None }));
    assert_eq!(codepick.windows(), 1);
    assert!(codepick.palette(|palette, _| palette.page.is_none()));
    // Whatever is open, or without a window.
    for keys in ["secondary-k", "escape escape"] {
        codepick.press(keys);
        codepick.wish(Wish::Tray(Picked::Settings));
        assert_eq!(codepick.windows(), 1);
        assert!(codepick.palette(|palette, _| {
            let page = palette.page.as_ref().map(|page| &page.view);
            palette.menu.is_none() && matches!(page, Some(PageView::Settings(_)))
        }));
    }
}

/// An agent waits in `signal` since a quarter of an hour. `atlas` is quiet.
fn with_question() -> Computer {
    let question = session("s", 900, "Build it", "Which colour?");
    Computer {
        sessions: [("signal", vec![question])].into(),
        ..three()
    }
}

#[gpui::test]
fn a_waiting_agent_is_told_once_and_leads_to_its_session(cx: &mut TestAppContext) {
    let computer = with_question();
    // It is known already.
    let known = ["", "/work/signal"].map(|path| ((path.into(), "since"), "1".to_owned()));
    computer.claims.lock().unwrap().extend(known);
    let mut codepick = Background::start(computer, None, cx);
    codepick.press("escape");
    assert_eq!(codepick.windows(), 0);
    codepick.wait();
    codepick.wait();
    let notices = codepick.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].title, "Agent is waiting for an answer");
    assert_eq!(notices[0].body, "signal: Build it");
    assert_eq!(notices[0].actions[0].label, "Show session");
    codepick.answer("waiting /work/signal");
    assert_eq!(codepick.windows(), 1);
    let shown = codepick.palette(|palette, cx| match &palette.page.as_ref()?.view {
        PageView::Sessions(view) => view.read(cx).selected().map(|session| session.id.clone()),
        _ => None,
    });
    assert_eq!(shown.as_deref(), Some("s"));
    // Continues that session, not one of the first project in the list.
    codepick.press("enter");
    let resumed = codepick.computer.resumed.lock().unwrap().clone();
    assert_eq!(resumed, [("signal".to_owned(), "s".to_owned())]);
}

#[gpui::test]
fn a_request_for_permission_is_told_soon(cx: &mut TestAppContext) {
    let mut asking = session("s", 61, "Build it", "I will run the tests.");
    asking.permission = true;
    let computer = Computer {
        sessions: [("signal", vec![asking])].into(),
        ..three()
    };
    let mut codepick = Background::start(computer, None, cx);
    let pass = |codepick: &mut Background, seconds| {
        let executor = codepick.cx.executor();
        executor.advance_clock(Duration::from_secs(seconds));
        codepick.cx.run_until_parked();
        codepick.notices().len()
    };
    // The first look only takes stock, and the next one is ten minutes away.
    let before = pass(&mut codepick, 60);
    let mut claims = codepick.computer.claims.lock().unwrap();
    claims.retain(|(_, kind), _| *kind == "since");
    drop(claims);
    codepick.wish(Wish::Call(Call::News));
    assert_eq!(codepick.windows(), 1);
    assert_eq!(pass(&mut codepick, 59), before);
    assert_eq!(pass(&mut codepick, 3), before + 1);
    let notices = codepick.notices();
    assert_eq!(notices[before].title, "Agent asks for permission");
}

#[gpui::test]
fn an_old_note_is_doubted_and_can_be_changed_at_once(cx: &mut TestAppContext) {
    let computer = with_question();
    let old = unix_now() - 30 * 86_400;
    let memo = Memo::new("ask Anna", Default::default(), old);
    computer.set_memo(Path::new("/work/signal"), &memo).unwrap();
    let off = Change::NotifyAbout {
        kind: codepick_core::notices::Kind::Waiting,
        on: false,
    };
    computer.change(&off).unwrap();
    let known = ["", "/work/signal"].map(|path| ((path.into(), "since"), "1".to_owned()));
    computer.claims.lock().unwrap().extend(known);
    let mut codepick = Background::start(computer, None, cx);
    codepick.press("escape");
    codepick.wait();
    let notices = codepick.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].title, "Is your note on signal still right?");
    assert_eq!(
        notices[0].body,
        "“ask Anna” · written 30 days ago, much has happened since."
    );
    codepick.answer("note /work/signal");
    codepick.press("backspace enter");
    let memo = codepick.computer.memo(Path::new("/work/signal")).unwrap();
    assert_eq!(memo.text, "ask Ann");
    assert!(memo.at > old);
}

#[gpui::test]
fn the_first_look_says_hello_and_nothing_else(cx: &mut TestAppContext) {
    let mut codepick = Background::start(with_question(), None, cx);
    codepick.wait();
    codepick.wait();
    let titles: Vec<_> = codepick.notices().into_iter().map(|n| n.title).collect();
    assert_eq!(titles, ["Codepick keeps an eye on your agents"]);
    // One from before a restart leads nowhere, but the window comes.
    codepick.press("escape");
    codepick.answer("waiting /work/gone");
    assert_eq!(codepick.windows(), 1);
}

#[gpui::test]
fn nothing_is_told_or_looked_at_if_the_user_does_not_want_it(cx: &mut TestAppContext) {
    let computer = with_question();
    computer.change(&Change::Notify(false)).unwrap();
    let mut codepick = Background::start(computer, None, cx);
    codepick.wait();
    assert!(codepick.notices().is_empty());
    assert!(codepick.computer.claims.lock().unwrap().is_empty());
}

/// Its agent answers with a summary, and may do so unasked.
fn renewing() -> Computer {
    let computer = with_history();
    computer.change(&Change::RenewSummaries(true)).unwrap();
    let known = ["", "/work/signal"].map(|path| ((path.into(), "since"), "1".to_owned()));
    computer.claims.lock().unwrap().extend(known);
    computer
}

#[gpui::test]
fn opening_sends_nothing_by_itself(cx: &mut TestAppContext) {
    let mut codepick = Background::start(with_history(), None, cx);
    codepick.press("escape");
    codepick.wish(Wish::Shortcut);
    codepick.wait();
    assert!(codepick.computer.requests.lock().unwrap().is_empty());
    assert!(codepick.computer.tried.lock().unwrap().is_empty());
}

#[gpui::test]
fn opening_renews_summaries_if_the_user_allowed_it(cx: &mut TestAppContext) {
    let mut codepick = Background::start(renewing(), None, cx);
    // Only the project in which something happened.
    let requests = codepick.computer.requests.lock().unwrap().clone();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].contains("Project: signal"));
    let step = codepick.palette(|palette, cx| {
        let store = palette.store.read(cx);
        store.items()[1].next_step().map(str::to_owned)
    });
    assert_eq!(step.as_deref(), Some("Test the search"));
    // It is still true, and time alone never starts one.
    codepick.press("escape");
    codepick.wish(Wish::Shortcut);
    codepick.wait();
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 1);
    let notices = codepick.notices();
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].title, "New briefing for signal");
    assert_eq!(notices[0].body, "Next: Test the search");
}

#[gpui::test]
fn each_opening_renews_two_at_most(cx: &mut TestAppContext) {
    let computer = renewing();
    let state = computer.states["signal"].clone();
    let states = ["atlas", "signal", "notes"].map(|name| (name, state.clone()));
    let computer = Computer {
        states: states.into(),
        ..computer
    };
    let mut codepick = Background::start(computer, None, cx);
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 2);
    // Called while it is there: that is no opening.
    codepick.wish(Wish::Reopen);
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 2);
    codepick.press("escape");
    codepick.wish(Wish::Shortcut);
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 3);
}

#[gpui::test]
fn a_summary_on_screen_is_no_news(cx: &mut TestAppContext) {
    let mut codepick = Background::start(renewing(), None, cx);
    codepick.press("down secondary-b");
    codepick.wait();
    assert!(codepick.notices().is_empty());
}

#[gpui::test]
fn a_failed_summary_is_told_and_not_tried_again_at_once(cx: &mut TestAppContext) {
    let computer = Computer {
        answer: Some("I would rather not."),
        ..renewing()
    };
    let mut codepick = Background::start(computer, None, cx);
    let notice = codepick.palette(|palette, _| palette.notice.clone().unwrap());
    assert!(notice.starts_with("Agent did not answer with a summary · #"));
    codepick.press("escape");
    codepick.wish(Wish::Shortcut);
    assert_eq!(codepick.computer.requests.lock().unwrap().len(), 1);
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

#[gpui::test]
fn a_closed_window_leaves_nothing_in_memory(cx: &mut TestAppContext) {
    let mut codepick = Background::start(three(), None, cx);
    // With each kind of page, and with the menu.
    for keys in ["s", "k", "b", "s", "m", "e", ","] {
        codepick.press(&format!("secondary-{keys}"));
        let window = codepick.cx.windows()[0].downcast::<Palette>().unwrap();
        let (palette, search) = window
            .update(codepick.cx, |palette, _, cx| {
                (cx.weak_entity(), palette.search.downgrade())
            })
            .unwrap();
        window
            .update(codepick.cx, |_, window, _| window.remove_window())
            .unwrap();
        codepick.cx.run_until_parked();
        assert_eq!(codepick.windows(), 0, "{keys}");
        assert!(palette.upgrade().is_none(), "the window with {keys}");
        assert!(search.upgrade().is_none(), "the search with {keys}");
        codepick.wish(Wish::Shortcut);
    }
}
