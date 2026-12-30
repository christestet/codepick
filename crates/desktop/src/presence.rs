//! When the window is there. Codepick stays in the background after its window has closed,
//! so that it is back at once and a summary under way is not lost.

use codepick_system::{Call, Picked};
use gpui::{App, Context, DismissEvent, Entity, Subscription, Task, WindowHandle};

use crate::app;
use crate::palette::Palette;
use crate::settings::SettingsStore;
use crate::store::ProjectStore;
use crate::trace::Failure;
use crate::watch::Place;
use crate::wording;

/// What Codepick is asked for from outside its window.
#[derive(Debug)]
pub enum Wish {
    /// The keys that work everywhere: brings the window, or closes it if it is in front.
    Shortcut,
    /// Another start of the program.
    Call(Call),
    /// Its icon in the Dock was clicked.
    Reopen,
    /// Its icon in the menu bar or panel was used.
    Tray(Picked),
    /// A notice was answered. It may be too old to lead anywhere.
    Visit(Option<Place>),
}

pub struct Presence {
    store: Entity<ProjectStore>,
    settings: Entity<SettingsStore>,
    window: Option<WindowHandle<Palette>>,
    /// While a window is on its way.
    opening: Option<Task<()>>,
    /// Where to go once it is there.
    place: Option<Place>,
    /// What to do once the window has closed: hide or quit.
    closed: fn(&mut App),
    /// Something that went wrong before there was a window to say so.
    failure: Option<Failure>,
    /// The first window shows what the store is reading already.
    seen: bool,
    dismissal: Option<Subscription>,
}

impl Presence {
    pub fn new(
        store: Entity<ProjectStore>,
        settings: Entity<SettingsStore>,
        failure: Option<Failure>,
        closed: fn(&mut App),
    ) -> Self {
        Self {
            store,
            settings,
            window: None,
            opening: None,
            place: None,
            closed,
            failure,
            seen: false,
            dismissal: None,
        }
    }

    pub fn fulfil(&mut self, wish: Wish, cx: &mut Context<Self>) {
        tracing::info!(?wish, "called");
        match wish {
            Wish::Shortcut if self.is_in_front(cx) => self.close(cx),
            Wish::Shortcut | Wish::Reopen => self.show(None, cx),
            Wish::Call(Call::Show { token }) | Wish::Tray(Picked::Open { token }) => {
                self.show(token, cx);
            }
            Wish::Tray(Picked::Settings) => self.visit(Place::Settings, cx),
            Wish::Visit(Some(place)) => self.visit(place, cx),
            Wish::Visit(None) => self.show(None, cx),
            Wish::Call(Call::News) => {
                let shown = self.window.is_some();
                self.store.update(cx, |store, cx| store.asked(shown, cx));
            }
            Wish::Call(Call::Leave) | Wish::Tray(Picked::Quit) => cx.quit(),
        }
    }

    fn is_in_front(&self, cx: &mut Context<Self>) -> bool {
        self.window.is_some_and(|window| {
            window
                .update(cx, |_, window, _| window.is_window_active())
                .unwrap_or(false)
        })
    }

    fn visit(&mut self, place: Place, cx: &mut Context<Self>) {
        self.place = Some(place);
        self.show(None, cx);
    }

    /// `token` lets the window take the focus on Wayland.
    pub fn show(&mut self, token: Option<String>, cx: &mut Context<Self>) {
        if self.opening.is_some() {
            return;
        }
        // An error means that the desktop has closed it.
        let raised = self.window.is_some_and(|window| {
            let raised = window.update(cx, |_, window, _| window.activate_window());
            raised.is_ok()
        });
        if raised {
            self.go_to_place(cx);
            cx.activate(true);
            return;
        }
        // What is known is shown at once, and looked at again meanwhile.
        if self.seen {
            self.store.update(cx, |store, cx| store.refresh(cx));
        }
        self.seen = true;
        let (store, settings) = (self.store.clone(), self.settings.clone());
        self.opening = Some(cx.spawn(async move |this, cx| {
            app::connect(token, cx).await;
            let opening = cx.update(|cx| app::open_window(store, settings, cx));
            let opened = opening.await;
            this.update(cx, |this, cx| {
                this.opening = None;
                match opened {
                    Ok(window) => this.opened(window, cx),
                    Err(error) => {
                        tracing::error!(code = "no_window", "{error:#}");
                        eprintln!("codepick: cannot open a window: {error:#}");
                        // Nobody could see or end it.
                        cx.quit();
                    }
                }
            })
            .ok();
        }));
    }

    fn opened(&mut self, window: WindowHandle<Palette>, cx: &mut Context<Self>) {
        self.window = Some(window);
        let failure = self.failure.take();
        let palette = window.update(cx, |palette, window, cx| {
            if let Some(failure) = &failure {
                palette.tell(wording::failure(failure), cx);
            }
            // Windows gives no focus to a window from the background, and activating the
            // whole program does nothing there.
            if cfg!(windows) {
                window.activate_window();
            }
            cx.entity()
        });
        self.dismissal = palette
            .ok()
            .map(|palette| cx.subscribe(&palette, |this, _, _: &DismissEvent, cx| this.close(cx)));
        self.go_to_place(cx);
        cx.activate(true);
        // Not before there is a window to say what went wrong.
        self.store.update(cx, |store, cx| store.renew_summaries(cx));
    }

    fn go_to_place(&mut self, cx: &mut Context<Self>) {
        if let (Some(window), Some(place)) = (self.window, self.place.take()) {
            // An error means that it was closed just now.
            window
                .update(cx, |palette, window, cx| palette.visit(place, window, cx))
                .ok();
        }
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        if let Some(window) = self.window.take() {
            // An error means that it is closed already.
            window
                .update(cx, |_, window, _| window.remove_window())
                .ok();
        }
        self.dismissal = None;
        (self.closed)(cx);
    }
}
