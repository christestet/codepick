//! What Enter opens a project with.

use super::*;

impl Window<'_> {
    fn openers(&self) -> Vec<String> {
        self.computer.openers.lock().unwrap().clone()
    }
}

#[gpui::test]
fn a_project_can_have_its_own(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    // Automatic, VS Code, Zed, Agent
    window.press("down secondary-e");
    window.press("down down enter");
    assert_eq!(window.notice().as_deref(), Some("Saved"));
    assert_eq!(window.selected().as_deref(), Some("signal"));
    window.press("enter");
    window.press("up enter");
    assert_eq!(window.openers(), ["zed", "code"]);
    // The menu opens at the choice made.
    window.press("down secondary-e");
    window.press("down enter");
    window.press("enter");
    assert_eq!(window.openers()[2..], ["agent:agent"]);
    window.press("secondary-e");
    window.press("down enter");
    window.press("enter");
    assert_eq!(window.openers()[3..], ["code"]);
    assert!(window.computer.own_openers.lock().unwrap().is_empty());
}

#[gpui::test]
fn the_one_for_all_counts_at_once_but_not_over_an_own_one(cx: &mut TestAppContext) {
    let own = [("/work/signal".into(), "agent:agent".to_owned())];
    let computer = Computer {
        own_openers: Mutex::new(own.into()),
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-,");
    window.go_to("Enter opens projects in");
    window.press("right");
    window.press("right");
    assert_eq!(window.computer.settings().opener.as_deref(), Some("zed"));
    window.press("escape");
    window.press("enter");
    window.press("down enter");
    assert_eq!(window.openers(), ["zed", "agent:agent"]);
    // It is found by that, too.
    window.write("zed");
    assert_eq!(window.hits(), ["atlas", "notes"]);
}

#[gpui::test]
fn a_choice_that_is_gone_is_still_shown(cx: &mut TestAppContext) {
    let own = [("/work/atlas".into(), "/opt/my-editor".to_owned())];
    let computer = Computer {
        own_openers: Mutex::new(own.into()),
        ..three()
    };
    let mut window = Window::open(computer, cx);
    // Changes nothing: the menu opens at it.
    window.press("secondary-e");
    window.press("enter");
    window.press("enter");
    assert_eq!(window.openers(), ["/opt/my-editor"]);
}

#[gpui::test]
fn a_choice_that_could_not_be_saved_is_told(cx: &mut TestAppContext) {
    let computer = Computer {
        notes_are_locked: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-e");
    window.press("down enter");
    assert!(
        window
            .notice()
            .unwrap()
            .starts_with("This could not be saved")
    );
}
