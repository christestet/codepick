//! Puts the program together: services, theme, keys and the window.

use std::sync::Arc;
use std::time::Instant;

use codepick_core::Preferences;
use codepick_system::{
    AgentSummarizer, AgentTranscripts, Choices, EditorContext, GitInspector, Instance, NoteFiles,
    ProgramLauncher, ProjectCatalog, SettingsFile, Shortcut, Tray, TrayLook,
};
use futures::StreamExt;
use futures::channel::mpsc;
use gpui::{
    App, Application, AsyncApp, Bounds, DevicePixels, Entity, Focusable, QuitMode, Size, SvgSize,
    Task, Window, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowHandle,
    WindowOptions, prelude::*, px, size,
};

use crate::actions::{Quit, bind_keys};
use crate::assets::{Assets, TRAY};
use crate::palette::Palette;
use crate::presence::{Presence, Wish};
use crate::settings::{Keys, SettingsStore, TrayIcon};
use crate::store::{ProjectStore, Services, StoreEvent};
use crate::theme::Theme;
use crate::trace::Failure;
use crate::watch::{Pace, Watch};
use crate::wording;

/// Matches the desktop entry in `packaging/desktop`, so that the shell shows name and icon,
/// and differs from the GTK app, which may be installed as well.
const APP_ID: &str = "io.codepick.Desktop";
/// Notices show it.
const NAME: &str = "Codepick";
/// Width and height of the icon in the menu bar or panel. The system makes it smaller.
const TRAY_SIZE: Size<DevicePixels> = size(DevicePixels(64), DevicePixels(64));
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
        let pressed = wishes.clone();
        let shortcut = Shortcut::new(move || {
            pressed.unbounded_send(Wish::Shortcut).ok();
        });
        let picked = wishes.clone();
        let icon = tray_look(cx).map(|look| -> Box<dyn TrayIcon> {
            Box::new(Tray::new(look, move |pick| {
                picked.unbounded_send(Wish::Tray(pick)).ok();
            }))
        });
        let outside = Outside {
            keys: Some(Box::new(shortcut)),
            icon,
        };
        let services = services();
        let store = cx.new(|cx| ProjectStore::new(services.clone(), cx));
        let presence = prepare(&services, store.clone(), outside, None, leave, cx);
        // What nobody sees must not count as told.
        let watch = codepick_system::shows_notices().then(|| {
            let visit = move |place, _: &mut App| {
                wishes.unbounded_send(Wish::Visit(place)).ok();
            };
            cx.new(|cx| Watch::new(store, Pace::usual(), visit, cx))
        });
        if !hidden {
            presence.update(cx, |presence, cx| presence.show(None, cx));
        }
        cx.spawn(async move |cx| {
            while let Some(wish) = wished.next().await {
                presence.update(cx, |presence, cx| presence.fulfil(wish, cx));
            }
            // Keeps it alive.
            drop(watch);
        })
        .detach();
    });
}

/// Without knowing whether there is another one: a window that ends the program.
pub fn run_alone(failure: Failure) {
    application(QuitMode::LastWindowClosed).run(move |cx| {
        init(cx);
        let services = services();
        let store = cx.new(|cx| ProjectStore::new(services.clone(), cx));
        let presence = prepare(
            &services,
            store,
            Outside::default(),
            Some(failure),
            |cx| cx.quit(),
            cx,
        );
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

/// What Codepick has outside its window, if it stays in the background.
#[derive(Default)]
struct Outside {
    keys: Option<Box<dyn Keys>>,
    icon: Option<Box<dyn TrayIcon>>,
}

fn prepare(
    services: &Services,
    store: Entity<ProjectStore>,
    outside: Outside,
    failure: Option<Failure>,
    closed: fn(&mut App),
    cx: &mut App,
) -> Entity<Presence> {
    let possible = codepick_system::shortcut_is_possible();
    if !possible {
        tracing::info!("shortcuts are left to the desktop");
    }
    let keys = outside.keys.filter(|_| possible);
    let mut settings =
        SettingsStore::new(services.preferences.clone(), keys).with_icon(outside.icon);
    let failure = failure.or(settings.listen().err());
    settings.show_icon();
    let settings = cx.new(|_| settings);
    cx.new(|_| Presence::new(store, settings, failure, closed))
}

/// Without one if it cannot be drawn, which would be an error in the picture.
fn tray_look(cx: &App) -> Option<TrayLook> {
    let renderer = cx.svg_renderer();
    let drawn = renderer
        .parse_svg(TRAY)
        .and_then(|picture| renderer.render_parsed(&picture, SvgSize::Size(TRAY_SIZE)));
    let drawn = drawn
        .inspect_err(|error| tracing::error!(code = "icon_not_drawn", %error))
        .ok()?;
    let mut pixels = drawn.as_bytes(0)?.to_vec();
    // GPUI has blue first.
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let size = drawn.size(0);
    Some(TrayLook {
        pixels,
        width: size.width.0 as u32,
        height: size.height.0 as u32,
    })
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
    cx.set_app_identity(APP_ID, NAME);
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
    wording::speak(choices.get().language.as_deref(), &preferences.languages());
    let transcripts = Arc::new(AgentTranscripts::new(choices.clone()));
    Services {
        catalog: Arc::new(ProjectCatalog::new(transcripts.clone(), choices.clone())),
        inspector: Arc::new(GitInspector),
        launcher: Arc::new(ProgramLauncher::new(choices.clone())),
        transcripts,
        notebook: Arc::new(NoteFiles::new()),
        summarizer: Arc::new(AgentSummarizer::new(choices)),
        preferences,
        history: Arc::new(EditorContext),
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
