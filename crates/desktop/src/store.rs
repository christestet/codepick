//! The projects and their state, shared by all views.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use codepick_core::search::{Candidate, search};
use codepick_core::{
    Agent, Briefing, Catalog, EditorHistory, Error, Facts, History, Inspector, Launcher, Memo,
    News, Note, Notebook, OpenIn, Opener, Preferences, Project, ProjectState, Session, Summarizer,
    Summary, Transcripts, briefing, notices,
};
use futures::StreamExt;
use futures::stream;
use gpui::{App, AppContext, Context, EventEmitter, Task};

use crate::trace::{Failure, Operation};
use crate::wording;

/// Projects looked at in parallel; each one starts a few Git processes.
const INSPECTIONS: usize = 4;
/// Sessions shown of one project.
const SESSIONS: usize = 20;

/// The way to everything outside the program. Tests put in fakes.
#[derive(Clone)]
pub struct Services {
    pub catalog: Arc<dyn Catalog>,
    pub inspector: Arc<dyn Inspector>,
    pub launcher: Arc<dyn Launcher>,
    pub transcripts: Arc<dyn Transcripts>,
    pub notebook: Arc<dyn Notebook>,
    pub summarizer: Arc<dyn Summarizer>,
    pub preferences: Arc<dyn Preferences>,
    /// Where the user left off, from the editor's storage or Git.
    pub history: Arc<dyn EditorHistory>,
}

/// What is known about a project so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Inspection {
    #[default]
    Pending,
    Known(ProjectState),
    NoRepository,
    Failed(Failure),
}

impl Inspection {
    pub fn state(&self) -> Option<&ProjectState> {
        match self {
            Self::Known(state) => Some(state),
            Self::Pending | Self::NoRepository | Self::Failed(_) => None,
        }
    }
}

pub struct Item {
    pub project: Arc<Project>,
    pub inspection: Inspection,
    /// The newest one of any agent.
    pub session: Option<Session>,
    note: Note,
    candidate: Candidate,
    /// Whether that happened since everything was last to be looked at again.
    inspected: bool,
}

impl Item {
    fn new(project: Arc<Project>, note: Note, before: Option<Self>) -> Self {
        // What is known stays on screen until it was looked at again.
        let (inspection, session, inspected) = before
            .map(|item| (item.inspection, item.session, item.inspected))
            .unwrap_or_default();
        let mut item = Self {
            project,
            inspection,
            session,
            note,
            candidate: Candidate::default(),
            inspected,
        };
        item.describe();
        item
    }

    /// Makes what is known now what a search finds.
    fn describe(&mut self) {
        let Self { project, .. } = self;
        let state_text = self.inspection.state().map(|state| {
            let subject = state.last_commit.as_ref().map(|commit| &commit.subject);
            let subject = subject.map_or("", String::as_str);
            format!("{} {subject}", wording::details(state))
        });
        let opener = project.opener.as_ref();
        let context = format!(
            "{} {} {} {} {}",
            project.path.display(),
            opener.map_or("", Opener::name),
            wording::memo(&self.note.memo).unwrap_or_default(),
            state_text.unwrap_or_default(),
            self.session
                .as_ref()
                .map(wording::session)
                .unwrap_or_default()
        );
        self.candidate = Candidate::new(&project.name, &context, project.pinned());
    }

    /// What the user noted about it.
    pub fn memo(&self) -> &Memo {
        &self.note.memo
    }

    /// From a summary that still fits the facts.
    pub fn next_step(&self) -> Option<&str> {
        let summary = self.note.summary.as_ref()?;
        let mark = briefing::mark(self.inspection.state(), self.session.as_ref());
        (summary.mark == mark && !summary.text.next.is_empty()).then_some(&summary.text.next)
    }
}

pub enum StoreEvent {
    /// Projects came, went or moved.
    ListChanged,
    /// Only the state of projects changed, the list is the same.
    StateChanged,
    Failed(Failure),
    /// The agent is done with this project; without a briefing, it failed.
    Summarized(PathBuf, Option<Box<Briefing>>),
}

/// A briefing and what comes with it.
pub struct Prepared {
    pub briefing: Briefing,
    pub agent: Option<&'static Agent>,
    pub failures: Vec<Failure>,
}

pub struct ProjectStore {
    services: Services,
    items: Vec<Item>,
    loaded: bool,
    /// Whether the sessions have to be read with the next list.
    sessions_due: bool,
    /// Projects an agent is summarizing.
    summarizing: HashSet<PathBuf>,
    /// Replacing them cancels the run before.
    refresh: Task<()>,
    talks: Task<()>,
    discovery: Task<()>,
}

impl EventEmitter<StoreEvent> for ProjectStore {}

impl ProjectStore {
    pub fn new(services: Services, cx: &mut Context<Self>) -> Self {
        let mut store = Self {
            services,
            items: Vec::new(),
            loaded: false,
            sessions_due: true,
            summarizing: HashSet::new(),
            refresh: Task::ready(()),
            talks: Task::ready(()),
            discovery: Task::ready(()),
        };
        store.refresh(cx);
        store
    }

    pub fn items(&self) -> &[Item] {
        &self.items
    }

    pub fn is_loaded(&self) -> bool {
        self.loaded
    }

    /// Indices into [`Self::items`], best first.
    pub fn search(&self, query: &str) -> Vec<usize> {
        search(self.items.iter().map(|item| &item.candidate), query)
    }

    /// Looks at everything again, also for new projects.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.reload(cx);
        self.discover(cx);
    }

    /// Searches for projects nobody has opened yet. The list changes only if that led to
    /// something new.
    pub fn discover(&mut self, cx: &mut Context<Self>) {
        let operation = Operation::start("discover");
        let catalog = self.services.catalog.clone();
        let searching = cx.background_spawn(async move {
            let searched = operation.run(|| catalog.search());
            let failures = searched.problems.into_iter();
            let failures: Vec<_> = failures.map(|error| operation.failed(error)).collect();
            operation.run(|| tracing::info!(changed = searched.changed, "searched"));
            // Every failure was logged above.
            operation.finish(Ok(())).ok();
            (searched.changed, failures)
        });
        self.discovery = cx.spawn(async move |this, cx| {
            let (changed, failures) = searching.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| {
                if changed {
                    this.relist(cx);
                }
                for failure in failures {
                    cx.emit(StoreEvent::Failed(failure));
                }
            })
            .ok();
        });
    }

    /// Looks at every project for something worth telling, without touching the list: it may
    /// be on screen. Whatever is returned counts as told.
    pub fn news(&self, cx: &App) -> Task<News> {
        let services = self.services.clone();
        cx.background_spawn(async move {
            let settings = services.preferences.settings();
            if !settings.notify {
                return News::default();
            }
            let operation = Operation::start("look for news");
            let (facts, problems) = operation.run(|| facts(&services));
            for problem in problems {
                operation.failed(problem);
            }
            let now = unix_now();
            let told = operation.run(|| {
                let claim = |claim: notices::Claim| services.notebook.claim(claim, now);
                notices::news(&facts, &settings, now, claim)
            });
            // Nobody asked for it, so the log is the place for what went wrong.
            operation.finish(told).unwrap_or_default()
        })
    }

    /// Reads the list and looks at every project again.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        for item in &mut self.items {
            item.inspected = false;
        }
        self.sessions_due = true;
        self.relist(cx);
    }

    /// Reads the list again, for changes of Codepick itself. Shows it as soon as it is known;
    /// the states of projects that were not looked at yet follow one by one, as each one
    /// costs a few processes.
    pub fn relist(&mut self, cx: &mut Context<Self>) {
        let operation = Operation::start("reload");
        let Services {
            catalog,
            inspector,
            notebook,
            ..
        } = self.services.clone();
        let loading = cx.background_spawn(operation.follow(async move {
            let listing = catalog.load();
            let paths: Vec<_> = listing.projects.iter().map(|p| p.path.clone()).collect();
            (listing, notebook.read(&paths))
        }));
        self.refresh = cx.spawn(async move |this, cx| {
            let (listing, mut notes) = loading.await;
            let problems = listing.problems.into_iter().chain(notes.problems);
            let failures: Vec<_> = problems.map(|error| operation.failed(error)).collect();
            let projects = listing.projects.into_iter().map(|project| {
                let note = notes.notes.remove(&project.path).unwrap_or_default();
                (Arc::new(project), note)
            });
            let projects: Vec<_> = projects.collect();
            let listed = projects.len();
            let shown = this.update(cx, |this, cx| {
                this.set_projects(projects, cx);
                if this.sessions_due {
                    this.read_sessions(cx);
                }
                for failure in failures {
                    cx.emit(StoreEvent::Failed(failure));
                }
                this.to_inspect()
            });
            // An error here and below only means that the window is gone.
            let Ok(jobs) = shown else {
                return;
            };
            operation.run(|| tracing::info!(projects = listed, inspecting = jobs.len(), "listed"));
            let background = cx.background_executor().clone();
            let mut inspections = stream::iter(jobs)
                .map(|(index, project, understood)| {
                    let inspector = inspector.clone();
                    background.spawn(operation.follow(async move {
                        let result = inspector.inspect(&project, understood.as_deref());
                        (index, project, result)
                    }))
                })
                .buffer_unordered(INSPECTIONS);
            while let Some((index, project, result)) = inspections.next().await {
                let inspection = match result {
                    Ok(Some(state)) => Inspection::Known(state),
                    Ok(None) => Inspection::NoRepository,
                    Err(error) => Inspection::Failed(operation.failed_on(&project.path, error)),
                };
                let shown = this.update(cx, |this, cx| {
                    this.set_inspection(index, &project, inspection, cx);
                });
                if shown.is_err() {
                    return;
                }
            }
            drop(inspections);
            // Every failure was logged where it happened.
            operation.finish(Ok(())).ok();
        });
    }

    /// Position, project and the commit the user has understood.
    fn to_inspect(&self) -> Vec<(usize, Arc<Project>, Option<String>)> {
        let items = self.items.iter().enumerate();
        items
            .filter(|(_, item)| !item.inspected)
            .map(|(index, item)| (index, item.project.clone(), item.note.understood.clone()))
            .collect()
    }

    /// Looks up the newest session of every project.
    fn read_sessions(&mut self, cx: &mut Context<Self>) {
        self.sessions_due = false;
        let operation = Operation::start("sessions");
        let transcripts = self.services.transcripts.clone();
        let folders: Vec<_> = self
            .items
            .iter()
            .map(|item| item.project.folder().to_owned())
            .collect();
        let reading =
            cx.background_spawn(operation.follow(async move { transcripts.latest(&folders) }));
        self.talks = cx.spawn(async move |this, cx| {
            let latest = reading.await;
            let found = latest.sessions.len();
            operation.run(|| tracing::info!(projects = found, "sessions found"));
            let failures: Vec<_> = latest
                .problems
                .into_iter()
                .map(|error| operation.failed(error))
                .collect();
            // An error only means that the window is gone.
            this.update(cx, |this, cx| {
                for item in &mut this.items {
                    // Two projects can share a folder: a workspace file and what is around it.
                    item.session = latest.sessions.get(item.project.folder()).cloned();
                    item.describe();
                }
                cx.emit(StoreEvent::StateChanged);
                for failure in failures {
                    cx.emit(StoreEvent::Failed(failure));
                }
                cx.notify();
            })
            .ok();
            // Every failure was logged above.
            operation.finish(Ok(())).ok();
        });
    }

    /// Past sessions with the commits made meanwhile, and what could not be read.
    pub fn history(&self, project: Arc<Project>, cx: &App) -> Task<(Vec<Session>, Vec<Failure>)> {
        let operation = Operation::start("history").on(project.path.display());
        let Services {
            transcripts,
            inspector,
            ..
        } = self.services.clone();
        cx.background_spawn(async move {
            let History {
                mut sessions,
                mut problems,
            } = operation.run(|| transcripts.history(project.folder(), SESSIONS));
            if let Some(start) = sessions.iter().map(|session| session.started).min() {
                match operation.run(|| inspector.commits_since(&project, start)) {
                    Ok(log) => sessions.iter_mut().for_each(|session| session.attach(&log)),
                    Err(error) => problems.push(error),
                }
            }
            let failures = problems
                .into_iter()
                .map(|error| operation.failed(error))
                .collect();
            operation.run(|| tracing::info!(sessions = sessions.len(), "read"));
            // Every failure was logged above.
            operation.finish(Ok(())).ok();
            (sessions, failures)
        })
    }

    /// Everything known about one project, read anew, and who could summarize it.
    pub fn briefing(&self, project: Arc<Project>, cx: &App) -> Task<Prepared> {
        let operation = Operation::start("briefing").on(project.path.display());
        let services = self.services.clone();
        cx.background_spawn(async move {
            let prepared = operation.run(|| prepare(&services, &project, &operation));
            // Every failure was logged above.
            operation.finish(Ok(())).ok();
            prepared
        })
    }

    /// Renews outdated summaries if the user allowed that, see [`briefing::to_renew`]. Meant
    /// for the moment the window is called, never for a timer: it costs quota.
    pub fn renew_summaries(&self, cx: &mut Context<Self>) {
        let services = self.services.clone();
        if !services.preferences.settings().renew_summaries {
            return;
        }
        let operation = Operation::start("renew summaries");
        let choosing = cx.background_spawn(async move {
            let chosen = operation.run(|| {
                let Some(agent) = services.summarizer.agent() else {
                    return Ok(Vec::new());
                };
                let (facts, problems) = facts(&services);
                for problem in problems {
                    operation.failed(problem);
                }
                let now = unix_now();
                let claim =
                    |project: &Path, pause| services.notebook.claim_summary(project, pause, now);
                let projects = briefing::to_renew(&facts, now, claim)?;
                tracing::info!(projects = projects.len(), "chosen");
                let prepared = projects
                    .into_iter()
                    .map(|project| (prepare(&services, project, &operation).briefing, agent));
                Ok(prepared.collect())
            });
            operation.finish(chosen)
        });
        cx.spawn(async move |this, cx| {
            let chosen = choosing.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| match chosen {
                Ok(chosen) => {
                    for (briefing, agent) in chosen {
                        this.summarize(briefing, agent, cx);
                    }
                }
                Err(failure) => cx.emit(StoreEvent::Failed(failure)),
            })
            .ok();
        })
        .detach();
    }

    /// The user has this summary on screen, so it is no news any more.
    pub fn seen(&self, summary: Summary, cx: &App) {
        let operation = Operation::start("seen").on(summary.path.display());
        let notebook = self.services.notebook.clone();
        cx.background_spawn(async move {
            let mark = summary.at.to_string();
            let claimed =
                operation.run(|| notebook.claim(notices::Claim::seen(&summary, &mark), unix_now()));
            // At worst it is told all the same. The log knows why.
            operation.finish(claimed).ok();
        })
        .detach();
    }

    pub fn is_summarizing(&self, project: &Path) -> bool {
        self.summarizing.contains(project)
    }

    /// Has the agent summarize exactly these facts, and keeps the result. Goes on without a
    /// window; [`StoreEvent::Summarized`] tells whoever is there how it ended.
    pub fn summarize(
        &mut self,
        mut briefing: Briefing,
        agent: &'static Agent,
        cx: &mut Context<Self>,
    ) {
        let path = briefing.path.clone();
        // One at a time: it costs the user's quota.
        if !self.summarizing.insert(path.clone()) {
            return;
        }
        let operation = Operation::start("summarize").on(path.display());
        let Services {
            summarizer,
            notebook,
            ..
        } = self.services.clone();
        let summarizing = cx.background_spawn(async move {
            let result = operation.run(|| -> Result<Briefing, Error> {
                let request = briefing.request(wording::texts().for_agents);
                // What is sent leaves a trace here, but not its contents.
                tracing::info!(agent = agent.id, bytes = request.len(), "asking");
                let answer = summarizer.ask(agent, &request)?;
                tracing::info!(bytes = answer.len(), "answered");
                let summary = briefing.summarized(&answer, agent, unix_now())?;
                notebook.save_summary(&summary)?;
                briefing.summary = Some(summary);
                Ok(briefing)
            });
            operation.finish(result)
        });
        cx.spawn(async move |this, cx| {
            let result = summarizing.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| {
                this.summarizing.remove(&path);
                let briefing = match result {
                    Ok(briefing) => {
                        this.relist(cx);
                        Some(Box::new(briefing))
                    }
                    Err(failure) => {
                        cx.emit(StoreEvent::Failed(failure));
                        None
                    }
                };
                cx.emit(StoreEvent::Summarized(path, briefing));
            })
            .ok();
        })
        .detach();
    }

    /// From now on only commits after this one need a look.
    pub fn understood(
        &self,
        project: Arc<Project>,
        commit: String,
        cx: &App,
    ) -> Task<Result<(), Failure>> {
        let operation = Operation::start("understood").on(project.path.display());
        let notebook = self.services.notebook.clone();
        cx.background_spawn(async move {
            let saved = operation.run(|| notebook.set_understood(&project.path, &commit));
            operation.finish(saved)
        })
    }

    /// What the user noted about it, read anew: it is going to be changed.
    pub fn memo(&self, project: Arc<Project>, cx: &App) -> Task<Result<Memo, Failure>> {
        let operation = Operation::start("read note").on(project.path.display());
        let notebook = self.services.notebook.clone();
        cx.background_spawn(async move {
            let memo = operation.run(|| notebook.memo(&project.path));
            operation.finish(memo)
        })
    }

    pub fn set_memo(
        &self,
        project: Arc<Project>,
        memo: Memo,
        cx: &App,
    ) -> Task<Result<(), Failure>> {
        let operation = Operation::start("save note").on(project.path.display());
        let notebook = self.services.notebook.clone();
        cx.background_spawn(async move {
            let saved = operation.run(|| notebook.set_memo(&project.path, &memo));
            operation.finish(saved)
        })
    }

    /// Begins a session in a terminal.
    pub fn start_agent(
        &self,
        project: Arc<Project>,
        agent: &'static Agent,
        cx: &App,
    ) -> Task<Result<(), Failure>> {
        let operation = Operation::start("start agent").on(project.path.display());
        let launcher = self.services.launcher.clone();
        cx.background_spawn(async move {
            let started = operation.run(|| launcher.start(&project, agent));
            operation.finish(started)
        })
    }

    /// Goes on with a session in a terminal.
    pub fn resume(
        &self,
        project: Arc<Project>,
        session: Session,
        cx: &App,
    ) -> Task<Result<(), Failure>> {
        let operation = Operation::start("resume").on(project.path.display());
        let launcher = self.services.launcher.clone();
        cx.background_spawn(async move {
            let resumed = operation.run(|| launcher.resume(&project, &session));
            operation.finish(resumed)
        })
    }

    /// Runs in the background, so a slow disk never blocks a key press.
    pub fn toggle_pin(&mut self, project: Arc<Project>, cx: &mut Context<Self>) {
        let operation = Operation::start("toggle_pin").on(project.path.display());
        let catalog = self.services.catalog.clone();
        let saving = cx.background_spawn(
            operation.follow(async move { catalog.set_pinned(&project, !project.pinned()) }),
        );
        cx.spawn(async move |this, cx| {
            let saved = operation.finish(saving.await);
            this.update(cx, |this, cx| match saved {
                Ok(()) => this.relist(cx),
                Err(failure) => cx.emit(StoreEvent::Failed(failure)),
            })
            .ok();
        })
        .detach();
    }

    /// Puts a folder into the list by hand.
    pub fn add(&self, folder: PathBuf, cx: &App) -> Task<Result<(), Failure>> {
        let operation = Operation::start("add project").on(folder.display());
        let catalog = self.services.catalog.clone();
        cx.background_spawn(async move {
            let added = operation.run(|| catalog.add(&folder, unix_now()));
            operation.finish(added)
        })
    }

    /// The id of a program the user typed.
    pub fn find_program(&self, typed: String, cx: &App) -> Task<Result<String, Failure>> {
        let operation = Operation::start("find program");
        let launcher = self.services.launcher.clone();
        cx.background_spawn(async move {
            let found = operation.run(|| launcher.find(&typed));
            operation.finish(found)
        })
    }

    /// By its id; `None` goes by the settings again.
    pub fn set_opener(
        &self,
        project: Arc<Project>,
        id: Option<String>,
        cx: &App,
    ) -> Task<Result<(), Failure>> {
        let operation = Operation::start("choose opener").on(project.path.display());
        let catalog = self.services.catalog.clone();
        cx.background_spawn(async move {
            let saved = operation.run(|| catalog.set_opener(&project, id.as_deref()));
            operation.finish(saved)
        })
    }

    pub fn open(&self, project: Arc<Project>, how: OpenIn, cx: &App) -> Task<Result<(), Failure>> {
        let operation = Operation::start("open").on(project.path.display());
        let launcher = self.services.launcher.clone();
        cx.background_spawn(async move {
            let opened = operation.run(|| launcher.open(&project, how));
            operation.finish(opened)
        })
    }

    fn set_projects(&mut self, projects: Vec<(Arc<Project>, Note)>, cx: &mut Context<Self>) {
        let before = std::mem::take(&mut self.items).into_iter();
        let mut before: HashMap<_, _> = before
            .map(|item| (item.project.path.clone(), item))
            .collect();
        for (project, note) in projects {
            let known = before.remove(&project.path);
            self.sessions_due |= known.is_none();
            self.items.push(Item::new(project, note, known));
        }
        self.loaded = true;
        cx.emit(StoreEvent::ListChanged);
        cx.notify();
    }

    fn set_inspection(
        &mut self,
        index: usize,
        project: &Arc<Project>,
        inspection: Inspection,
        cx: &mut Context<Self>,
    ) {
        let item = self.items.get_mut(index);
        // Always the same one, as another list cancels these inspections.
        let Some(item) = item.filter(|item| Arc::ptr_eq(&item.project, project)) else {
            return;
        };
        item.inspected = true;
        if item.inspection != inspection {
            item.inspection = inspection;
            item.describe();
            cx.emit(StoreEvent::StateChanged);
            cx.notify();
        }
    }
}

/// What is known about every project right now, and what could not be read.
fn facts(services: &Services) -> (Vec<Facts>, Vec<Error>) {
    let mut problems = services.catalog.search().problems;
    let listing = services.catalog.load();
    let paths: Vec<_> = listing.projects.iter().map(|p| p.path.clone()).collect();
    let folders: Vec<_> = listing.projects.iter().map(|p| p.folder().into()).collect();
    let mut notes = services.notebook.read(&paths);
    let latest = services.transcripts.latest(&folders);
    problems.extend(listing.problems);
    problems.extend(notes.problems);
    problems.extend(latest.problems);
    let projects = listing.projects.into_iter().map(|project| {
        let note = notes.notes.remove(&project.path).unwrap_or_default();
        let inspected = services
            .inspector
            .inspect(&project, note.understood.as_deref());
        let state = inspected.unwrap_or_else(|error| {
            problems.push(error);
            None
        });
        Facts {
            session: latest.sessions.get(project.folder()).cloned(),
            project,
            state,
            summary: note.summary,
            memo: note.memo,
        }
    });
    (projects.collect(), problems)
}

fn prepare(services: &Services, project: &Project, operation: &Operation) -> Prepared {
    let mut notes = services.notebook.read(std::slice::from_ref(&project.path));
    let note = notes.notes.remove(&project.path).unwrap_or_default();
    let history = services
        .transcripts
        .history(project.folder(), briefing::SESSIONS);
    let mut problems = notes.problems;
    problems.extend(history.problems);
    let inspected = services
        .inspector
        .inspect(project, note.understood.as_deref());
    let state = inspected.unwrap_or_else(|error| {
        problems.push(error);
        None
    });
    Prepared {
        briefing: Briefing {
            path: project.path.clone(),
            name: project.name.clone(),
            state,
            sessions: history.sessions,
            summary: note.summary,
            // What the editor's storage or Git remembers; a failure says nothing.
            continuation: services.history.context(project, &project.editor),
        },
        agent: services.summarizer.agent(),
        failures: problems
            .into_iter()
            .map(|error| operation.failed(error))
            .collect(),
    }
}

pub fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}
