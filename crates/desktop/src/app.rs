//! Puts the program together: services, theme, keys and the window.

use std::sync::Arc;
use std::time::Instant;

use codepick_system::{
    AgentSummarizer, AgentTranscripts, Choices, GitInspector, Instance, NoteFiles, ProgramLauncher,
    ProjectCatalog, SettingsFile, Shortcut,
};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    App, Application, AsyncApp, Bounds, Entity, Focusable, QuitMode, Size, Task, Window,
    WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle, WindowOptions,
    prelude::*, px, size,
};

use crate::actions::{Quit, bind_keys};
use crate::assets::Assets;
use crate::palette::Palette;
use crate::presence::{Presence, Wish};
use crate::settings::{Keys, SettingsStore};
use crate::store::{ProjectStore, Services, StoreEvent};
use crate::theme::Theme;
use crate::trace::Failure;

/// Matches the desktop entry, so that the shell shows name and icon.
const APP_ID: &str = "io.codepick.Launcher";
const WINDOW: Size<gpui::Pixels> = size(px(720.), px(640.));

/// The one Codepick of this user: stays in the background and comes when called. `hidden`
/// starts it without a window.
pub fn run(instance: Instance, hidden: bool) {
    let application = application(QuitMode::Explicit);
    let (wishes, mut wished) = mpsc::unbounded();
    let reopened = wishes.clone();
    application.on_reopen(move |_| {
        reopened.unbounded_send(Wish::Reopen).ok();
    });
    application.run(move |cx| {
        init(cx);
        let called = wishes.clone();
        // Sending fails only while the program ends; the same goes for the others.
        instance.listen(move |call| {
            called.unbounded_send(Wish::Call(call)).ok();
        });
        let shortcut = Shortcut::new(move || {
            wishes.unbounded_send(Wish::Shortcut).ok();
        });
        let presence = prepare(Some(Box::new(shortcut)), None, leave, cx);
        if !hidden {
            presence.update(cx, |presence, cx| presence.show(None, cx));
        }
        cx.spawn(async move |cx| {
            while let Some(wish) = wished.next().await {
                presence.update(cx, |presence, cx| presence.fulfil(wish, cx));
            }
        })
        .detach();
    });
}

/// Without knowing whether there is another one: a window that ends the program.
pub fn run_alone(failure: Failure) {
    application(QuitMode::LastWindowClosed).run(move |cx| {
        init(cx);
        let presence = prepare(None, Some(failure), |cx| cx.quit(), cx);
        presence.update(cx, |presence, cx| presence.show(None, cx));
        // Keeps it alive.
        cx.on_app_quit(move |_| {
            let _presence = &presence;
            async {}
        })
        .detach();
    });
}

/// Opens a window, prints how long it and the first projects took, and quits.
pub fn measure(start: Instant) {
    application(QuitMode::LastWindowClosed).run(move |cx| {
        init(cx);
        let services = services();
        let settings = cx.new(|_| SettingsStore::new(services.preferences.clone(), None));
        let store = cx.new(|cx| ProjectStore::new(services, cx));
        let opening = open_window(store.clone(), settings, cx);
        cx.spawn(async move |cx| {
            let window = opening.await?;
            window.update(cx, |_, window, cx| report_start(start, &store, window, cx))
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

fn application(quit_mode: QuitMode) -> Application {
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(quit_mode)
}

fn prepare(
    keys: Option<Box<dyn Keys>>,
    failure: Option<Failure>,
    closed: fn(&mut App),
    cx: &mut App,
) -> Entity<Presence> {
    let services = services();
    let possible = codepick_system::shortcut_is_possible();
    if !possible {
        tracing::info!("shortcuts are left to the desktop");
    }
    let mut settings = SettingsStore::new(services.preferences.clone(), keys.filter(|_| possible));
    let failure = failure.or(settings.listen().err());
    let settings = cx.new(|_| settings);
    // Starts reading before the window exists.
    let store = cx.new(|cx| ProjectStore::new(services, cx));
    cx.new(|_| Presence::new(store, settings, failure, closed))
}

/// Goes to the background.
fn leave(cx: &mut App) {
    // The program used before gets the focus back.
    #[cfg(target_os = "macos")]
    cx.hide();
    // Only a new connection can bring the token with which a window gets the focus.
    #[cfg(target_os = "linux")]
    cx.request_windowing(gpui::WindowingRequest::Headless)
        .detach_and_log_err(cx);
}

/// Undoes [`leave`]. An error means that there is a connection, as at the start.
#[cfg_attr(
    not(target_os = "linux"),
    allow(unused_variables, clippy::unused_async, reason = "only Linux connects")
)]
pub async fn connect(token: Option<String>, cx: &mut AsyncApp) {
    #[cfg(target_os = "linux")]
    {
        let environment = gpui::GraphicalEnvironment {
            activation_token: token,
            ..gpui::GraphicalEnvironment::detect()
        };
        let request = gpui::WindowingRequest::Windowed(environment);
        let connecting = cx.update(|cx| cx.request_windowing(request));
        if let Err(error) = connecting.await {
            tracing::debug!("not connected anew: {error:#}");
        }
    }
}

/// What every window and every test needs.
pub fn init(cx: &mut App) {
    gpui_base::init(cx);
    Theme::install(cx.window_appearance(), cx);
    // After gpui-base, so that Codepick's keys win.
    bind_keys(cx);
    cx.on_action(|_: &Quit, cx| cx.quit());
    // The steps that led to an error. Only names of actions, never what was typed.
    cx.observe_keystrokes(|event, _, _| {
        if let Some(action) = &event.action {
            tracing::info!(action = action.name(), "key");
        }
    })
    .detach();
}

pub fn services() -> Services {
    let choices = Choices::default();
    let preferences = Arc::new(SettingsFile::new(choices.clone()));
    let transcripts = Arc::new(AgentTranscripts::new(choices.clone()));
    Services {
        catalog: Arc::new(ProjectCatalog::new(transcripts.clone(), choices.clone())),
        inspector: Arc::new(GitInspector),
        launcher: Arc::new(ProgramLauncher::new(choices.clone())),
        transcripts,
        notebook: Arc::new(NoteFiles::new()),
        summarizer: Arc::new(AgentSummarizer::new(choices)),
        preferences,
    }
}

pub fn open_window(
    store: Entity<ProjectStore>,
    settings: Entity<SettingsStore>,
    cx: &mut App,
) -> Task<anyhow::Result<WindowHandle<Palette>>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, WINDOW, cx))),
        titlebar: None,
        is_resizable: false,
        is_minimizable: false,
        app_owns_titlebar_drag: true,
        app_id: Some(APP_ID.to_owned()),
        window_decorations: Some(WindowDecorations::Client),
        window_background: if cfg!(any(target_os = "linux", target_os = "freebsd")) {
            WindowBackgroundAppearance::Transparent
        } else {
            WindowBackgroundAppearance::Opaque
        },
        ..WindowOptions::default()
    };
    cx.open_window(options, move |window, cx| {
        window.set_window_title("Codepick");
        window
            .observe_window_appearance(|window, cx| Theme::install(window.appearance(), cx))
            .detach();
        let palette = cx.new(|cx| Palette::new(store, settings, window, cx));
        palette.focus_handle(cx).focus(window, cx);
        palette
    })
}

fn report_start(start: Instant, store: &Entity<ProjectStore>, window: &mut Window, cx: &mut App) {
    window.on_next_frame(move |_, _| {
        println!("window {} ms", start.elapsed().as_millis());
    });
    let report = move |store: &Entity<ProjectStore>, window: &mut Window, cx: &mut App| {
        let count = store.read(cx).items().len();
        window.on_next_frame(move |_, cx| {
            println!("{count} projects {} ms", start.elapsed().as_millis());
            cx.quit();
        });
    };
    // The projects are often there before the window.
    if store.read(cx).is_loaded() {
        report(store, window, cx);
        return;
    }
    window
        .subscribe(store, cx, move |store, event, window, cx| {
            if matches!(event, StoreEvent::ListChanged) {
                report(&store, window, cx);
            }
        })
        .detach();
}
