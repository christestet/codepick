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
    // Past the end, automatic comes again.
    window.press("secondary-e");
    window.press("down down enter");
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
    let own = [("/work/atlas".into(), own_program("my-editor"))];
    let computer = Computer {
        own_openers: Mutex::new(own.into()),
        ..three()
    };
    let mut window = Window::open(computer, cx);
    // Changes nothing: the menu opens at it.
    window.press("secondary-e");
    window.press("enter");
    window.press("enter");
    assert_eq!(window.openers(), [own_program("my-editor")]);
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

#[gpui::test]
fn a_project_can_have_a_program_of_the_users(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    // The last one in the menu.
    window.press("down secondary-e");
    window.press("up enter");
    // Nothing yet.
    window.press("enter");
    window.write("ed --wait");
    window.press("enter");
    let notice = window.notice().unwrap();
    assert!(notice.contains("ed --wait"), "{notice}");
    // What was typed is still there.
    window.press("secondary-a");
    window.write("my-editor");
    window.press("enter");
    assert_eq!(window.notice().as_deref(), Some("Saved"));
    assert_eq!(window.selected().as_deref(), Some("signal"));
    window.press("enter");
    assert_eq!(window.openers(), [own_program("my-editor")]);
    // It can be changed, and going back changes nothing.
    window.press("secondary-e");
    window.press("down enter");
    window.write("-2");
    window.press("escape");
    window.press("enter");
    window.press("secondary-e");
    window.press("down enter");
    window.press("secondary-a");
    window.write("my-other");
    window.press("enter");
    window.press("enter");
    assert_eq!(
        window.openers()[1..],
        ["my-editor", "my-other"].map(own_program)
    );
}

#[gpui::test]
fn all_projects_can_have_a_program_of_the_users(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-,");
    window.go_to("Enter opens projects in");
    // Automatic, VS Code, Zed, Agent
    for _ in 0..4 {
        window.press("right");
    }
    window.write("my-editor");
    window.press("enter");
    let opener = window.computer.settings().opener;
    assert_eq!(opener, Some(own_program("my-editor")));
    // Back where it was, also after changing one's mind.
    window.press("right");
    window.press("escape");
    window.press("left");
    let opener = window.computer.settings().opener;
    assert_eq!(opener.as_deref(), Some("agent:agent"));
}

#[gpui::test]
fn without_any_editor_enter_asks_once_what_to_use(cx: &mut TestAppContext) {
    let computer = Computer {
        no_editors: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("down enter");
    let notice = window.notice().unwrap();
    assert!(notice.starts_with("What shall open"), "{notice}");
    assert!(window.openers().is_empty());
    // Changing one's mind changes nothing.
    window.press("escape");
    assert_eq!(window.computer.settings().opener, None);
    // Agent, own program
    window.press("enter");
    window.press("enter");
    assert_eq!(window.openers(), ["agent:agent"]);
    assert_eq!(window.opened()[0].0, "signal");
    window.press("up enter");
    assert_eq!(window.openers(), ["agent:agent", "agent:agent"]);
}

#[gpui::test]
fn without_any_editor_a_program_can_be_named(cx: &mut TestAppContext) {
    let computer = Computer {
        no_editors: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("enter");
    window.press("up enter");
    window.write("my-editor");
    window.press("enter");
    assert_eq!(window.openers(), [own_program("my-editor")]);
    let opener = window.computer.settings().opener;
    assert_eq!(opener, Some(own_program("my-editor")));
}

#[gpui::test]
fn only_what_can_have_changed_is_looked_at_again(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    let looks = |window: &Window| {
        let inspected = window.computer.inspected.lock().unwrap();
        ["atlas", "signal", "notes", "garden"].map(|name| inspected.get(name).copied())
    };
    let all = |times| [Some(times), Some(times), Some(times), None];
    let first = looks(&window)[0].unwrap();
    assert_eq!(looks(&window), all(first));
    window.press("secondary-p");
    window.press("secondary-e");
    window.press("down enter");
    assert_eq!(looks(&window), all(first));
    window.press("secondary-d");
    window.answer_dialog(Some("/else/garden"));
    assert_eq!(
        looks(&window),
        [Some(first), Some(first), Some(first), Some(1)]
    );
    let store = window
        .palette
        .read_with(window.cx, |palette, _| palette.store.clone());
    // The window is called again. Even if the list changes meanwhile, nothing is left out.
    store.update(window.cx, |store, cx| {
        store.reload(cx);
        store.relist(cx);
    });
    window.cx.run_until_parked();
    assert_eq!(looks(&window)[..3], all(first + 1)[..3]);
}
