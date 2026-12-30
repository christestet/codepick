//! All settings on one page. Each is a row of choices, one of which is in effect; a choice
//! counts at once.

use codepick_core::{Change, Settings, settings::DEFAULT_SHORTCUT};
use gpui::{
    AnyElement, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Keystroke, Render, Role, ScrollHandle, SharedString, Subscription, Window, div,
    prelude::*, px,
};

use super::page;
use crate::actions::{
    ChangeKeys, Confirm, Dismiss, SETTINGS, SelectLeft, SelectNext, SelectPrevious, SelectRight,
};
use crate::settings::{SettingsStore, keys_of};
use crate::theme::ActiveTheme;
use crate::ui::{KeyCaps, TEXT_BODY, TEXT_DETAIL};
use crate::wording;

struct Row {
    /// Set above the first row of a group.
    heading: Option<&'static str>,
    title: SharedString,
    hint: SharedString,
    choices: Vec<Choice>,
    /// Whether other keys can be pressed for it.
    takes_keys: bool,
}

struct Choice {
    label: Label,
    change: Change,
    in_effect: bool,
}

enum Label {
    Text(SharedString),
    Keys(SharedString),
}

pub struct SettingsView {
    settings: Entity<SettingsStore>,
    selected: usize,
    /// While waiting for new keys.
    capture: Option<Subscription>,
    page: ScrollHandle,
    focus: FocusHandle,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SettingsView {
    pub fn new(settings: Entity<SettingsStore>, cx: &mut Context<Self>) -> Self {
        settings.update(cx, SettingsStore::look_around);
        let subscriptions = [
            cx.observe(&settings, |_, _, cx| cx.notify()),
            // However the page goes away, the shortcut works again.
            cx.on_release(|this, cx| {
                if this.capture.is_some() {
                    this.settings
                        .update(cx, |settings, _| settings.listen_again());
                }
            }),
        ];
        Self {
            settings,
            selected: 0,
            capture: None,
            page: ScrollHandle::new(),
            focus: cx.focus_handle(),
            _subscriptions: subscriptions,
        }
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        let store = self.settings.read(cx);
        let (settings, options) = (store.settings(), store.options());
        let mut rows = vec![shortcut_row(settings, options.shortcut)];
        rows.push(Row {
            heading: None,
            title: wording::START_AT_LOGIN.into(),
            hint: wording::START_AT_LOGIN_HINT.into(),
            choices: switch(options.starts_at_login, Change::StartAtLogin),
            takes_keys: false,
        });
        let agents = options.summarizers.iter().filter(|a| settings.uses(a));
        rows.push(Row {
            heading: Some(wording::AGENTS),
            title: wording::SUMMARIES_BY.into(),
            hint: wording::SUMMARIES_BY_HINT.into(),
            choices: one_of(
                agents.map(|agent| (agent.id, agent.name)),
                settings.agent.as_deref(),
                Change::Agent,
            ),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::TERMINAL.into(),
            hint: wording::TERMINAL_HINT.into(),
            choices: one_of(
                options.terminals.iter().map(|t| (t.id, t.name)),
                settings.terminal.as_deref(),
                Change::Terminal,
            ),
            takes_keys: false,
        });
        rows.extend(options.agents.iter().enumerate().map(|(index, agent)| Row {
            heading: (index == 0).then_some(wording::AGENTS_USED),
            title: agent.name.into(),
            hint: SharedString::default(),
            choices: switch(settings.uses(agent), |used| Change::UseAgent {
                id: agent.id.to_owned(),
                used,
            }),
            takes_keys: false,
        }));
        rows
    }

    fn select(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected = index;
        self.page.scroll_to_item(index);
        cx.notify();
    }

    fn move_by(&mut self, step: isize, cx: &mut Context<Self>) {
        let count = self.rows(cx).len() as isize;
        let row = (self.selected as isize + step).rem_euclid(count) as usize;
        self.select(row, cx);
    }

    /// Goes to another choice of the selected row, `around` from the last to the first.
    fn choose_by(&mut self, step: isize, around: bool, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let Some(row) = rows.into_iter().nth(self.selected) else {
            return;
        };
        let count = row.choices.len() as isize;
        let now = row.choices.iter().position(|choice| choice.in_effect);
        let next = now.map_or(0, |now| now as isize + step);
        let next = if around && count > 0 {
            next.rem_euclid(count)
        } else {
            next
        };
        if let Some(choice) = usize::try_from(next)
            .ok()
            .and_then(|next| row.choices.into_iter().nth(next))
        {
            self.change(choice.change, cx);
        }
    }

    fn change(&mut self, change: Change, cx: &mut Context<Self>) {
        self.settings
            .update(cx, |settings, cx| settings.change(change, cx));
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        if self
            .rows(cx)
            .get(self.selected)
            .is_some_and(|row| row.takes_keys)
        {
            self.start_capture(cx);
        } else {
            self.choose_by(1, true, cx);
        }
    }

    /// The next keys become the shortcut, whatever they mean otherwise.
    fn start_capture(&mut self, cx: &mut Context<Self>) {
        if self.capture.is_some() || !self.settings.read(cx).options().shortcut {
            return;
        }
        self.settings
            .update(cx, |settings, _| settings.pause_listening());
        let this = cx.weak_entity();
        self.capture = Some(cx.intercept_keystrokes(move |event, _, cx| {
            cx.stop_propagation();
            // An error means that the page has closed.
            this.update(cx, |this, cx| this.capture_keys(&event.keystroke, cx))
                .ok();
        }));
        self.select(0, cx);
    }

    fn capture_keys(&mut self, pressed: &Keystroke, cx: &mut Context<Self>) {
        self.capture = None;
        if pressed.key == "escape" && !pressed.modifiers.modified() {
            self.settings
                .update(cx, |settings, _| settings.listen_again());
        } else {
            let place = codepick_system::place_of_pressed_key();
            self.change(Change::Shortcut(Some(keys_of(pressed, place))), cx);
        }
        cx.notify();
    }

    pub fn can_change_keys(&self, cx: &App) -> bool {
        self.settings.read(cx).options().shortcut
    }

    #[cfg(test)]
    pub fn is_capturing(&self) -> bool {
        self.capture.is_some()
    }

    fn render_choice(&self, id: (usize, usize), choice: Choice, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let hover = theme.hover;
        let in_effect = choice.in_effect;
        let spoken = match &choice.label {
            Label::Text(text) | Label::Keys(text) => text.clone(),
        };
        let change = choice.change;
        div()
            .id(SharedString::from(format!("choice-{}-{}", id.0, id.1)))
            .role(Role::RadioButton)
            .aria_label(spoken)
            .aria_selected(in_effect)
            .flex()
            .flex_none()
            .items_center()
            .h(px(28.))
            .px(px(10.))
            .rounded(px(7.))
            .border_1()
            .border_color(if in_effect {
                theme.selected_line
            } else {
                theme.line
            })
            .text_color(if in_effect { theme.accent } else { theme.dim })
            .when(in_effect, |chip| chip.bg(theme.selected))
            .when(!in_effect, |chip| chip.hover(|style| style.bg(hover)))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                this.select(id.0, cx);
                if !in_effect {
                    this.change(change.clone(), cx);
                }
            }))
            .child(match choice.label {
                Label::Text(text) => text.into_any_element(),
                Label::Keys(keys) => KeyCaps::named(&keys).into_any_element(),
            })
            .into_any_element()
    }

    fn render_row(&self, index: usize, row: Row, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let selected = index == self.selected;
        let choices = if row.takes_keys && self.capture.is_some() {
            vec![
                div()
                    .text_color(theme.accent)
                    .child(wording::PRESS_KEYS)
                    .into_any_element(),
            ]
        } else {
            let choices = row.choices.into_iter().enumerate();
            choices
                .map(|(choice, content)| self.render_choice((index, choice), content, cx))
                .collect()
        };
        let line = div()
            .id(("setting", index))
            .debug_selector(move || format!("setting-{index}"))
            .role(Role::RadioGroup)
            .aria_label(row.title.clone())
            .flex()
            .items_center()
            .gap(px(16.))
            .px(px(11.))
            .py(px(8.))
            .rounded(px(9.))
            .when(selected, |line| line.bg(theme.hover))
            .on_click(cx.listener(move |this, _, _, cx| this.select(index, cx)))
            .child(
                div()
                    .flex_none()
                    .w(px(230.))
                    .child(div().text_size(TEXT_BODY).child(row.title))
                    .when(!row.hint.is_empty(), |text| {
                        text.child(
                            div()
                                .text_size(TEXT_DETAIL)
                                .text_color(theme.dim)
                                .child(row.hint),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(6.))
                    .text_size(TEXT_DETAIL)
                    .children(choices),
            );
        div()
            .flex()
            .flex_col()
            .children(row.heading.map(|heading| super::row::heading(heading, cx)))
            .child(line)
            .into_any_element()
    }
}

fn shortcut_row(settings: &Settings, possible: bool) -> Row {
    let on = settings.shortcut.as_deref();
    let choice = |keys: Option<&str>| Choice {
        label: match keys {
            Some(keys) => Label::Keys(codepick_system::shown_keys(keys).to_owned().into()),
            None => Label::Text(wording::OFF.into()),
        },
        change: Change::Shortcut(keys.map(str::to_owned)),
        in_effect: on == keys,
    };
    let mut choices = Vec::new();
    if possible {
        choices.push(choice(None));
        choices.push(choice(Some(DEFAULT_SHORTCUT)));
        if on.is_some_and(|keys| keys != DEFAULT_SHORTCUT) {
            choices.push(choice(on));
        }
    }
    Row {
        heading: Some(wording::GENERAL),
        title: wording::SHORTCUT.into(),
        hint: if possible {
            wording::SHORTCUT_HINT.into()
        } else {
            wording::SHORTCUT_OF_DESKTOP.into()
        },
        choices,
        takes_keys: possible,
    }
}

fn switch(on: bool, change: impl Fn(bool) -> Change) -> Vec<Choice> {
    [(false, wording::OFF), (true, wording::ON)]
        .map(|(value, label)| Choice {
            label: Label::Text(label.into()),
            change: change(value),
            in_effect: on == value,
        })
        .into()
}

/// The first one found, or a certain one. What was chosen but is gone counts as the former.
fn one_of(
    found: impl Iterator<Item = (&'static str, &'static str)>,
    chosen: Option<&str>,
    change: impl Fn(Option<String>) -> Change,
) -> Vec<Choice> {
    let mut choices: Vec<_> = found
        .map(|(id, name)| Choice {
            label: Label::Text(name.into()),
            change: change(Some(id.to_owned())),
            in_effect: chosen == Some(id),
        })
        .collect();
    let automatic = Choice {
        label: Label::Text(wording::AUTOMATIC.into()),
        change: change(None),
        in_effect: choices.iter().all(|choice| !choice.in_effect),
    };
    choices.insert(0, automatic);
    choices
}

impl Render for SettingsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.rows(cx).into_iter().enumerate();
        let rows: Vec<_> = rows
            .map(|(index, row)| self.render_row(index, row, cx))
            .collect();
        div()
            .key_context(SETTINGS)
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| this.choose_by(1, false, cx)))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| this.choose_by(-1, false, cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| this.confirm(cx)))
            .on_action(cx.listener(|this, _: &ChangeKeys, _, cx| this.start_capture(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(page::header("Codepick".into(), wording::SETTINGS, cx))
            .child(
                div()
                    .id("settings")
                    .track_scroll(&self.page)
                    .overflow_y_scroll()
                    .flex_1()
                    .min_h_0()
                    .p(px(9.))
                    .children(rows),
            )
    }
}
