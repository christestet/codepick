//! Puts the program together: services, theme, keys and the window.

use std::sync::Arc;
use std::time::Instant;

use codepick_system::{
    AgentSummarizer, AgentTranscripts, GitInspector, NoteFiles, ProgramLauncher, VsCodeCatalog,
};
use gpui::{
    App, Bounds, Entity, Focusable, QuitMode, Size, Task, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowHandle, WindowOptions, prelude::*, px, size,
};

use crate::actions::{Quit, bind_keys};
use crate::assets::Assets;
use crate::palette::Palette;
use crate::store::{ProjectStore, Services, StoreEvent};
use crate::theme::Theme;

/// Matches the desktop entry, so that the shell shows name and icon.
const APP_ID: &str = "io.codepick.Launcher";
const WINDOW: Size<gpui::Pixels> = size(px(720.), px(640.));

pub struct Options {
    /// When the program started, to measure until the window is there and quit.
    pub measure: Option<Instant>,
}

pub fn run(options: Options) {
    gpui_platform::application()
        .with_assets(Assets)
        .with_quit_mode(QuitMode::LastWindowClosed)
        .run(move |cx| {
            init(cx);
            // Starts reading before the window exists.
            let store = cx.new(|cx| ProjectStore::new(services(), cx));
            let opening = open_window(store, options.measure, cx);
            cx.spawn(async move |cx| {
                let Err(error) = opening.await else {
                    return;
                };
                tracing::error!(code = "no_window", "{error:#}");
                eprintln!("codepick: cannot open a window: {error:#}");
                cx.update(|cx| cx.quit());
            })
            .detach();
            cx.activate(true);
        });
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
    Services {
        catalog: Arc::new(VsCodeCatalog),
        inspector: Arc::new(GitInspector),
        launcher: Arc::new(ProgramLauncher),
        transcripts: Arc::new(AgentTranscripts::new()),
        notebook: Arc::new(NoteFiles::new()),
        summarizer: Arc::new(AgentSummarizer),
    }
}

fn open_window(
    store: Entity<ProjectStore>,
    measure: Option<Instant>,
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
        if let Some(start) = measure {
            report_start(start, &store, window, cx);
        }
        let palette = cx.new(|cx| Palette::new(store, window, cx));
        palette.focus_handle(cx).focus(window, cx);
        palette
    })
}

/// Prints how long the window and the first projects took, then quits.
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
