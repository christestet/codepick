//! Looks at the projects now and then, also without a window, and tells what is worth it.
//! What that is decides [`codepick_core::notices`].

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use codepick_core::{About, Notice, Project, notices};
use gpui::{
    App, Context, Entity, SharedString, Subscription, SystemNotification, SystemNotificationAction,
    Task,
};

use crate::store::{ProjectStore, StoreEvent, unix_now};
use crate::wording;

/// A place in the window.
#[derive(Clone, Debug)]
pub enum Place {
    Settings,
    Sessions(Arc<Project>),
    Briefing(Arc<Project>),
    Note(Arc<Project>),
}

pub struct Watch {
    store: Entity<ProjectStore>,
    /// Where each notice leads, by its tag.
    places: HashMap<SharedString, Place>,
    _looking: Task<()>,
    /// A look before the next one is due, as an agent asks for permission.
    extra: Task<()>,
    _asked: Subscription,
}

/// When to look.
#[derive(Clone, Copy)]
pub struct Pace {
    pub first: Duration,
    pub then: Duration,
}

impl Pace {
    /// `CODEPICK_NOTICE_SECONDS` shortens it, for trying it out.
    pub fn usual() -> Self {
        let seconds = std::env::var("CODEPICK_NOTICE_SECONDS").ok();
        let seconds = seconds.and_then(|seconds| seconds.parse().ok());
        let seconds = seconds.filter(|seconds: &u64| *seconds > 0);
        Self {
            // The start of the program, or of the computer, comes first.
            first: Duration::from_secs(seconds.unwrap_or(60)),
            then: Duration::from_secs(seconds.unwrap_or(600)),
        }
    }
}

impl Watch {
    /// `visit` is called when the user answers a notice. An old one may lead nowhere.
    pub fn new(
        store: Entity<ProjectStore>,
        pace: Pace,
        visit: impl Fn(Option<Place>, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let this = cx.weak_entity();
        cx.on_system_notification_response(move |response, cx| {
            let place = this.read_with(cx, |this, _| this.places.get(&response.tag).cloned());
            tracing::info!("notice answered");
            visit(place.ok().flatten(), cx);
        });
        let asked = cx.subscribe(&store, |this, _, event, cx| {
            if matches!(event, StoreEvent::Asked) {
                this.look_soon(cx);
            }
        });
        Self {
            store,
            places: HashMap::new(),
            extra: Task::ready(()),
            _asked: asked,
            _looking: cx.spawn(async move |this, cx| {
                let mut pause = pace.first;
                loop {
                    cx.background_executor().timer(pause).await;
                    pause = pace.then;
                    // An error only means that the program ends.
                    let Ok(looking) = this.update(cx, |this, cx| this.look(cx)) else {
                        return;
                    };
                    looking.await;
                }
            }),
        }
    }

    /// Once a request for permission is old enough to be told. Another one meanwhile starts
    /// the time anew: then somebody is there and answers.
    fn look_soon(&mut self, cx: &mut Context<Self>) {
        const PAUSE: Duration = Duration::from_secs(notices::ASKED as u64 + 1);
        self.extra = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PAUSE).await;
            // An error only means that the program ends.
            if let Ok(looking) = this.update(cx, |this, cx| this.look(cx)) {
                looking.await;
            }
        });
    }

    fn look(&self, cx: &mut Context<Self>) -> Task<()> {
        let looking = self.store.update(cx, |store, cx| store.news(cx));
        cx.spawn(async move |this, cx| {
            let news = looking.await;
            // An error only means that the program ends.
            this.update(cx, |this, cx| {
                if news.first {
                    // macOS asks for permission at the first one, which it does not show.
                    // This way nothing important is lost.
                    show(
                        "hello".into(),
                        wording::texts().hello,
                        wording::texts().hello_hint,
                        None,
                        cx,
                    );
                }
                for notice in news.notices {
                    this.tell(notice, cx);
                }
            })
            .ok();
        })
    }

    fn tell(&mut self, notice: Notice, cx: &App) {
        let path = notice.project.path.display();
        let (title, body) = wording::notice(&notice, unix_now());
        let project = Arc::new(notice.project.clone());
        // One of the same kind replaces the one before.
        let (tag, place, button) = match notice.about {
            About::Waiting(_) => (
                format!("waiting {path}"),
                Place::Sessions(project),
                wording::texts().show_session,
            ),
            About::Review { .. } => (
                format!("review {path}"),
                Place::Briefing(project),
                wording::texts().open_briefing,
            ),
            About::Summary { .. } => (
                format!("summary {path}"),
                Place::Briefing(project),
                wording::texts().open_briefing,
            ),
            About::Memo(_) => (
                format!("note {path}"),
                Place::Note(project),
                wording::texts().edit_note,
            ),
        };
        tracing::info!(tag, "notice");
        let tag = SharedString::from(tag);
        self.places.insert(tag.clone(), place);
        show(tag, &title, &body, Some(button), cx);
    }
}

fn show(tag: SharedString, title: &str, body: &str, button: Option<&'static str>, cx: &App) {
    let actions = button.map(|label| SystemNotificationAction {
        id: "show".into(),
        label: label.into(),
    });
    // The text may contain simple HTML there.
    let body = if cfg!(any(target_os = "linux", target_os = "freebsd")) {
        body.replace('&', "&amp;").replace('<', "&lt;")
    } else {
        body.to_owned()
    };
    cx.show_system_notification(SystemNotification {
        tag,
        title: title.to_owned().into(),
        body: body.into(),
        actions: actions.into_iter().collect(),
    });
}
