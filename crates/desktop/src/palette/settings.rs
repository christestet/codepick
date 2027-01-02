//! All settings on one page. Each is a row of choices, one of which is in effect; a choice
//! counts at once.

use std::path::{Path, PathBuf};

use codepick_core::{Change, Options, Settings, notices::Kind, settings::DEFAULT_SHORTCUT};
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
use crate::store::ProjectStore;
use crate::theme::ActiveTheme;
use crate::ui::{KeyCaps, NoFolderDialog, TEXT_BODY, TEXT_DETAIL, ask_for_folder};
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
    act: Act,
    in_effect: bool,
}

#[derive(Clone)]
enum Act {
    Change(Change),
    ChooseFolder,
    NameOpener,
}

enum Label {
    Text(SharedString),
    Keys(SharedString),
}

/// The user wants to name a program of their own.
pub struct NameOpener;

pub struct SettingsView {
    settings: Entity<SettingsStore>,
    /// Tells what a search led to.
    store: Entity<ProjectStore>,
    home: Option<PathBuf>,
    selected: usize,
    /// While waiting for new keys.
    capture: Option<Subscription>,
    page: ScrollHandle,
    focus: FocusHandle,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<DismissEvent> for SettingsView {}
impl EventEmitter<NoFolderDialog> for SettingsView {}
impl EventEmitter<NameOpener> for SettingsView {}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SettingsView {
    pub fn new(
        settings: Entity<SettingsStore>,
        store: Entity<ProjectStore>,
        cx: &mut Context<Self>,
    ) -> Self {
        settings.update(cx, SettingsStore::look_around);
        let subscriptions = [
            cx.observe(&settings, |this, _, cx| {
                // Rows can go, such as a project that is no longer hidden.
                let last = this.rows(cx).len().saturating_sub(1);
                this.selected = this.selected.min(last);
                cx.notify();
            }),
            cx.observe(&store, |_, _, cx| cx.notify()),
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
            store,
            home: std::env::home_dir(),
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
        let mut rows = vec![shortcut_row(settings, options)];
        rows.push(Row {
            heading: None,
            title: wording::texts().start_at_login.into(),
            hint: wording::texts().start_at_login_hint.into(),
            choices: switch(options.starts_at_login, Change::StartAtLogin),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().icon.into(),
            hint: wording::texts().icon_hint.into(),
            choices: switch(settings.icon, Change::Icon),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().language.into(),
            hint: SharedString::default(),
            choices: one_of(
                wording::LANGUAGES
                    .iter()
                    .map(|texts| (texts.code, texts.name)),
                settings.language.as_deref(),
                Change::Language,
            ),
            takes_keys: false,
        });
        let opener = settings.opener.as_deref();
        let mut openers = one_of(
            store
                .openers(opener)
                .iter()
                .map(|opener| (opener.id(), wording::opener(opener))),
            opener,
            Change::Opener,
        );
        openers.push(Choice {
            label: Label::Text(wording::texts().name_opener.into()),
            act: Act::NameOpener,
            in_effect: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().opener.into(),
            hint: wording::texts().opener_hint.into(),
            choices: openers,
            takes_keys: false,
        });
        rows.extend(notice_rows(settings, options.notices));
        rows.extend(self.search_rows(cx));
        let agents = options.installed.iter().filter(|a| settings.uses(a));
        let preferred = settings.preferred(options.installed.iter().copied());
        let summarizer = settings.preferred(options.summarizers.iter().copied());
        rows.push(Row {
            heading: Some(wording::texts().agents),
            title: wording::texts().preferred_agent.into(),
            hint: wording::preferred_agent_hint(summarizer.filter(|_| summarizer != preferred))
                .into(),
            choices: one_of(
                agents.map(|agent| (agent.id, agent.name)),
                settings.agent.as_deref(),
                Change::Agent,
            ),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().renew_summaries.into(),
            hint: wording::renew_summaries_hint(summarizer).into(),
            choices: switch(settings.renew_summaries, Change::RenewSummaries),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().keep_decisions.into(),
            hint: wording::texts().keep_decisions_hint.into(),
            choices: switch(settings.keep_decisions, Change::KeepDecisions),
            takes_keys: false,
        });
        rows.push(Row {
            heading: None,
            title: wording::texts().terminal.into(),
            hint: wording::texts().terminal_hint.into(),
            choices: one_of(
                options.terminals.iter().map(|t| (t.id, t.name)),
                settings.terminal.as_deref(),
                Change::Terminal,
            ),
            takes_keys: false,
        });
        rows.extend(options.agents.iter().enumerate().map(|(index, agent)| Row {
            heading: (index == 0).then_some(wording::texts().agents_used),
            title: agent.name.into(),
            hint: SharedString::default(),
            choices: switch(settings.uses(agent), |used| Change::UseAgent {
                id: agent.id.to_owned(),
                used,
            }),
            takes_keys: false,
        }));
        let hidden = options.hidden.iter().enumerate();
        rows.extend(hidden.map(|(index, project)| Row {
            heading: (index == 0).then_some(wording::texts().hidden_projects),
            title: self.short(project),
            hint: SharedString::default(),
            choices: vec![Choice {
                label: Label::Text(wording::texts().show_again.into()),
                act: Act::Change(Change::Hide {
                    project: project.clone(),
                    hidden: false,
                }),
                in_effect: false,
            }],
            takes_keys: false,
        }));
        rows
    }

    /// Where projects are looked for.
    fn search_rows(&self, cx: &App) -> Vec<Row> {
        let store = self.settings.read(cx);
        let (settings, options) = (store.settings(), store.options());
        let mut rows = vec![Row {
            heading: Some(wording::texts().find_projects),
            title: wording::texts().from_sessions.into(),
            hint: wording::texts().from_sessions_hint.into(),
            choices: switch(settings.from_sessions, Change::FromSessions),
            takes_keys: false,
        }];
        // Those turned off just now stay, to be turned on again.
        let missing = settings.roots.iter();
        let missing = missing.filter(|root| !options.folders.contains(root));
        rows.extend(options.folders.iter().chain(missing).map(|folder| {
            let on = settings.roots.contains(folder);
            let hint = if !on {
                String::new()
            } else if options.folders.contains(folder) {
                wording::project_count(self.projects_in(folder, cx))
            } else {
                wording::texts().folder_missing.to_owned()
            };
            Row {
                heading: None,
                title: self.short(folder),
                hint: hint.into(),
                choices: switch(on, |on| Change::SearchIn {
                    folder: folder.clone(),
                    on,
                }),
                takes_keys: false,
            }
        }));
        rows.push(Row {
            heading: None,
            title: wording::texts().other_folder.into(),
            hint: wording::texts().other_folder_hint.into(),
            choices: vec![Choice {
                label: Label::Text(wording::texts().choose_folder.into()),
                act: Act::ChooseFolder,
                in_effect: false,
            }],
            takes_keys: false,
        });
        rows
    }

    fn projects_in(&self, folder: &Path, cx: &App) -> usize {
        let items = self.store.read(cx).items().iter();
        items
            .filter(|item| item.project.path.starts_with(folder))
            .count()
    }

    fn short(&self, path: &Path) -> SharedString {
        wording::short_path(path, self.home.as_deref()).into()
    }

    fn choose_folder(&mut self, cx: &mut Context<Self>) {
        let chosen = ask_for_folder(wording::texts().search_here, cx);
        cx.spawn(async move |this, cx| {
            let chosen = chosen.await;
            // An error means that the page has closed.
            this.update(cx, |this, cx| match chosen {
                Ok(Some(folder)) => this.change(Change::SearchIn { folder, on: true }, cx),
                Ok(None) => {}
                Err(problem) => cx.emit(problem),
            })
            .ok();
        })
        .detach();
    }

    fn act(&mut self, act: Act, cx: &mut Context<Self>) {
        match act {
            Act::Change(change) => self.change(change, cx),
            Act::ChooseFolder => self.choose_folder(cx),
            Act::NameOpener => cx.emit(NameOpener),
        }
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
            self.act(choice.act, cx);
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

    pub fn select_title(&mut self, title: &str, cx: &mut Context<Self>) {
        let row = self.rows(cx).iter().position(|row| row.title == title);
        self.select(row.unwrap_or_default(), cx);
    }

    #[cfg(test)]
    pub fn selected_title(&self, cx: &App) -> SharedString {
        self.rows(cx).swap_remove(self.selected).title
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
        let act = choice.act;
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
                    this.act(act.clone(), cx);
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
                    .child(wording::texts().press_keys)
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

fn shortcut_row(settings: &Settings, options: &Options) -> Row {
    let possible = options.shortcut;
    let on = settings.shortcut.as_deref();
    let choice = |keys: Option<&str>| Choice {
        label: match keys {
            Some(keys) => Label::Keys(codepick_system::shown_keys(keys).to_owned().into()),
            None => Label::Text(wording::texts().off.into()),
        },
        act: Act::Change(Change::Shortcut(keys.map(str::to_owned))),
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
        heading: Some(wording::texts().general),
        title: wording::texts().shortcut.into(),
        hint: if possible {
            wording::texts().shortcut_hint.into()
        } else if let Some(keys) = &options.shortcut_of_desktop {
            (wording::texts().shortcut_set_by_desktop)(&KeyCaps::text_of(keys)).into()
        } else {
            wording::texts().shortcut_of_desktop.into()
        },
        choices,
        takes_keys: possible,
    }
}

fn notice_rows(settings: &Settings, possible: bool) -> Vec<Row> {
    let mut rows = vec![Row {
        heading: Some(wording::texts().notices),
        title: wording::texts().notify.into(),
        hint: if possible {
            wording::texts().notify_hint.into()
        } else {
            wording::texts().notify_needs_app.into()
        },
        choices: switch(settings.notify, Change::Notify),
        takes_keys: false,
    }];
    if settings.notify {
        let about = |kind, title: &'static str, hint: &'static str| Row {
            heading: None,
            title: title.into(),
            hint: hint.into(),
            choices: switch(settings.tells(kind), |on| Change::NotifyAbout { kind, on }),
            takes_keys: false,
        };
        rows.push(about(
            Kind::Waiting,
            wording::texts().notify_waiting,
            wording::texts().notify_waiting_hint,
        ));
        rows.push(about(
            Kind::Review,
            wording::texts().notify_review,
            wording::texts().notify_review_hint,
        ));
        rows.push(about(
            Kind::Summary,
            wording::texts().notify_summary,
            wording::texts().notify_summary_hint,
        ));
        rows.push(about(
            Kind::Memo,
            wording::texts().notify_memo,
            wording::texts().notify_memo_hint,
        ));
    }
    rows
}

fn switch(on: bool, change: impl Fn(bool) -> Change) -> Vec<Choice> {
    [(false, wording::texts().off), (true, wording::texts().on)]
        .map(|(value, label)| Choice {
            label: Label::Text(label.into()),
            act: Act::Change(change(value)),
            in_effect: on == value,
        })
        .into()
}

/// The first one found, or a certain one. What was chosen but is gone counts as the former.
fn one_of(
    found: impl Iterator<Item = (impl AsRef<str>, impl Into<SharedString>)>,
    chosen: Option<&str>,
    change: impl Fn(Option<String>) -> Change,
) -> Vec<Choice> {
    let mut choices: Vec<_> = found
        .map(|(id, name)| Choice {
            label: Label::Text(name.into()),
            act: Act::Change(change(Some(id.as_ref().to_owned()))),
            in_effect: chosen == Some(id.as_ref()),
        })
        .collect();
    let automatic = Choice {
        label: Label::Text(wording::texts().automatic.into()),
        act: Act::Change(change(None)),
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
            .child(page::header(
                "Codepick".into(),
                wording::texts().settings,
                cx,
            ))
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
