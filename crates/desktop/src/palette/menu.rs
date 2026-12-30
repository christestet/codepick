use gpui::{
    Action, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, IntoElement, Render,
    Role, SharedString, Window, div, prelude::*, px,
};

use crate::actions::{Confirm, Dismiss, MENU, SelectNext, SelectPrevious};
use crate::theme::ActiveTheme;
use crate::ui::{KeyCaps, TEXT_BODY};

pub struct MenuItem {
    label: SharedString,
    action: Box<dyn Action>,
}

impl MenuItem {
    pub fn new(label: impl Into<SharedString>, action: impl Action) -> Self {
        Self {
            label: label.into(),
            action: Box::new(action),
        }
    }
}

/// The entry the user chose. The owner closes the menu, then runs it, so that the action
/// arrives where the focus was before.
pub struct Chosen(pub Box<dyn Action>);

pub struct ActionsMenu {
    items: Vec<MenuItem>,
    marked: usize,
    focus: FocusHandle,
}

impl EventEmitter<Chosen> for ActionsMenu {}
impl EventEmitter<DismissEvent> for ActionsMenu {}

impl Focusable for ActionsMenu {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl ActionsMenu {
    pub fn new(items: Vec<MenuItem>, cx: &mut Context<Self>) -> Self {
        Self {
            items,
            marked: 0,
            focus: cx.focus_handle(),
        }
    }

    fn move_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.items.len() as isize;
        self.marked = (self.marked as isize + step).rem_euclid(count) as usize;
        cx.notify();
    }

    fn choose(&mut self, index: usize, cx: &mut Context<Self>) {
        cx.emit(Chosen(self.items[index].action.boxed_clone()));
    }
}

impl Render for ActionsMenu {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .id("actions-menu")
            .role(Role::Menu)
            .key_context(MENU)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| this.choose(this.marked, cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_mouse_down_out(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)))
            .occlude()
            .w(px(290.))
            .p(px(6.))
            .rounded(px(11.))
            .border_1()
            .border_color(theme.line)
            .bg(theme.menu)
            .shadow_lg()
            .text_size(TEXT_BODY)
            .children(self.items.iter().enumerate().map(|(index, item)| {
                let marked = index == self.marked;
                div()
                    .id(("action", index))
                    .role(Role::MenuItem)
                    .aria_label(item.label.clone())
                    .when(marked, |entry| {
                        entry.aria_active_descendant().bg(theme.selected)
                    })
                    .flex()
                    .items_center()
                    .justify_between()
                    .h(px(32.))
                    .px(px(10.))
                    .rounded(px(7.))
                    .cursor_pointer()
                    .on_mouse_move(cx.listener(move |this, _, _, cx| {
                        if this.marked != index {
                            this.marked = index;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| this.choose(index, cx)))
                    .child(item.label.clone())
                    .child(KeyCaps::of(&*item.action, cx))
            }))
    }
}
