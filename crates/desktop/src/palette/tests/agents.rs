//! Beginning sessions.

use super::*;

fn two_agents() -> Computer {
    Computer {
        two_agents: true,
        ..with_sessions()
    }
}

#[gpui::test]
fn a_session_begins_with_the_preferred_agent(cx: &mut TestAppContext) {
    let mut window = Window::open(two_agents(), cx);
    window.press("down");
    window.press("secondary-n");
    assert_eq!(window.started(), [("signal".into(), "agent")]);
    assert_eq!(window.opened(), []);
}

#[gpui::test]
fn the_choice_in_the_settings_counts_at_once(cx: &mut TestAppContext) {
    let mut window = Window::open(two_agents(), cx);
    window.press("secondary-,");
    window.go_to(crate::wording::texts().preferred_agent);
    window.press("right");
    window.press("right");
    assert_eq!(window.computer.settings().agent.as_deref(), Some("other"));
    window.press("escape");
    window.press("secondary-n");
    assert_eq!(window.started(), [("atlas".into(), "other")]);
}

#[gpui::test]
fn another_agent_can_be_chosen_for_once(cx: &mut TestAppContext) {
    let mut window = Window::open(two_agents(), cx);
    window.press("secondary-shift-n");
    window.press("down enter");
    assert_eq!(window.started(), [("atlas".into(), "other")]);
    assert_eq!(window.computer.settings().agent, None);
}

#[gpui::test]
fn it_also_begins_from_the_pages_of_a_project(cx: &mut TestAppContext) {
    let mut window = Window::open(two_agents(), cx);
    // Nothing to continue there yet.
    window.press("secondary-s");
    window.press("secondary-n");
    window.press("escape");
    window.press("down secondary-b");
    window.press("secondary-n");
    let expected = ["atlas", "signal"].map(|name| (name.to_owned(), "agent"));
    assert_eq!(window.started(), expected);
}

#[gpui::test]
fn what_is_missing_is_told(cx: &mut TestAppContext) {
    let computer = Computer {
        no_agent: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    for keys in ["secondary-n", "secondary-shift-n"] {
        window.press("down");
        assert_eq!(window.notice(), None);
        window.press(keys);
        assert!(window.notice().unwrap().starts_with("No coding agent"));
    }
}

#[gpui::test]
fn a_missing_terminal_is_told(cx: &mut TestAppContext) {
    let computer = Computer {
        no_editor: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("secondary-n");
    let notice = window.notice().unwrap();
    assert!(
        notice.starts_with("No known terminal was found"),
        "{notice}"
    );
}
