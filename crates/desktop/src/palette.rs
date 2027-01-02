//! The window's one view: search, results, details and commands.

mod briefing;
mod command;
mod decisions;
mod menu;
mod note;
mod opening;
mod page;
mod results;
mod row;
mod sessions;
mod settings;
#[cfg(test)]
mod tests;
mod view;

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
use decisions::DecisionsView;
use menu::{ActionsMenu, Chosen, MenuItem};
use note::NoteView;
use results::{Entry, Results};
use sessions::{Resume, SessionsView};
use settings::SettingsView;
use view::name_search;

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
    Decisions(Entity<DecisionsView>),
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
                // The state follows, if it changed.
                StoreEvent::Asked => {}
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
                                store.relist(cx)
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

    /// Goes on with what a task led to; a failure is told.
    fn then<T: 'static>(
        &self,
        task: Task<Result<T, Failure>>,
        window: &Window,
        cx: &mut Context<Self>,
        next: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            // An error means that the window has closed.
            this.update_in(cx, |this, window, cx| match result {
                Ok(value) => next(this, value, window, cx),
                Err(failure) => this.tell(wording::failure(&failure), cx),
            })
            .ok();
        })
        .detach();
    }

    /// Something was saved that the list shows.
    fn saved(&mut self, notice: &'static str, cx: &mut Context<Self>) {
        self.store.update(cx, |store, cx| store.relist(cx));
        self.tell(notice, cx);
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
            MenuItem::new(wording::texts().decisions, ShowDecisions),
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
            this.update_in(cx, |this, window, cx| {
                let adding = this.store.read(cx).add(folder.clone(), cx);
                this.then(adding, window, cx, |this, (), window, cx| {
                    // A search could keep it out of sight.
                    this.search
                        .update(cx, |search, cx| search.set_value("", window, cx));
                    this.added = Some(folder);
                    this.saved(wording::texts().added, cx);
                });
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

    fn show_decisions(
        &mut self,
        project: Arc<Project>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.notice = None;
        let reading = self.store.read(cx).decisions(project.clone(), cx);
        let view = cx.new(|cx| DecisionsView::new(project.name.clone(), cx));
        view.focus_handle(cx).focus(window, cx);
        let shown = view.downgrade();
        cx.spawn(async move |this, cx| {
            let (decisions, failures) = reading.await;
            // An error means that the user has gone back or closed the window.
            shown.update(cx, |view, cx| view.show(decisions, cx)).ok();
            if let Some(failure) = failures.first() {
                let text = wording::failure(failure);
                this.update(cx, |this, cx| this.tell(text, cx)).ok();
            }
        })
        .detach();
        self.page = Some(Page {
            project: Some(project),
            _subscriptions: vec![cx.subscribe_in(
                &view,
                window,
                |this, _, _: &DismissEvent, window, cx| this.close_page(window, cx),
            )],
            view: PageView::Decisions(view),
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
                        this.name_opener_of_all(window, cx);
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
        self.then(reading, window, cx, move |this, memo, window, cx| {
            this.open_note(project, &memo, window, cx);
        });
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
        self.then(saving, window, cx, |this, (), window, cx| {
            this.close_page(window, cx);
            this.saved(wording::texts().saved, cx);
        });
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
                self.then(saving, window, cx, |this, (), window, cx| {
                    this.close_page(window, cx);
                    // What counts as new depends on it.
                    this.store.update(cx, |store, cx| store.reload(cx));
                    this.tell(wording::texts().marked_understood, cx);
                });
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
}
