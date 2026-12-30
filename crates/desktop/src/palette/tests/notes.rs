//! What the user notes about a project.

use codepick_core::memo::Progress;

use super::*;

impl Window<'_> {
    fn memo(&self, project: &str) -> (String, Progress) {
        let memo = self.computer.memo(&Path::new("/work").join(project));
        let memo = memo.unwrap();
        (memo.text, memo.progress)
    }
}

#[gpui::test]
fn a_note_is_written_found_and_changed(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("down secondary-m");
    window.write("ask Anna first");
    window.press("down down down enter");
    assert!(!window.page_is_open());
    assert_eq!(window.notice().as_deref(), Some("Saved"));
    let expected = ("ask Anna first".to_owned(), Progress::Blocked);
    assert_eq!(window.memo("signal"), expected);
    // Enter did not also open the project.
    assert_eq!(window.opened(), []);
    for query in ["anna", "blocked"] {
        window.write(query);
        assert_eq!(window.hits(), ["signal"], "{query}");
        window.press("secondary-a backspace");
    }
    // Goes on at the end of the text.
    window.press("down secondary-m");
    window.write(", then Ben");
    window.press("up enter");
    let expected = ("ask Anna first, then Ben".to_owned(), Progress::Paused);
    assert_eq!(window.memo("signal"), expected);
}

#[gpui::test]
fn escape_leaves_it_as_it_was(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-m");
    window.write("never mind");
    window.press("down escape");
    assert!(!window.page_is_open());
    assert_eq!(window.memo("atlas"), (String::new(), Progress::Unsaid));
    // The search has the keys again.
    window.write("sig");
    assert_eq!(window.hits(), ["signal"]);
}

#[gpui::test]
fn what_cannot_be_saved_stays_on_screen(cx: &mut TestAppContext) {
    let computer = Computer {
        notes_are_locked: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-m");
    window.write("ask Anna");
    window.press("enter");
    assert!(window.page_is_open());
    assert!(
        window
            .notice()
            .unwrap()
            .starts_with("This could not be saved")
    );
    window.write(&"x".repeat(345));
    window.press("enter");
    assert!(window.page_is_open());
    assert_eq!(window.notice().as_deref(), Some("Too long by 3 characters"));
}

#[gpui::test]
fn what_cannot_be_read_is_not_overwritten(cx: &mut TestAppContext) {
    let computer = Computer {
        notes_are_damaged: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-m");
    assert!(!window.page_is_open());
    assert!(window.notice().unwrap().contains("could not be read"));
}
