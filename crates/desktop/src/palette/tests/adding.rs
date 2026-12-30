//! Putting a folder into the list by hand.

use super::*;

impl Window<'_> {
    pub(super) fn answer_dialog(&mut self, folder: Option<&str>) {
        self.cx.simulate_path_prompt_response(|options| {
            assert!(options.directories && !options.files);
            folder.map(|folder| vec![folder.into()])
        });
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn an_added_folder_is_selected_whatever_was_searched(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.write("sig");
    window.press("secondary-d");
    window.answer_dialog(Some("/else/garden"));
    assert_eq!(window.hits(), ["atlas", "signal", "notes", "garden"]);
    assert_eq!(window.selected().as_deref(), Some("garden"));
    assert_eq!(window.notice().as_deref(), Some("Added"));
    window.press("enter");
    assert_eq!(window.opened()[0].0, "garden");
}

#[gpui::test]
fn a_known_or_hidden_one_is_selected_as_well(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-d");
    window.answer_dialog(Some("/work/signal"));
    assert_eq!(window.hits(), ["atlas", "signal", "notes"]);
    assert_eq!(window.selected().as_deref(), Some("signal"));
    window.press("secondary-shift-h");
    assert_eq!(window.hits(), ["atlas", "notes"]);
    window.press("secondary-d");
    window.answer_dialog(Some("/work/signal"));
    assert_eq!(window.selected().as_deref(), Some("signal"));
}

#[gpui::test]
fn it_works_without_any_project_and_can_be_cancelled(cx: &mut TestAppContext) {
    let mut window = Window::open(Computer::default(), cx);
    window.press("secondary-d");
    window.answer_dialog(None);
    assert!(window.hits().is_empty() && window.notice().is_none());
    window.press("secondary-d");
    window.answer_dialog(Some("/else/garden"));
    assert_eq!(window.selected().as_deref(), Some("garden"));
}

#[gpui::test]
fn a_folder_that_could_not_be_added_is_told(cx: &mut TestAppContext) {
    let computer = Computer {
        notes_are_locked: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.write("sig");
    window.press("secondary-d");
    window.answer_dialog(Some("/else/garden"));
    assert!(
        window
            .notice()
            .unwrap()
            .starts_with("This could not be saved")
    );
    // The search is as it was.
    assert_eq!(window.hits(), ["signal"]);
}
