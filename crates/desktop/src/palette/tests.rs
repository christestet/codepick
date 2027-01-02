//! The window as the user drives it: real keys, real views, fake computer.

#![allow(clippy::unwrap_used, reason = "helpers of tests")]

mod adding;
mod agents;
mod decisions;
mod notes;
mod openers;
mod pictures;
mod presence;
mod settings;

use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use codepick_core::editor;
use codepick_core::git::{Commit, Status};
use codepick_core::{
    Agent, Briefing, Catalog, Change, Claim, Continuation, Decision, DecisionLog, EditorHistory,
    Error, History, Inspector, Kind, Latest, Launcher, Listing, Memo, Note, Notebook, Notes,
    OpenIn, Opener, Options, Preferences, Project, ProjectState, Searched, Section, Services,
    Session, Settings, Summarizer, Summary, Terminal, Transcripts,
};
use codepick_system::TrayTexts;
use gpui::{Entity, Focusable, TestAppContext, VisualTestContext, prelude::*};

use super::{PageView, Palette};
use crate::app;
use crate::settings::{Keys, SettingsStore, TrayIcon};
use crate::store::{Inspection, ProjectStore, unix_now};

/// Everything outside the window, and what the window did to it.
#[derive(Default)]
struct Computer {
    names: Vec<&'static str>,
    pins: Mutex<HashSet<String>>,
    opened: Mutex<Vec<(String, OpenIn)>>,
    /// What each of them was opened with.
    openers: Mutex<Vec<String>>,
    own_openers: Mutex<HashMap<PathBuf, String>>,
    states: HashMap<&'static str, ProjectState>,
    /// By project, newest first.
    sessions: HashMap<&'static str, Vec<Session>>,
    resumed: Mutex<Vec<(String, String)>>,
    /// Project and agent of each new session.
    started: Mutex<Vec<(String, &'static str)>>,
    no_agent: bool,
    two_agents: bool,
    /// The agents' files have a format nobody knows.
    strange_sessions: bool,
    /// Projects whose repository cannot be read.
    damaged: Vec<&'static str>,
    no_editor: bool,
    /// None that is known.
    no_editors: bool,
    /// How often each project was looked at.
    inspected: Mutex<HashMap<String, usize>>,
    notes: Mutex<HashMap<PathBuf, Note>>,
    notes_are_locked: bool,
    notes_are_damaged: bool,
    /// What the agent answers; without it, none is installed.
    answer: Option<&'static str>,
    /// What it was sent.
    requests: Mutex<Vec<String>>,
    settings: Mutex<Settings>,
    starts_at_login: Mutex<bool>,
    /// The keys that are listened for.
    keys: Mutex<Option<String>>,
    keys_of_desktop: bool,
    /// What the user bound there.
    bound: Mutex<Option<String>>,
    /// Whether there is one in the panel.
    icon: Mutex<bool>,
    /// The entries of its menu with their keys.
    menu: Mutex<Vec<String>>,
    no_panel: bool,
    /// When each project was last summarized unasked.
    tried: Mutex<HashMap<PathBuf, i64>>,
    /// The mark of each project and kind.
    claims: Mutex<HashMap<(PathBuf, &'static str), String>>,
    /// Projects only a search in `/disk` finds, and those it has found.
    on_disk: Vec<&'static str>,
    found: Mutex<Vec<&'static str>>,
    hidden: Mutex<HashSet<PathBuf>>,
    /// By hand.
    added: Mutex<Vec<PathBuf>>,
    /// Decisions that outlive their sessions, by project, newest first.
    kept: Mutex<HashMap<PathBuf, Vec<Decision>>>,
    no_keychain: bool,
}

impl Preferences for Computer {
    fn settings(&self) -> Settings {
        self.settings.lock().unwrap().clone()
    }

    fn languages(&self) -> Vec<String> {
        vec!["en-US".to_owned()]
    }

    fn options(&self) -> Options {
        Options {
            agents: vec![&AGENT],
            installed: match (self.no_agent, self.two_agents) {
                (true, _) => vec![],
                (_, true) => vec![&AGENT, &OTHER],
                _ => vec![&AGENT],
            },
            summarizers: vec![&AGENT],
            editors: self.editors(),
            terminals: [("one", "One"), ("two", "Two")]
                .map(|(id, name)| Terminal { id, name })
                .into(),
            shortcut: !self.keys_of_desktop,
            shortcut_of_desktop: self.bound.lock().unwrap().clone(),
            notices: true,
            starts_at_login: *self.starts_at_login.lock().unwrap(),
            folders: vec!["/disk".into()],
            hidden: self.hidden.lock().unwrap().iter().cloned().collect(),
        }
    }

    fn change(&self, change: &Change) -> Result<(), Error> {
        if self.notes_are_locked {
            return Err(Error::NotesNotSaved {
                reason: "database is locked".to_owned(),
            });
        }
        if let Change::StartAtLogin(on) = change {
            *self.starts_at_login.lock().unwrap() = *on;
        }
        if let Change::Hide { project, hidden } = change {
            let mut projects = self.hidden.lock().unwrap();
            if *hidden {
                projects.insert(project.clone());
            } else {
                projects.remove(project);
            }
        }
        self.settings.lock().unwrap().apply(change);
        Ok(())
    }
}

/// Those that are installed.
const EDITORS: [&str; 2] = ["code", "zed"];

struct FakeKeys(Arc<Computer>);

impl Keys for FakeKeys {
    fn set(&mut self, keys: Option<&str>) -> Result<(), Error> {
        if let Some(keys) = keys.filter(|keys| !keys.contains('+')) {
            return Err(Error::ShortcutInvalid {
                keys: keys.to_owned(),
                reason: "only one key".to_owned(),
            });
        }
        *self.0.keys.lock().unwrap() = keys.map(str::to_owned);
        Ok(())
    }
}

struct FakeIcon(Arc<Computer>);

impl TrayIcon for FakeIcon {
    fn show(&mut self, menu: Option<TrayTexts>) -> Result<(), Error> {
        let on = menu.is_some();
        if on && self.0.no_panel {
            return Err(Error::TrayUnavailable {
                reason: "no panel".to_owned(),
            });
        }
        let entries = menu.map(|menu| [menu.open, menu.settings, menu.quit]);
        let entries = entries.into_iter().flatten().map(|entry| {
            let keys = entry.keys.map(|keys| keys.name);
            format!("{}: {}", entry.text, keys.unwrap_or_default())
        });
        *self.0.menu.lock().unwrap() = entries.collect();
        *self.0.icon.lock().unwrap() = on;
        Ok(())
    }
}

impl Notebook for Computer {
    fn claim_summary(&self, project: &Path, pause: i64, now: i64) -> Result<bool, Error> {
        let mut tried = self.tried.lock().unwrap();
        let free = tried.get(project).is_none_or(|at| now - at >= pause);
        if free {
            tried.insert(project.into(), now);
        }
        Ok(free)
    }

    fn claim(&self, claim: Claim, _: i64) -> Result<bool, Error> {
        let mut claims = self.claims.lock().unwrap();
        let before = claims.insert((claim.project.into(), claim.kind), claim.mark.to_owned());
        Ok(before.as_deref() != Some(claim.mark))
    }

    fn read(&self, projects: &[PathBuf]) -> Notes {
        let notes = self.notes.lock().unwrap();
        let known = |path: &PathBuf| Some((path.clone(), notes.get(path)?.clone()));
        Notes {
            notes: projects.iter().filter_map(known).collect(),
            problems: Vec::new(),
        }
    }

    fn set_understood(&self, project: &Path, commit: &str) -> Result<(), Error> {
        if self.notes_are_locked {
            return Err(Error::NotesNotSaved {
                reason: "database is locked".to_owned(),
            });
        }
        let mut notes = self.notes.lock().unwrap();
        notes.entry(project.into()).or_default().understood = Some(commit.to_owned());
        Ok(())
    }

    fn memo(&self, project: &Path) -> Result<Memo, Error> {
        if self.notes_are_damaged {
            return Err(Error::NotesUnreadable {
                path: "/notes".into(),
                reason: "not a database".to_owned(),
            });
        }
        let notes = self.notes.lock().unwrap();
        Ok(notes.get(project).cloned().unwrap_or_default().memo)
    }

    fn set_memo(&self, project: &Path, memo: &Memo) -> Result<(), Error> {
        if self.notes_are_locked {
            return Err(Error::NotesNotSaved {
                reason: "database is locked".to_owned(),
            });
        }
        let mut notes = self.notes.lock().unwrap();
        notes.entry(project.into()).or_default().memo = memo.clone();
        Ok(())
    }

    fn save_summary(&self, summary: &Summary) -> Result<(), Error> {
        let mut notes = self.notes.lock().unwrap();
        notes.entry(summary.path.clone()).or_default().summary = Some(summary.clone());
        Ok(())
    }
}

impl Summarizer for Computer {
    fn agent(&self) -> Option<&'static Agent> {
        self.answer.map(|_| &AGENT)
    }

    fn ask(&self, _: &'static Agent, request: &str) -> Result<String, Error> {
        self.requests.lock().unwrap().push(request.to_owned());
        Ok(self.answer.unwrap().to_owned())
    }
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
                own_opener: None,
                opener: None,
                kind: Kind::Folder,
                section: if pins.contains(*name) {
                    Section::Pinned
                } else {
                    Section::Recent
                },
            })
            .collect();
        projects.sort_by_key(|project| project.section);
        let added = self.added.lock().unwrap();
        let added = added.iter().filter(|path| !path.starts_with("/work"));
        projects.extend(added.map(|path| Project {
            path: path.clone(),
            name: path.file_name().unwrap().to_string_lossy().into(),
            editor: "code".to_owned(),
            own_opener: None,
            opener: None,
            kind: Kind::Folder,
            section: Section::Recent,
        }));
        let found = self.found.lock().unwrap();
        projects.extend(found.iter().map(|name| Project {
            path: format!("/disk/{name}").into(),
            name: (*name).to_owned(),
            editor: "code".to_owned(),
            own_opener: None,
            opener: None,
            kind: Kind::Folder,
            section: Section::Found,
        }));
        let hidden = self.hidden.lock().unwrap();
        projects.retain(|project| project.pinned() || !hidden.contains(&project.path));
        let (own, settings) = (self.own_openers.lock().unwrap(), self.settings());
        for project in &mut projects {
            project.own_opener = own.get(&project.path).cloned();
            let own = project.own_opener.as_deref();
            let installed = self.editors();
            project.opener = Opener::choose(own, &project.editor, &settings, &installed, &[&AGENT]);
        }
        Listing {
            projects,
            problems: Vec::new(),
        }
    }

    fn search(&self) -> Searched {
        let settings = self.settings.lock().unwrap();
        let wanted = settings.roots.contains(&PathBuf::from("/disk"));
        let now = if wanted {
            self.on_disk.clone()
        } else {
            Vec::new()
        };
        let mut found = self.found.lock().unwrap();
        let changed = *found != now;
        *found = now;
        Searched {
            changed,
            problems: Vec::new(),
        }
    }

    fn add(&self, folder: &Path, _: i64) -> Result<(), Error> {
        if self.notes_are_locked {
            return Err(Error::NotesNotSaved {
                reason: "database is locked".to_owned(),
            });
        }
        self.hidden.lock().unwrap().remove(folder);
        self.added.lock().unwrap().push(folder.into());
        Ok(())
    }

    fn set_opener(&self, project: &Project, id: Option<&str>) -> Result<(), Error> {
        if self.notes_are_locked {
            return Err(Error::NotesNotSaved {
                reason: "database is locked".to_owned(),
            });
        }
        let mut own = self.own_openers.lock().unwrap();
        match id {
            Some(id) => own.insert(project.path.clone(), id.to_owned()),
            None => own.remove(&project.path),
        };
        Ok(())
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
    fn commits_since(&self, _: &Project, at: i64) -> Result<Vec<Commit>, Error> {
        Ok(vec![Commit {
            at: at + 30,
            subject: "feat: meanwhile".to_owned(),
            ..Commit::default()
        }])
    }

    fn inspect(
        &self,
        project: &Project,
        understood: Option<&str>,
    ) -> Result<Option<ProjectState>, Error> {
        let mut inspected = self.inspected.lock().unwrap();
        *inspected.entry(project.name.clone()).or_default() += 1;
        drop(inspected);
        if self.damaged.contains(&project.name.as_str()) {
            return Err(Error::GitFailed {
                command: "status",
                reason: "bad config".to_owned(),
            });
        }
        let state = self.states.get(project.name.as_str());
        let mut state = state.cloned().unwrap_or_default();
        if understood == Some(&*state.head) {
            state.since_understood = true;
            state.recent.clear();
            state.unseen = 0;
        }
        Ok(Some(state))
    }
}

fn strange() -> Vec<Error> {
    vec![Error::SessionsUnreadable {
        agent: "Agent",
        path: "/x".into(),
        reason: "unknown format".to_owned(),
    }]
}

impl Computer {
    fn sessions_in(&self, folder: &Path) -> &[Session] {
        let name = folder.file_name().unwrap().to_str().unwrap();
        self.sessions.get(name).map_or(&[], Vec::as_slice)
    }

    fn problems(&self) -> Vec<Error> {
        if self.strange_sessions {
            strange()
        } else {
            Vec::new()
        }
    }
}

impl EditorHistory for Computer {
    fn context(&self, _: &Project, _: &str) -> Continuation {
        Continuation::default()
    }
}

impl Transcripts for Computer {
    fn latest(&self, folders: &[PathBuf]) -> Latest {
        let newest =
            |folder: &PathBuf| Some((folder.clone(), self.sessions_in(folder).first()?.clone()));
        let used = self.settings.lock().unwrap().uses(&AGENT);
        let folders = if used { folders } else { &[] };
        Latest {
            sessions: folders.iter().filter_map(newest).collect(),
            problems: self.problems(),
        }
    }

    fn history(&self, folder: &Path, _: usize) -> History {
        History {
            sessions: self.sessions_in(folder).to_vec(),
            problems: self.problems(),
        }
    }
}

static AGENT: Agent = Agent {
    id: "agent",
    name: "Agent",
    resume: &["--resume"],
};

/// Cannot summarize.
static OTHER: Agent = Agent {
    id: "other",
    name: "Other",
    resume: &[],
};

/// `age` in seconds. A reply with a question mark at the end waits for an answer.
fn session(id: &str, age: i64, ask: &str, reply: &str) -> Session {
    let mut session = Session::new(&AGENT, id, 0);
    session.spoke_at(unix_now() - age - 60);
    session.asked(ask);
    session.spoke_at(unix_now() - age);
    session.replied(reply);
    session.finish().unwrap()
}

/// Where a program of the user's is, which has to be an absolute path.
fn own_program(name: &str) -> String {
    let folder = if cfg!(windows) { r"C:\opt\" } else { "/opt/" };
    format!("{folder}{name}")
}

impl Launcher for Computer {
    fn start(&self, project: &Project, agent: &'static Agent) -> Result<(), Error> {
        if self.no_editor {
            return Err(Error::TerminalMissing);
        }
        let started = (project.name.clone(), agent.id);
        self.started.lock().unwrap().push(started);
        Ok(())
    }

    fn resume(&self, project: &Project, session: &Session) -> Result<(), Error> {
        if self.no_editor {
            return Err(Error::TerminalMissing);
        }
        let resumed = (project.name.clone(), session.id.clone());
        self.resumed.lock().unwrap().push(resumed);
        Ok(())
    }

    fn find(&self, typed: &str) -> Result<String, Error> {
        let found = typed.starts_with("my-").then(|| own_program(typed));
        found.ok_or_else(|| Error::ProgramUnknown {
            command: typed.to_owned(),
        })
    }

    fn open(&self, project: &Project, how: OpenIn) -> Result<(), Error> {
        if self.no_editor {
            return Err(Error::EditorMissing {
                name: "VS Code".to_owned(),
            });
        }
        let opened = (project.name.clone(), how);
        self.opened.lock().unwrap().push(opened);
        self.openers
            .lock()
            .unwrap()
            .push(project.opener.as_ref().unwrap().id());
        Ok(())
    }
}

impl DecisionLog for Computer {
    fn keep(&self, project: &Path, decisions: &[Decision]) -> Result<(), Error> {
        self.check_keychain()?;
        let mut kept = self.kept.lock().unwrap();
        let kept = kept.entry(project.to_owned()).or_default();
        for decision in decisions {
            if !kept.contains(decision) {
                kept.insert(0, decision.clone());
            }
        }
        Ok(())
    }

    fn read(&self, project: &Path) -> Result<Vec<Decision>, Error> {
        self.check_keychain()?;
        let kept = self.kept.lock().unwrap();
        Ok(kept.get(project).cloned().unwrap_or_default())
    }
}

impl Computer {
    fn check_keychain(&self) -> Result<(), Error> {
        if self.no_keychain {
            return Err(Error::KeyUnavailable {
                reason: "no keychain".to_owned(),
            });
        }
        Ok(())
    }
}

fn services(computer: &Arc<Computer>) -> Services {
    Services {
        catalog: computer.clone(),
        inspector: computer.clone(),
        launcher: computer.clone(),
        transcripts: computer.clone(),
        notebook: computer.clone(),
        summarizer: computer.clone(),
        preferences: computer.clone(),
        history: computer.clone(),
        decisions: computer.clone(),
    }
}

fn settings_store(computer: &Arc<Computer>) -> SettingsStore {
    let keys = Box::new(FakeKeys(computer.clone()));
    let icon = Box::new(FakeIcon(computer.clone()));
    let mut settings = SettingsStore::new(computer.clone(), Some(keys)).with_icon(Some(icon));
    settings.listen().unwrap();
    settings.show_icon();
    settings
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
        let services = services(&computer);
        let store = cx.new(|cx| ProjectStore::new(services, cx));
        let settings = cx.new(|_| settings_store(&computer));
        let (palette, cx) = cx.add_window_view({
            let store = store.clone();
            |window, cx| Palette::new(store, settings, window, cx)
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

    fn session(&self) -> Option<Session> {
        self.palette
            .read_with(self.cx, |palette, cx| match &palette.page.as_ref()?.view {
                PageView::Sessions(view) => view.read(cx).selected().cloned(),
                _ => None,
            })
    }

    fn briefing(&self) -> Option<Briefing> {
        self.palette
            .read_with(self.cx, |palette, cx| match &palette.page.as_ref()?.view {
                PageView::Briefing(view) => view.read(cx).briefing().cloned(),
                _ => None,
            })
    }

    fn page_is_open(&self) -> bool {
        self.palette
            .read_with(self.cx, |palette, _| palette.page.is_some())
    }

    fn requests(&self) -> Vec<String> {
        self.computer.requests.lock().unwrap().clone()
    }

    fn started(&self) -> Vec<(String, &'static str)> {
        self.computer.started.lock().unwrap().clone()
    }

    fn resumed(&self) -> Vec<(String, String)> {
        self.computer.resumed.lock().unwrap().clone()
    }

    fn opened(&self) -> Vec<(String, OpenIn)> {
        self.computer.opened.lock().unwrap().clone()
    }
}

impl Computer {
    fn editors(&self) -> Vec<&'static codepick_core::Editor> {
        if self.no_editors {
            return Vec::new();
        }
        EDITORS.map(editor::find).into()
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

fn with_sessions() -> Computer {
    let sessions = vec![
        session("new", 60, "Build search", "Done.\nTest it too?"),
        session("old", 9000, "Start the project", "Started."),
    ];
    Computer {
        sessions: [("signal", sessions)].into(),
        ..three()
    }
}

#[gpui::test]
fn a_waiting_agent_is_found_and_its_session_continued(cx: &mut TestAppContext) {
    let mut window = Window::open(with_sessions(), cx);
    window.write("waiting");
    assert_eq!(window.hits(), ["signal"]);
    window.press("secondary-s");
    let newest = window.session().unwrap();
    assert_eq!((&*newest.id, newest.question), ("new", true));
    assert!(newest.commits.is_empty());
    window.press("down");
    let old = window.session().unwrap();
    assert_eq!(
        (&*old.id, &*old.commits),
        ("old", &["feat: meanwhile".to_owned()][..])
    );
    window.press("down up enter");
    assert_eq!(window.resumed(), [("signal".into(), "old".into())]);
    // Enter did not also open the project.
    assert_eq!(window.opened(), []);
}

#[gpui::test]
fn the_sessions_give_the_keys_back(cx: &mut TestAppContext) {
    let mut window = Window::open(with_sessions(), cx);
    // For a project without sessions.
    window.press("secondary-s");
    assert!(window.page_is_open());
    assert_eq!(window.session(), None);
    window.press("enter escape");
    assert!(!window.page_is_open());
    window.write("not");
    assert_eq!(window.hits(), ["notes"]);
}

#[gpui::test]
fn sessions_in_an_unknown_format_are_not_passed_over(cx: &mut TestAppContext) {
    let computer = Computer {
        strange_sessions: true,
        no_editor: true,
        ..with_sessions()
    };
    let mut window = Window::open(computer, cx);
    let text = "Some sessions of Agent could not be read · #";
    assert!(window.notice().unwrap().starts_with(text));
    window.press("down secondary-s");
    assert!(window.notice().unwrap().starts_with(text));
    // What could be read is there all the same.
    assert_eq!(window.session().unwrap().id, "new");
    window.press("enter");
    let notice = window.notice().unwrap();
    assert!(
        notice.starts_with("No known terminal was found · #"),
        "{notice}"
    );
}

const ANSWER: &str = r#"{"next": "Test the search", "state": "Built.", "changed": ["Search"]}"#;

fn with_history() -> Computer {
    let commit = Commit {
        sha: "abc1234".to_owned(),
        at: unix_now() - 100,
        subject: "feat: search".to_owned(),
        by_agent: true,
        ..Commit::default()
    };
    let state = ProjectState::assess(Status::default(), Some(commit.clone()), vec![commit]);
    Computer {
        states: [("signal", state)].into(),
        answer: Some(ANSWER),
        ..with_sessions()
    }
}

#[gpui::test]
fn nothing_is_sent_until_the_user_asks_for_a_summary(cx: &mut TestAppContext) {
    let mut window = Window::open(with_history(), cx);
    window.press("down secondary-b");
    let briefing = window.briefing().unwrap();
    assert_eq!((briefing.sessions.len(), briefing.summary), (2, None));
    assert_eq!(window.requests(), [""; 0]);

    window.press("secondary-r");
    let summary = window.briefing().unwrap().summary.unwrap();
    assert_eq!(
        (&*summary.by, &*summary.text.next),
        ("agent", "Test the search")
    );
    let [request] = &window.requests()[..] else {
        panic!("one request")
    };
    assert!(request.contains("[agent] feat: search"), "{request}");
    // Kept, and shown in the list as long as it is true.
    window.store.read_with(window.cx, |store, _| {
        let steps: Vec<_> = store.items().iter().map(|item| item.next_step()).collect();
        assert_eq!(steps, [None, Some("Test the search"), None]);
    });
    window.press("escape secondary-b");
    assert!(!window.briefing().unwrap().is_outdated());
    assert_eq!(window.requests().len(), 1);
}

#[gpui::test]
fn a_summary_goes_on_without_its_page_and_only_once(cx: &mut TestAppContext) {
    let mut window = Window::open(with_history(), cx);
    window.press("down secondary-b");
    // All before the agent gets to answer.
    let keys = if cfg!(target_os = "macos") {
        "cmd-r cmd-r escape cmd-b cmd-r"
    } else {
        "ctrl-r ctrl-r escape ctrl-b ctrl-r"
    };
    for key in keys.split(' ') {
        let key = gpui::Keystroke::parse(key).unwrap();
        window
            .cx
            .update(|window, cx| window.dispatch_keystroke(key, cx));
    }
    // The page opened anew knows about it.
    let busy = window.palette.read_with(window.cx, |palette, cx| {
        let page = palette.page.as_ref().map(|page| &page.view);
        matches!(page, Some(PageView::Briefing(view)) if view.read(cx).is_summarizing())
    });
    assert!(busy);
    window.cx.run_until_parked();
    assert_eq!(window.requests().len(), 1);
    assert!(window.briefing().unwrap().summary.is_some());
}

#[gpui::test]
fn what_is_understood_no_longer_counts(cx: &mut TestAppContext) {
    let mut window = Window::open(with_history(), cx);
    window.press("down secondary-b");
    window.press("secondary-u");
    assert!(!window.page_is_open());
    assert_eq!(window.notice().as_deref(), Some("Marked as understood"));
    let note = window.computer.notes.lock().unwrap()[Path::new("/work/signal")].clone();
    assert_eq!(note.understood.as_deref(), Some("abc1234"));
    window.store.read_with(window.cx, |store, _| {
        let state = store.items()[1].inspection.state().unwrap();
        assert_eq!(state.unseen, 0);
    });
    // The list has its keys back.
    window.write("not");
    assert_eq!(window.hits(), ["notes"]);
}

#[gpui::test]
fn a_failed_briefing_says_why_and_stays_open(cx: &mut TestAppContext) {
    let computer = Computer {
        answer: Some("I would rather not."),
        notes_are_locked: true,
        ..with_history()
    };
    let mut window = Window::open(computer, cx);
    window.press("down secondary-b");
    for (key, text) in [
        ("secondary-r", "Agent did not answer with a summary · #"),
        ("secondary-u", "This could not be saved · #"),
    ] {
        window.press(key);
        let notice = window.notice().unwrap();
        assert!(notice.starts_with(text), "{notice}");
        assert_eq!(window.briefing().unwrap().summary, None);
    }
    // Can be tried again.
    window.press("secondary-r");
    assert_eq!(window.requests().len(), 2);
}

#[gpui::test]
fn briefing_without_an_agent_or_a_repository(cx: &mut TestAppContext) {
    let computer = Computer {
        damaged: vec!["atlas"],
        ..three()
    };
    let mut window = Window::open(computer, cx);
    // From the menu.
    window.press("secondary-k down down enter");
    assert_eq!(window.briefing().unwrap().state, None);
    assert!(window.notice().unwrap().contains(" · #"));
    window.press("secondary-r secondary-u");
    assert_eq!(window.requests(), [""; 0]);
    assert!(window.page_is_open());
    window.press("secondary-s escape");
    assert!(!window.page_is_open());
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
