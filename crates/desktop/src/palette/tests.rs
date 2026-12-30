//! The window as the user drives it: real keys, real views, fake computer.

#![allow(clippy::unwrap_used, reason = "helpers of tests")]

mod pictures;

use std::collections::{HashMap, HashSet};
use std::io;
use std::sync::{Arc, Mutex, OnceLock};

use codepick_core::{
    Catalog, Error, Inspector, Kind, Launcher, Listing, OpenIn, Project, ProjectState, Section,
};
use gpui::{Entity, Focusable, TestAppContext, VisualTestContext, prelude::*};

use super::Palette;
use crate::app;
use crate::store::{Inspection, ProjectStore, Services};

/// Everything outside the window, and what the window did to it.
#[derive(Default)]
struct Computer {
    names: Vec<&'static str>,
    pins: Mutex<HashSet<String>>,
    opened: Mutex<Vec<(String, OpenIn)>>,
    states: HashMap<&'static str, ProjectState>,
    /// Projects whose repository cannot be read.
    damaged: Vec<&'static str>,
    no_editor: bool,
}

impl Catalog for Computer {
    fn load(&self) -> Listing {
        let pins = self.pins.lock().unwrap();
        let mut projects: Vec<_> = self
            .names
            .iter()
            .map(|name| Project {
                path: format!("/work/{name}").into(),
                name: (*name).to_owned(),
                editor: "code".to_owned(),
                kind: Kind::Folder,
                section: if pins.contains(*name) {
                    Section::Pinned
                } else {
                    Section::Recent
                },
            })
            .collect();
        projects.sort_by_key(|project| project.section);
        Listing {
            projects,
            problems: Vec::new(),
        }
    }

    fn set_pinned(&self, project: &Project, pinned: bool) -> Result<(), Error> {
        let mut pins = self.pins.lock().unwrap();
        if pinned {
            pins.insert(project.name.clone());
        } else {
            pins.remove(&project.name);
        }
        Ok(())
    }
}

impl Inspector for Computer {
    fn inspect(&self, project: &Project) -> Result<Option<ProjectState>, Error> {
        if self.damaged.contains(&project.name.as_str()) {
            return Err(Error::GitFailed {
                command: "status",
                reason: "bad config".to_owned(),
            });
        }
        let state = self.states.get(project.name.as_str());
        Ok(Some(state.cloned().unwrap_or_default()))
    }
}

impl Launcher for Computer {
    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error> {
        if self.no_editor {
            return Err(Error::EditorMissing { name: "VS Code" });
        }
        let opened = (project.name.clone(), how);
        self.opened.lock().unwrap().push(opened);
        Ok(())
    }
}

struct Window<'a> {
    computer: Arc<Computer>,
    store: Entity<ProjectStore>,
    palette: Entity<Palette>,
    cx: &'a mut VisualTestContext,
}

impl<'a> Window<'a> {
    fn open(computer: Computer, cx: &'a mut TestAppContext) -> Self {
        Log::shared();
        cx.update(app::init);
        let computer = Arc::new(computer);
        let services = Services {
            catalog: computer.clone(),
            inspector: computer.clone(),
            launcher: computer.clone(),
        };
        let store = cx.new(|cx| ProjectStore::new(services, cx));
        let (palette, cx) = cx.add_window_view({
            let store = store.clone();
            |window, cx| Palette::new(store, window, cx)
        });
        cx.update(|window, cx| palette.focus_handle(cx).focus(window, cx));
        cx.run_until_parked();
        Self {
            computer,
            store,
            palette,
            cx,
        }
    }

    /// Keys as in the keymap; `secondary` is Cmd or Ctrl.
    fn press(&mut self, keys: &str) {
        let secondary = if cfg!(target_os = "macos") {
            "cmd"
        } else {
            "ctrl"
        };
        self.cx
            .simulate_keystrokes(&keys.replace("secondary", secondary));
        self.cx.run_until_parked();
    }

    fn write(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn hits(&self) -> Vec<String> {
        self.palette.read_with(self.cx, |palette, _| {
            (0..palette.results.len())
                .filter_map(|hit| Some(palette.results.project(hit)?.name.clone()))
                .collect()
        })
    }

    fn selected(&self) -> Option<String> {
        self.palette
            .read_with(self.cx, |palette, _| Some(palette.selected()?.name.clone()))
    }

    fn notice(&self) -> Option<String> {
        self.palette.read_with(self.cx, |palette, _| {
            palette.notice.as_ref().map(ToString::to_string)
        })
    }

    fn menu_is_open(&self) -> bool {
        self.palette
            .read_with(self.cx, |palette, _| palette.menu.is_some())
    }

    fn opened(&self) -> Vec<(String, OpenIn)> {
        self.computer.opened.lock().unwrap().clone()
    }
}

fn three() -> Computer {
    Computer {
        names: vec!["atlas", "signal", "notes"],
        ..Computer::default()
    }
}

#[gpui::test]
fn typing_filters_and_enter_opens(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    assert_eq!(window.hits(), ["atlas", "signal", "notes"]);
    window.write("sig");
    assert_eq!(window.hits(), ["signal"]);
    window.press("enter");
    assert_eq!(window.opened(), [("signal".into(), OpenIn::SameWindow)]);
}

#[gpui::test]
fn arrows_go_around_and_shift_enter_takes_a_new_window(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("up");
    assert_eq!(window.selected().as_deref(), Some("notes"));
    window.press("down down");
    assert_eq!(window.selected().as_deref(), Some("signal"));
    window.press("shift-enter");
    assert_eq!(window.opened(), [("signal".into(), OpenIn::NewWindow)]);
}

#[gpui::test]
fn number_keys_open_results(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-9");
    assert_eq!(window.opened(), []);
    window.press("secondary-3");
    assert_eq!(window.opened(), [("notes".into(), OpenIn::SameWindow)]);
}

#[gpui::test]
fn pinning_moves_a_project_up_and_keeps_it_selected(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("up secondary-p");
    assert_eq!(window.hits(), ["notes", "atlas", "signal"]);
    assert_eq!(window.selected().as_deref(), Some("notes"));
    window.press("secondary-p");
    assert_eq!(window.hits(), ["atlas", "signal", "notes"]);
}

#[gpui::test]
fn the_menu_takes_the_keys_and_gives_them_back(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    window.press("secondary-k");
    assert!(window.menu_is_open());
    // Moves in the menu, not in the list.
    window.press("down");
    assert_eq!(window.selected().as_deref(), Some("atlas"));
    window.press("escape");
    assert!(!window.menu_is_open());
    window.write("not");
    assert_eq!(window.hits(), ["notes"]);
    window.press("secondary-k down enter");
    assert_eq!(window.opened(), [("notes".into(), OpenIn::NewWindow)]);
}

#[gpui::test]
fn copies_the_path_unless_text_is_marked(cx: &mut TestAppContext) {
    let mut window = Window::open(three(), cx);
    let clipboard = |window: &Window| window.cx.read_from_clipboard().and_then(|item| item.text());
    window.press("secondary-c");
    assert_eq!(clipboard(&window).as_deref(), Some("/work/atlas"));
    window.write("sig");
    window.press("secondary-a secondary-c");
    assert_eq!(clipboard(&window).as_deref(), Some("sig"));
}

#[gpui::test]
fn a_damaged_project_does_not_hide_the_others(cx: &mut TestAppContext) {
    let computer = Computer {
        damaged: vec!["atlas"],
        ..three()
    };
    let window = Window::open(computer, cx);
    window.store.read_with(window.cx, |store, _| {
        let inspections: Vec<_> = store.items().iter().map(|item| &item.inspection).collect();
        assert!(matches!(inspections[0], Inspection::Failed(_)));
        assert!(matches!(inspections[1], Inspection::Known(_)));
        assert!(matches!(inspections[2], Inspection::Known(_)));
    });
}

/// Entries of a list are only as wide as their text unless they ask for more.
#[gpui::test]
fn rows_fill_the_width(cx: &mut TestAppContext) {
    let window = Window::open(three(), cx);
    let row = window.cx.debug_bounds("project-0").unwrap();
    let list = window.cx.debug_bounds("projects").unwrap();
    assert_eq!(row.size.width, list.size.width - gpui::px(18.));
}

/// The promise of `trace.rs`: the number in the window is the number in the log.
#[gpui::test]
fn a_failure_on_screen_leads_to_its_log_lines(cx: &mut TestAppContext) {
    let computer = Computer {
        no_editor: true,
        ..three()
    };
    let mut window = Window::open(computer, cx);
    window.press("enter");
    let notice = window.notice().unwrap();
    let (text, number) = notice.split_once(" · #").unwrap();
    assert_eq!(text, "VS Code is missing");

    let lines = Log::shared().of_operation(number);
    let messages: Vec<_> = lines
        .iter()
        .map(|line| line["fields"]["message"].as_str().unwrap())
        .collect();
    assert_eq!(messages, ["started", "failed", "finished"]);
    assert_eq!(lines[1]["fields"]["code"], "editor_missing");
    assert_eq!(lines[1]["span"]["path"], "/work/atlas");
}

/// What all tests log. They run at the same time, but operations have their own numbers.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    fn shared() -> &'static Self {
        static LOG: OnceLock<Log> = OnceLock::new();
        LOG.get_or_init(|| {
            let log = Self::default();
            let writer = log.clone();
            tracing_subscriber::fmt()
                .json()
                .with_writer(move || writer.clone())
                .init();
            log
        })
    }

    fn of_operation(&self, number: &str) -> Vec<serde_json::Value> {
        String::from_utf8(self.0.lock().unwrap().clone())
            .unwrap()
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .filter(|line: &serde_json::Value| line["span"]["op"].as_u64() == number.parse().ok())
            .collect()
    }
}

impl io::Write for Log {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
