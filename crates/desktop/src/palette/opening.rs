//! Opening projects, and choosing what with.

use codepick_core::Opener;

use super::*;

/// Whose program is named.
#[derive(Clone)]
enum Subject {
    Project(Arc<Project>),
    All,
    /// Of all, to open this one: there is nothing yet that could.
    First(Arc<Project>),
}

impl Palette {
    /// Closes the window once the program has started; a failure stays on screen.
    pub(super) fn open(
        &mut self,
        hit: usize,
        how: OpenIn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.results.project(hit).cloned() else {
            return;
        };
        self.select(hit, cx);
        if project.opener.is_some() {
            self.launch(project, how, cx);
        } else if let Some(opener) = self.settings.read(cx).opener() {
            // Chosen just now, and not in the list yet.
            self.launch(with(&project, opener), how, cx);
        } else {
            self.ask_opener(window, cx);
        }
    }

    fn launch(&self, project: Arc<Project>, how: OpenIn, cx: &mut Context<Self>) {
        let opening = self.store.read(cx).open(project, how, cx);
        self.close_after(opening, cx);
    }

    /// Nothing is installed that is known, so the user has to say it once.
    fn ask_opener(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let openers = self.settings.read(cx).openers(None);
        let mut items: Vec<_> = openers
            .iter()
            .map(|opener| MenuItem::new(wording::opener(opener), OpenAllWith(opener.id())))
            .collect();
        items.push(MenuItem::new(
            wording::texts().name_opener,
            NameOpenerForAll,
        ));
        self.show_menu(items, window, cx);
        self.tell(wording::texts().ask_opener, cx);
    }

    pub(super) fn open_all_with(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(project) = self.selected() {
            self.adopt(&project, id, cx);
        }
    }

    fn adopt(&mut self, project: &Project, id: String, cx: &mut Context<Self>) {
        let openers = self.settings.read(cx).openers(Some(&id));
        let opener = openers.into_iter().find(|opener| opener.id() == id);
        self.open_with_from_now_on(id, cx);
        if let Some(opener) = opener {
            self.launch(with(project, opener), OpenIn::SameWindow, cx);
        }
    }

    fn open_with_from_now_on(&self, id: String, cx: &mut Context<Self>) {
        self.settings.update(cx, |settings, cx| {
            settings.change(Change::Opener(Some(id)), cx);
        });
    }

    pub(super) fn choose_opener(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

    pub(super) fn name_opener_of_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(project) = self.selected() {
            self.name_opener(Subject::Project(project), window, cx);
        }
    }

    pub(super) fn name_opener_of_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.name_opener(Subject::All, window, cx);
    }

    pub(super) fn name_first_opener(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(project) = self.selected() {
            self.name_opener(Subject::First(project), window, cx);
        }
    }

    /// Asks for a program of the user's own.
    fn name_opener(&mut self, subject: Subject, window: &mut Window, cx: &mut Context<Self>) {
        self.notice = None;
        let settings = self.settings.read(cx);
        let (project, title, now) = match &subject {
            Subject::Project(project) => {
                let own = project.own_opener.as_deref();
                let named = own.and_then(|id| settings.openers(Some(id)).pop());
                (Some(project.clone()), project.name.clone(), named)
            }
            Subject::All | Subject::First(_) => {
                let title = wording::texts().all_projects.to_owned();
                (None, title, settings.opener())
            }
        };
        // Only what was typed before is worth to be changed.
        let command = match now {
            Some(Opener::Program(command)) => command,
            _ => String::new(),
        };
        let view = cx.new(|cx| CommandView::new(title, &command, window, cx));
        view.focus_handle(cx).focus(window, cx);
        let left = subject.clone();
        let on_named = move |this: &mut Self,
                             view: &Entity<CommandView>,
                             named: &Named,
                             window: &mut Window,
                             cx: &mut Context<Self>| {
            let finding = this.store.read(cx).find_program(named.0.clone(), cx);
            let (subject, shown) = (subject.clone(), view.downgrade());
            this.then(finding, window, cx, move |this, id, window, cx| {
                // Else the user has gone back meanwhile.
                if shown.upgrade().is_some() {
                    this.leave_naming(&subject, window, cx);
                    this.use_named(subject, id, window, cx);
                }
            });
        };
        self.page = Some(Page {
            project,
            _subscriptions: vec![
                cx.subscribe_in(&view, window, on_named),
                cx.subscribe_in(
                    &view,
                    window,
                    move |this, _, _: &DismissEvent, window, cx| {
                        this.leave_naming(&left, window, cx);
                    },
                ),
            ],
            view: PageView::Command(view),
        });
        cx.notify();
    }

    fn use_named(
        &mut self,
        subject: Subject,
        id: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match subject {
            Subject::Project(project) => self.set_opener(project, Some(id), window, cx),
            Subject::All => self.open_with_from_now_on(id, cx),
            Subject::First(project) => self.adopt(&project, id, cx),
        }
    }

    /// Back to where the user came from.
    fn leave_naming(&mut self, subject: &Subject, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(subject, Subject::All) {
            self.close_page(window, cx);
            return;
        }
        self.show_settings(window, cx);
        if let Some(PageView::Settings(view)) = self.page.as_ref().map(|page| &page.view) {
            view.update(cx, |view, cx| {
                view.select_title(wording::texts().opener, cx);
            });
        }
    }

    pub(super) fn use_opener(
        &mut self,
        id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(project) = self.selected() {
            self.set_opener(project, id, window, cx);
        }
    }

    fn set_opener(
        &mut self,
        project: Arc<Project>,
        id: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saving = self.store.read(cx).set_opener(project, id, cx);
        self.then(saving, window, cx, |this, (), _, cx| {
            this.saved(wording::texts().saved, cx);
        });
    }
}

fn with(project: &Project, opener: Opener) -> Arc<Project> {
    Arc::new(Project {
        opener: Some(opener),
        ..project.clone()
    })
}
