//! What the user decided, by keys.

use codepick_core::Decisions;

use super::*;
use crate::wording;

impl Window<'_> {
    fn decisions(&self) -> Option<Decisions> {
        self.palette
            .read_with(self.cx, |palette, cx| match &palette.page.as_ref()?.view {
                PageView::Decisions(view) => view.read(cx).decisions().cloned(),
                _ => None,
            })
    }

    fn answers(&self) -> Vec<String> {
        let made = self.decisions().unwrap().made.into_iter();
        made.map(|decision| decision.answer).collect()
    }
}

/// One decided, one open.
fn with_questions() -> Computer {
    let mut talk = session("1", 300, "Store it", "JSON or SQLite?");
    talk.asked("SQLite, it can be searched");
    talk.replied("Done. Encrypt it as well?");
    let talk = talk.finish().unwrap();
    Computer {
        sessions: [("atlas", vec![talk])].into(),
        ..three()
    }
}

fn earlier() -> Decision {
    Decision {
        agent: "agent".into(),
        session: "0".into(),
        topic: "Long ago".into(),
        at: 1,
        question: "Which language?".into(),
        answer: "Rust".into(),
    }
}

#[gpui::test]
fn shows_what_is_open_and_what_outlived_its_session(cx: &mut TestAppContext) {
    let computer = with_questions();
    let kept = [(PathBuf::from("/work/atlas"), vec![earlier()])];
    *computer.kept.lock().unwrap() = kept.into();
    let mut window = Window::open(computer, cx);
    window.press("secondary-j");
    assert_eq!(window.answers(), ["SQLite, it can be searched", "Rust"]);
    let open = window.decisions().unwrap().open;
    assert_eq!(open[0].asking.as_deref(), Some("Done. Encrypt it as well?"));
    window.press("secondary-j");
    assert!(!window.page_is_open());
    window.press("secondary-b secondary-j");
    assert!(window.decisions().is_some());
}

#[gpui::test]
fn without_a_keychain_those_of_the_sessions_are_shown(cx: &mut TestAppContext) {
    let computer = Computer {
        no_keychain: true,
        ..with_questions()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-j");
    assert_eq!(window.answers(), ["SQLite, it can be searched"]);
    let notice = window.notice().unwrap();
    assert!(notice.starts_with(wording::texts().no_keychain), "{notice}");
}

#[gpui::test]
fn nothing_is_kept_if_the_user_does_not_want_it(cx: &mut TestAppContext) {
    let mut window = Window::open(with_questions(), cx);
    window.press("secondary-,");
    window.go_to(wording::texts().keep_decisions);
    window.press("left escape secondary-j");
    assert_eq!(window.answers(), ["SQLite, it can be searched"]);
    assert!(window.computer.kept.lock().unwrap().is_empty());
}

#[gpui::test]
fn they_are_kept_in_the_background_even_without_notices(cx: &mut TestAppContext) {
    let computer = with_questions();
    computer.settings.lock().unwrap().notify = false;
    let window = Window::open(computer, cx);
    let looking = window
        .store
        .read_with(window.cx, |store, cx| store.news(cx));
    window.cx.run_until_parked();
    drop(looking);
    let kept = window.computer.kept.lock().unwrap();
    assert_eq!(kept[Path::new("/work/atlas")].len(), 1);
}
