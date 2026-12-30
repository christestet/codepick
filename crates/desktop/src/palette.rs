//! The window's one view: search, results, details and commands.

mod briefing;
mod command;
mod menu;
mod note;
mod page;
mod results;
mod row;
mod sessions;
mod settings;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use codepick_core::{Briefing, Change, Memo, OpenIn, Project};
use gpui::{
    App, ClipboardItem, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, ListAlignment, ListState, MouseButton, Render, Role, SharedString,
    Subscription, Task, Window, div, img, list, prelude::*, px,
};
use gpui_base::input::{Input, InputAccessibility, InputEvent, InputState};

use crate::actions::*;
use crate::assets::{Icon, LOGO};
use crate::settings::{SettingsEvent, SettingsStore};
use crate::store::{Inspection, Prepared, ProjectStore, StoreEvent, unix_now};
use crate::theme::ActiveTheme;
use crate::trace::Failure;
use crate::ui::{
    Command, NoFolderDialog, TEXT_BODY, TEXT_DETAIL, TEXT_SEARCH, TEXT_TITLE, ask_for_folder, icon,
};
use crate::watch::Place;
use crate::wording;
use briefing::{BriefingEvent, BriefingView};
use command::{CommandView, Named};
use menu::{ActionsMenu, Chosen, MenuItem};
use note::NoteView;
use results::{Entry, Results};
use sessions::{Resume, SessionsView};
use settings::SettingsView;

pub struct Palette {
    store: Entity<ProjectStore>,
    settings: Entity<SettingsStore>,
    search: Entity<InputState>,
    results: Results,
    list: ListState,
    /// To be selected once it is in the list.
    added: Option<PathBuf>,
    menu: Option<OpenMenu>,
    page: Option<Page>,
    /// Short feedback at the bottom, until the next key press changes something.
    notice: Option<SharedString>,
    home: Option<PathBuf>,
    _subscriptions: [Subscription; 3],
}

/// Takes the place of the list.
struct Page {
    /// What it is about, whatever happens to the list meanwhile.
    project: Option<Arc<Project>>,
    view: PageView,
    _subscriptions: Vec<Subscription>,
}

enum PageView {
    Sessions(Entity<SessionsView>),
    Briefing(Entity<BriefingView>),
    Settings(Entity<SettingsView>),
    Note(Entity<NoteView>),
    Command(Entity<CommandView>),
}

struct OpenMenu {
    view: Entity<ActionsMenu>,
    _subscriptions: [Subscription; 2],
}

/// The user is done with the window.
impl EventEmitter<DismissEvent> for Palette {}

impl Focusable for Palette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.search.focus_handle(cx)
    }
}

impl Palette {
    pub fn new(
        store: Entity<ProjectStore>,
        settings: Entity<SettingsStore>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = cx.new(|cx| {
            let mut input = InputState::new(window, cx);
            name_search(&mut input, window, cx);
            input
        });
        let subscriptions = [
            cx.subscribe(&search, |this, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    this.notice = None;
                    this.find(None, cx);
                }
            }),
            cx.subscribe(&store, |this, _, event, cx| match event {
                StoreEvent::ListChanged | StoreEvent::StateChanged => {
                    let before = this.results.selected();
                    let items = this.store.read(cx).items();
                    let listed =
                        |path: &mut PathBuf| items.iter().any(|item| item.project.path == *path);
                    if let Some(added) = this.added.take_if(listed) {
                        this.find(Some(added), cx);
                        this.list
                            .scroll_to_reveal_item(this.results.selected_entry());
                        return;
                    }
                    let keep = this.results.selected_project().map(|p| p.path.clone());
                    this.find(keep.clone(), cx);
                    // If it is gone, the next one takes its place.
                    if this.results.selected_project().map(|p| &p.path) != keep.as_ref() {
                        let last = this.results.len().saturating_sub(1);
                        this.results.select(before.min(last));
                        this.list
                            .scroll_to_reveal_item(this.results.selected_entry());
                    }
                }
                StoreEvent::Failed(failure) => this.tell(wording::failure(failure), cx),
                StoreEvent::Summarized(project, briefing) => {
                    this.summarized(project, briefing.as_deref(), cx);
                }
            }),
            cx.subscribe_in(
                &settings,
                window,
                |this, _, event, window, cx| match event {
                    SettingsEvent::Changed(change) => {
                        this.notice = None;
                        this.store.update(cx, |store, cx| match change {
                            // Its sessions come or go, and projects with them.
                            Change::UseAgent { .. } => store.refresh(cx),
                            Change::SearchIn { .. } | Change::FromSessions(_) => store.discover(cx),
                            // The search goes by what the list says.
                            Change::Hide { .. } | Change::Language(_) | Change::Opener(_) => {
                                store.reload(cx)
                            }
                            _ => {}
                        });
                        if matches!(change, Change::Language(_)) {
                            this.search
                                .update(cx, |search, cx| name_search(search, window, cx));
                            cx.refresh_windows();
                        }
                        if matches!(change, Change::Hide { hidden: true, .. }) {
                            this.tell(wording::texts().hidden, cx);
                        }
                        cx.notify();
                    }
                    SettingsEvent::Failed(failure) => this.tell(wording::failure(failure), cx),
                },
            ),
        ];
        settings.update(cx, SettingsStore::look_around);
        let mut palette = Self {
            store,
            settings,
            search,
            results: Results::default(),
            list: ListState::new(0, ListAlignment::Top, px(200.)),
            added: None,
            menu: None,
            page: None,
            notice: None,
            home: std::env::home_dir(),
            _subscriptions: subscriptions,
        };
        palette.find(None, cx);
        palette
    }

    fn find(&mut self, keep: Option<PathBuf>, cx: &mut Context<Self>) {
        let query = self.search.read(cx).value();
        let kept = keep.is_some();
        let results = Results::find(self.store.read(cx), &query, keep);
        // A state that arrives must not move the list under the pointer.
        if results.entries() != self.results.entries() || !kept {
            self.list.reset(results.entries().len());
            self.list.scroll_to_reveal_item(results.selected_entry());
        }
        self.results = results;
        cx.notify();
    }

    fn select(&mut self, hit: usize, cx: &mut Context<Self>) {
        self.results.select(hit);
        self.reveal_selection(cx);
    }

    fn move_by(&mut self, step: isize, cx: &mut Context<Self>) {
        self.results.move_by(step);
        self.reveal_selection(cx);
    }

    fn reveal_selection(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.list
            .scroll_to_reveal_item(self.results.selected_entry());
        cx.notify();
    }

    pub fn tell(&mut self, notice: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.notice = Some(notice.into());
        cx.notify();
    }

    fn selected(&self) -> Option<Arc<Project>> {
        self.results.selected_project().cloned()
    }

    /// What the page is about, else the selected project.
    fn subject(&self) -> Option<Arc<Project>> {
        let page = self.page.as_ref().and_then(|page| page.project.clone());
        page.or_else(|| self.selected())
    }

    /// Closes the window once the program has started; a failure stays on screen.
    fn open(&mut self, hit: usize, how: OpenIn, cx: &mut Context<Self>) {
        let Some(project) = self.results.project(hit).cloned() else {
            return;
        };
        self.select(hit, cx);
        let opening = self.store.read(cx).open(project, how, cx);
        self.close_after(opening, cx);
    }

    fn close_after(&self, starting: Task<Result<(), Failure>>, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let started = starting.await;
            this.update(cx, |this, cx| match started {
                Ok(()) => cx.emit(DismissEvent),
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    fn show_actions(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.selected() else {
            return;
        };
        let pin = if project.pinned() {
            wording::texts().unpin
        } else {
            wording::texts().pin
        };
        let mut items = vec![
            MenuItem::new(wording::texts().open, Open),
            MenuItem::new(wording::texts().open_in_new_window, OpenInNewWindow),
            MenuItem::new(wording::texts().briefing, ShowBriefing),
            MenuItem::new(wording::texts().sessions, ShowSessions),
        ];
        let agents = self.settings.read(cx).agents();
        if let Some(agent) = agents.first() {
            items.push(MenuItem::new(wording::new_session_with(agent), StartAgent));
        }
        if agents.len() > 1 {
            items.push(MenuItem::new(wording::texts().choose_agent, ChooseAgent));
        }
        items.extend([
            MenuItem::new(wording::texts().edit_note_and_status, ShowNote),
            MenuItem::new(wording::texts().choose_opener, ChooseOpener),
            MenuItem::new(pin, TogglePin),
            MenuItem::new(wording::texts().reveal, Reveal),
            MenuItem::new(wording::texts().copy_path, CopyPath),
            MenuItem::new(wording::texts().add_project, AddProject),
        ]);
        if !project.pinned() {
            items.push(MenuItem::new(wording::texts().hide, Hide));
        }
        items.push(MenuItem::new(wording::texts().settings, ShowSettings));
        items.push(MenuItem::new(wording::texts().quit, Quit));
        self.show_menu(items, window, cx);
    }

    fn show_menu(&mut self, items: Vec<MenuItem>, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        let view = cx.new(|cx| ActionsMenu::new(items, cx));
        view.focus_handle(cx).focus(window, cx);
        self.menu = Some(OpenMenu {
            _subscriptions: [
                cx.subscribe_in(&view, window, |this, _, chosen: &Chosen, window, cx| {
                    this.close_menu(window, cx);
                    window.dispatch_action(chosen.0.boxed_clone(), cx);
                }),
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close_menu(window, cx);
                }),
            ],
            view,
        });
        cx.notify();
    }

    fn choose_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let agents = self.settings.read(cx).agents();
        if agents.is_empty() {
            self.tell(wording::texts().no_agent, cx);
        } else if self.selected().is_some() {
            let items = agents.into_iter().map(|agent| {
                MenuItem::new(
                    wording::new_session_with(agent),
                    StartCertainAgent(agent.id),
                )
            });
            self.show_menu(items.collect(), window, cx);
        }
    }

    fn add_project(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        let chosen = ask_for_folder(wording::texts().add, cx);
        cx.spawn_in(window, async move |this, cx| {
            let folder = match chosen.await {
                Ok(Some(folder)) => folder,
                Ok(None) => return,
                Err(NoFolderDialog) => {
                    // An error here and below means that the window has closed.
                    this.update(cx, |this, cx| {
                        this.tell(wording::texts().no_folder_dialog, cx);
                    })
                    .ok();
                    return;
                }
            };
            let Ok(adding) =
                this.update(cx, |this, cx| this.store.read(cx).add(folder.clone(), cx))
            else {
                return;
            };
            let added = adding.await;
            this.update_in(cx, |this, window, cx| match added {
                Ok(()) => {
                    // A search could keep it out of sight.
                    this.search
                        .update(cx, |search, cx| search.set_value("", window, cx));
                    this.added = Some(folder);
                    this.store.update(cx, |store, cx| store.reload(cx));
                    this.tell(wording::texts().added, cx);
                }
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    fn choose_opener(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(project) = self.selected() else {
            return;
        };
        let own = project.own_opener.as_deref();
        let openers = self.settings.read(cx).openers(own);
        let is_own = openers.iter().any(|opener| Some(&*opener.id()) == own);
        let automatic = MenuItem::new(wording::texts().automatic, UseOpener(None));
        let mut items = vec![automatic.in_effect(!is_own)];
        items.extend(openers.iter().map(|opener| {
            let id = opener.id();
            let in_effect = Some(&*id) == own;
            MenuItem::new(wording::opener(opener), UseOpener(Some(id))).in_effect(in_effect)
        }));
        items.push(MenuItem::new(wording::texts().name_opener, NameOpener));
        self.show_menu(items, window, cx);
    }

    /// Asks for a program that opens this project, or all of them.
    fn name_opener(
        &mut self,
        project: Option<Arc<Project>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = None;
        let settings = self.settings.read(cx);
        let now = match &project {
            Some(project) => project.own_opener.as_deref(),
            None => settings.settings().opener.as_deref(),
        };
        // Only what was typed before is worth to be changed.
        let named = now.and_then(|id| settings.openers(Some(id)).pop());
        let command = match named {
            Some(codepick_core::Opener::Program(command)) => command,
            _ => String::new(),
        };
        let title = match &project {
            Some(project) => project.name.clone(),
            None => wording::texts().all_projects.to_owned(),
        };
        let view = cx.new(|cx| CommandView::new(title, &command, window, cx));
        view.focus_handle(cx).focus(window, cx);
        let about = project.clone();
        self.page = Some(Page {
            project: project.clone(),
            _subscriptions: vec![
                cx.subscribe_in(
                    &view,
                    window,
                    move |this, view, named: &Named, window, cx| {
                        let finding = this.store.read(cx).find_program(named.0.clone(), cx);
                        let (project, shown) = (about.clone(), view.downgrade());
                        cx.spawn_in(window, async move |this, cx| {
                            let found = finding.await;
                            // The user has gone back meanwhile.
                            if shown.upgrade().is_none() {
                                return;
                            }
                            this.update_in(cx, |this, window, cx| match (found, project) {
                                (Ok(id), Some(project)) => {
                                    this.close_page(window, cx);
                                    this.set_opener(project, Some(id), cx);
                                }
                                (Ok(id), None) => {
                                    this.back_to_settings(window, cx);
                                    this.settings.update(cx, |settings, cx| {
                                        settings.change(Change::Opener(Some(id)), cx);
                                    });
                                }
                                (Err(failure), _) => this.tell(wording::failure(&failure), cx),
                            })
                            .ok();
                        })
                        .detach();
                    },
                ),
                cx.subscribe_in(
                    &view,
                    window,
                    move |this, _, _: &DismissEvent, window, cx| {
                        if project.is_some() {
                            this.close_page(window, cx);
                        } else {
                            this.back_to_settings(window, cx);
                        }
                    },
                ),
            ],
            view: PageView::Command(view),
        });
        cx.notify();
    }

    /// To what opens projects, where the user came from.
    fn back_to_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_settings(window, cx);
        if let Some(PageView::Settings(view)) = self.page.as_ref().map(|page| &page.view) {
            view.update(cx, |view, cx| {
                view.select_title(wording::texts().opener, cx);
            });
        }
    }

    fn use_opener(&mut self, id: Option<String>, cx: &mut Context<Self>) {
        if let Some(project) = self.selected() {
            self.set_opener(project, id, cx);
        }
    }

    fn set_opener(&mut self, project: Arc<Project>, id: Option<String>, cx: &mut Context<Self>) {
        let saving = self.store.read(cx).set_opener(project, id, cx);
        cx.spawn(async move |this, cx| {
            let saved = saving.await;
            this.update(cx, |this, cx| match saved {
                Ok(()) => {
                    this.store.update(cx, |store, cx| store.reload(cx));
                    this.tell(wording::texts().saved, cx);
                }
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Without an id, with the preferred one.
    fn start_agent(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        let Some(project) = self.subject() else {
            return;
        };
        let agents = self.settings.read(cx).agents();
        let agent = agents
            .into_iter()
            .find(|agent| id.is_none_or(|id| agent.id == id));
        let Some(agent) = agent else {
            self.tell(wording::texts().no_agent, cx);
            return;
        };
        let starting = self.store.read(cx).start_agent(project, agent, cx);
        self.close_after(starting, cx);
    }

    /// Whatever is open makes way.
    pub fn visit(&mut self, place: Place, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        match place {
            Place::Settings => self.show_settings(window, cx),
            Place::Sessions(project) => self.show_sessions(project, window, cx),
            Place::Briefing(project) => self.show_briefing(project, window, cx),
            Place::Note(project) => self.show_note(project, window, cx),
        }
    }

    fn show_sessions(
        &mut self,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = None;
        let history = self.store.read(cx).history(project.clone(), cx);
        let view = cx.new(|cx| SessionsView::new(project.name.clone(), cx));
        view.focus_handle(cx).focus(window, cx);
        let shown = view.downgrade();
        cx.spawn(async move |this, cx| {
            let (sessions, failures) = history.await;
            // An error means that the user has gone back or closed the window.
            shown.update(cx, |view, cx| view.show(sessions, cx)).ok();
            if let Some(failure) = failures.first() {
                let text = wording::failure(failure);
                this.update(cx, |this, cx| this.tell(text, cx)).ok();
            }
        })
        .detach();
        self.page = Some(Page {
            project: Some(project.clone()),
            _subscriptions: vec![
                cx.subscribe(&view, move |this, _, resume: &Resume, cx| {
                    let project = project.clone();
                    let resuming = this.store.read(cx).resume(project, resume.0.clone(), cx);
                    this.close_after(resuming, cx);
                }),
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close_page(window, cx);
                }),
            ],
            view: PageView::Sessions(view),
        });
        cx.notify();
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        let Some(project) = self.selected() else {
            return;
        };
        if project.pinned() {
            self.tell(wording::texts().unpin_first, cx);
            return;
        }
        let change = Change::Hide {
            project: project.path.clone(),
            hidden: true,
        };
        self.settings
            .update(cx, |settings, cx| settings.change(change, cx));
    }

    fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        let view = cx.new(|cx| SettingsView::new(self.settings.clone(), self.store.clone(), cx));
        view.focus_handle(cx).focus(window, cx);
        self.page = Some(Page {
            project: None,
            _subscriptions: vec![
                cx.subscribe(&view, |this, _, _: &NoFolderDialog, cx| {
                    this.tell(wording::texts().no_folder_dialog, cx);
                }),
                cx.subscribe_in(
                    &view,
                    window,
                    |this, _, _: &settings::NameOpener, window, cx| {
                        this.name_opener(None, window, cx);
                    },
                ),
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close_page(window, cx);
                }),
            ],
            view: PageView::Settings(view),
        });
        cx.notify();
    }

    /// Opens once the note was read. If that fails there is nothing to change: saving would
    /// overwrite what is there.
    fn show_note(&mut self, project: Arc<Project>, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        let reading = self.store.read(cx).memo(project.clone(), cx);
        cx.spawn_in(window, async move |this, cx| {
            let memo = reading.await;
            this.update_in(cx, |this, window, cx| match memo {
                Ok(memo) => this.open_note(project, &memo, window, cx),
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    fn open_note(
        &mut self,
        project: Arc<Project>,
        memo: &Memo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| NoteView::new(project.name.clone(), memo, window, cx));
        view.focus_handle(cx).focus(window, cx);
        self.page = Some(Page {
            project: Some(project.clone()),
            _subscriptions: vec![
                cx.subscribe_in(
                    &view,
                    window,
                    move |this, _, save: &note::Save, window, cx| {
                        this.save_note(project.clone(), save.0.clone(), window, cx);
                    },
                ),
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close_page(window, cx);
                }),
            ],
            view: PageView::Note(view),
        });
        cx.notify();
    }

    /// The page stays until it is saved, so that nothing typed is lost.
    fn save_note(
        &mut self,
        project: Arc<Project>,
        memo: Memo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(excess) = memo.excess() {
            self.tell(wording::note_too_long(excess), cx);
            return;
        }
        let saving = self.store.read(cx).set_memo(project, memo, cx);
        cx.spawn_in(window, async move |this, cx| {
            let saved = saving.await;
            this.update_in(cx, |this, window, cx| match saved {
                Ok(()) => {
                    this.close_page(window, cx);
                    this.store.update(cx, |store, cx| store.reload(cx));
                    this.tell(wording::texts().saved, cx);
                }
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    fn show_briefing(
        &mut self,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = None;
        let preparing = self.store.read(cx).briefing(project.clone(), cx);
        let summarizing = self.store.read(cx).is_summarizing(&project.path);
        let view = cx.new(|cx| BriefingView::new(&project, summarizing, cx));
        view.focus_handle(cx).focus(window, cx);
        let shown = view.downgrade();
        cx.spawn(async move |this, cx| {
            let Prepared {
                briefing,
                agent,
                failures,
            } = preparing.await;
            let summary = briefing.summary.clone();
            // An error means that the user has gone back or closed the window.
            let on_screen = shown.update(cx, |view, cx| view.show(briefing, agent, cx));
            if let (Ok(()), Some(summary)) = (on_screen, summary) {
                this.update(cx, |this, cx| this.store.read(cx).seen(summary, cx))
                    .ok();
            }
            if let Some(failure) = failures.first() {
                let text = wording::failure(failure);
                this.update(cx, |this, cx| this.tell(text, cx)).ok();
            }
        })
        .detach();
        self.page = Some(Page {
            project: Some(project.clone()),
            _subscriptions: vec![
                cx.subscribe_in(&view, window, move |this, _, event, window, cx| {
                    this.on_briefing(project.clone(), event, window, cx);
                }),
                cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
                    this.close_page(window, cx);
                }),
            ],
            view: PageView::Briefing(view),
        });
        cx.notify();
    }

    fn on_briefing(
        &mut self,
        project: Arc<Project>,
        event: &BriefingEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = None;
        match event {
            BriefingEvent::Summarize(briefing, agent) => {
                self.store.update(cx, |store, cx| {
                    store.summarize((**briefing).clone(), agent, cx);
                });
            }
            BriefingEvent::Understood(commit) => {
                let saving = self.store.read(cx).understood(project, commit.clone(), cx);
                cx.spawn_in(window, async move |this, cx| {
                    let saved = saving.await;
                    this.update_in(cx, |this, window, cx| match saved {
                        Ok(()) => {
                            this.close_page(window, cx);
                            this.store.update(cx, |store, cx| store.reload(cx));
                            this.tell(wording::texts().marked_understood, cx);
                        }
                        Err(failure) => this.tell(wording::failure(&failure), cx),
                    })
                    .ok();
                })
                .detach();
            }
        }
    }

    fn summarized(&mut self, project: &Path, briefing: Option<&Briefing>, cx: &mut Context<Self>) {
        // Perhaps opened anew since then, perhaps another project's.
        if let Some(PageView::Briefing(view)) = self.page.as_ref().map(|page| &page.view)
            && view.read(cx).is_about(project)
        {
            view.update(cx, |view, cx| view.summarized(briefing.cloned(), cx));
            if let Some(summary) = briefing.and_then(|briefing| briefing.summary.clone()) {
                self.store.read(cx).seen(summary, cx);
            }
        }
    }

    fn close_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.page = None;
        self.notice = None;
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn close_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        self.search.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .id("header")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(64.))
            .px(px(18.))
            .border_b_1()
            .border_color(theme.line)
            // There is no title bar, so the empty parts of the header move the window.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(icon(Icon::Search, px(22.), theme.ink))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(TEXT_SEARCH)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(&self.search)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_DETAIL)
                    .text_color(theme.dim)
                    .child(wording::project_count(self.results.len())),
            )
            .child(Command::new(wording::texts().close, Dismiss).keys_only())
    }

    fn render_list(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let content = if self.results.is_empty() {
            self.render_empty(cx).into_any_element()
        } else {
            let now = unix_now();
            let entry = cx.processor(move |this, index, _: &mut Window, cx| {
                this.render_entry(index, now, cx)
            });
            list(self.list.clone(), entry)
                .size_full()
                .into_any_element()
        };
        div()
            .id("projects")
            .debug_selector(|| "projects".into())
            .role(Role::ListBox)
            .aria_label(wording::texts().projects)
            .flex_1()
            .min_h_0()
            .p(px(9.))
            .child(content)
    }

    fn render_entry(&self, index: usize, now: i64, cx: &Context<Self>) -> gpui::AnyElement {
        let store = self.store.read(cx);
        let hit = match self.results.entries().get(index) {
            Some(Entry::Section(section)) => {
                return row::heading(wording::section(*section), cx).into_any_element();
            }
            Some(Entry::Matches) => {
                return row::heading(wording::texts().results, cx).into_any_element();
            }
            Some(Entry::Hit(hit)) => *hit,
            None => return div().into_any_element(),
        };
        let Some(item) = self.results.item(hit).and_then(|i| store.items().get(i)) else {
            return div().into_any_element();
        };
        let selected = hit == self.results.selected();
        row::project_row(item, hit, selected, now, self.home.as_deref(), cx)
            .on_click(cx.listener(move |this, _, _, cx| this.open(hit, OpenIn::SameWindow, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    this.select(hit, cx);
                    this.show_actions(window, cx);
                }),
            )
            .into_any_element()
    }

    fn render_empty(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let store = self.store.read(cx);
        let (title, hint) = if store.is_loaded() {
            wording::empty(!store.items().is_empty())
        } else {
            (wording::texts().loading, "")
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child(
                div()
                    .text_size(TEXT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(TEXT_DETAIL)
                    .text_color(cx.theme().dim)
                    .child(hint),
            )
    }

    /// Always the same height, so that nothing jumps while selecting.
    fn render_details(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let store = self.store.read(cx);
        let item = self
            .results
            .item(self.results.selected())
            .and_then(|index| store.items().get(index));
        let text = item.map(|item| {
            let session = item.session.as_ref();
            let name = session.map_or(&item.project.name, |session| &session.title);
            let name = match item.next_step() {
                Some(step) => wording::next_step(step),
                None => name.clone(),
            };
            let noted = Some(&item.memo().text).filter(|text| !text.is_empty());
            let name = noted.cloned().unwrap_or(name);
            let titled = noted.is_some() || session.is_some() || item.next_step().is_some();
            match &item.inspection {
                Inspection::Known(state) if titled => (name, wording::details(state)),
                Inspection::Known(state) => {
                    let last = state.last_commit.as_ref();
                    let title = last.map(|commit| wording::last_commit(&commit.subject));
                    (title.unwrap_or(name), wording::details(state))
                }
                Inspection::Failed(failure) => (name, wording::failure(failure)),
                Inspection::Pending | Inspection::NoRepository => {
                    let origin = session.map(|s| wording::session_origin(s, unix_now()));
                    let kind = || wording::kind(item.project.kind).to_owned();
                    (name, origin.unwrap_or_else(kind))
                }
            }
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .gap(px(4.))
            .h(px(76.))
            .px(px(20.))
            .border_t_1()
            .border_color(theme.line)
            .bg(theme.details)
            .children(
                text.map(|(title, facts)| {
                    [
                        div()
                            .truncate()
                            .text_size(TEXT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                        div()
                            .truncate()
                            .text_size(TEXT_DETAIL)
                            .text_color(theme.dim)
                            .child(facts),
                    ]
                })
                .into_iter()
                .flatten(),
            )
    }

    fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(50.))
            .px(px(16.))
            .border_t_1()
            .border_color(theme.line)
            .bg(theme.footer)
            .child(img(LOGO).size(px(24.)).flex_none())
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.dim)
                    .child(concat!("Codepick ", env!("CODEPICK_VERSION"))),
            )
            .child(
                div()
                    .id("notice")
                    .role(Role::Status)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(TEXT_DETAIL)
                    .text_color(theme.accent)
                    .children(self.notice.clone()),
            )
            .map(|footer| match self.page.as_ref().map(|page| &page.view) {
                Some(PageView::Sessions(_)) => footer
                    .child(Command::new(wording::texts().new_session, StartAgent))
                    .child(Command::new(
                        wording::texts().continue_session,
                        ContinueSession,
                    ))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Briefing(_)) => footer
                    .child(Command::new(wording::texts().summarize, Summarize))
                    .child(Command::new(wording::texts().understood, Understood))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Settings(view)) => footer
                    .when(view.read(cx).can_change_keys(cx), |footer| {
                        footer.child(Command::new(wording::texts().change_keys, ChangeKeys))
                    })
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Note(_) | PageView::Command(_)) => footer
                    .child(Command::new(wording::texts().save, Save))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().cancel, Dismiss)),
                None if self.results.is_empty() => {
                    footer.child(Command::new(wording::texts().add_project, AddProject))
                }
                None => footer
                    .child(Command::new(wording::texts().open, Open))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().actions, ShowActions)),
            })
    }
}

/// What the empty search field says, also to a screen reader.
fn name_search(input: &mut InputState, window: &mut Window, cx: &mut Context<InputState>) {
    input.set_placeholder(wording::texts().search_placeholder, window, cx);
    input.set_accessibility(
        InputAccessibility::new(Some(Role::SearchInput))
            .with_label(Some(wording::texts().search_label.into())),
    );
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let menu = self.menu.as_ref().map(|menu| {
            div()
                .absolute()
                .right(px(12.))
                .bottom(px(56.))
                .child(menu.view.clone())
        });
        div()
            .key_context(if self.page.is_some() { PAGE } else { PALETTE })
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(theme.base)
            .text_color(theme.ink)
            // macOS and Windows round and frame the window themselves.
            .when(
                cfg!(any(target_os = "linux", target_os = "freebsd")),
                |root| root.rounded(px(13.)).border_1().border_color(theme.line),
            )
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &Open, _, cx| {
                this.open(this.results.selected(), OpenIn::SameWindow, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenInNewWindow, _, cx| {
                this.open(this.results.selected(), OpenIn::NewWindow, cx)
            }))
            .on_action(cx.listener(|this, result: &OpenResult, _, cx| {
                this.open(result.0, OpenIn::SameWindow, cx)
            }))
            .on_action(cx.listener(|this, _: &TogglePin, _, cx| {
                if let Some(project) = this.selected() {
                    this.store
                        .update(cx, |store, cx| store.toggle_pin(project, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                if let Some(project) = this.selected() {
                    let path = project.path.display().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(path));
                    this.tell(wording::texts().path_copied, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Reveal, _, cx| {
                if let Some(project) = this.selected() {
                    tracing::info!(path = %project.path.display(), "revealing");
                    cx.reveal_path(&project.path);
                }
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search
                    .update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(
                cx.listener(|this, _: &ShowActions, window, cx| this.show_actions(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowSessions, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_sessions(project, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowBriefing, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_briefing(project, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowNote, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_note(project, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &ShowSettings, window, cx| this.show_settings(window, cx)),
            )
            .on_action(cx.listener(|this, _: &StartAgent, _, cx| this.start_agent(None, cx)))
            .on_action(cx.listener(|this, agent: &StartCertainAgent, _, cx| {
                this.start_agent(Some(agent.0), cx);
            }))
            .on_action(
                cx.listener(|this, _: &ChooseAgent, window, cx| this.choose_agent(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ChooseOpener, window, cx| this.choose_opener(window, cx)),
            )
            .on_action(cx.listener(|this, _: &AddProject, window, cx| this.add_project(window, cx)))
            .on_action(cx.listener(|this, _: &NameOpener, window, cx| {
                if let Some(project) = this.selected() {
                    this.name_opener(Some(project), window, cx);
                }
            }))
            .on_action(cx.listener(|this, opener: &UseOpener, _, cx| {
                this.use_opener(opener.0.clone(), cx);
            }))
            .on_action(cx.listener(|this, _: &Hide, _, cx| this.hide(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &CloseWindow, _, cx| cx.emit(DismissEvent)))
            .map(|root| match self.page.as_ref().map(|page| &page.view) {
                Some(PageView::Sessions(view)) => root.child(view.clone()),
                Some(PageView::Briefing(view)) => root.child(view.clone()),
                Some(PageView::Settings(view)) => root.child(view.clone()),
                Some(PageView::Note(view)) => root.child(view.clone()),
                Some(PageView::Command(view)) => root.child(view.clone()),
                None => root
                    .child(self.render_header(cx))
                    .child(self.render_list(cx))
                    .child(self.render_details(cx)),
            })
            .child(self.render_footer(cx))
            .children(menu)
    }
}
