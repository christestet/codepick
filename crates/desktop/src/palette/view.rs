//! How the list and what is around it look.

use super::*;

impl Palette {
    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .id("header")
            .flex()
            .flex_none()
            .items_center()
            .gap(px(12.))
            .h(px(64.))
            .px(px(18.))
            .border_b_1()
            .border_color(theme.line)
            // There is no title bar, so the empty parts of the header move the window.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(icon(Icon::Search, px(22.), theme.ink))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(TEXT_SEARCH)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(Input::new(&self.search)),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_DETAIL)
                    .text_color(theme.dim)
                    .child(wording::project_count(self.results.len())),
            )
            .child(Command::new(wording::texts().close, Dismiss).keys_only())
    }

    fn render_list(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let content = if self.results.is_empty() {
            self.render_empty(cx).into_any_element()
        } else {
            let now = unix_now();
            let entry = cx.processor(move |this, index, _: &mut Window, cx| {
                this.render_entry(index, now, cx)
            });
            list(self.list.clone(), entry)
                .size_full()
                .into_any_element()
        };
        div()
            .id("projects")
            .debug_selector(|| "projects".into())
            .role(Role::ListBox)
            .aria_label(wording::texts().projects)
            .flex_1()
            .min_h_0()
            .p(px(9.))
            .child(content)
    }

    fn render_entry(&self, index: usize, now: i64, cx: &Context<Self>) -> gpui::AnyElement {
        let store = self.store.read(cx);
        let hit = match self.results.entries().get(index) {
            Some(Entry::Section(section)) => {
                return row::heading(wording::section(*section), cx).into_any_element();
            }
            Some(Entry::Matches) => {
                return row::heading(wording::texts().results, cx).into_any_element();
            }
            Some(Entry::Hit(hit)) => *hit,
            None => return div().into_any_element(),
        };
        let Some(item) = self.results.item(hit).and_then(|i| store.items().get(i)) else {
            return div().into_any_element();
        };
        let selected = hit == self.results.selected();
        row::project_row(item, hit, selected, now, self.home.as_deref(), cx)
            .on_click(cx.listener(move |this, _, window, cx| {
                this.open(hit, OpenIn::SameWindow, window, cx);
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, _, window, cx| {
                    this.select(hit, cx);
                    this.show_actions(window, cx);
                }),
            )
            .into_any_element()
    }

    fn render_empty(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let store = self.store.read(cx);
        let (title, hint) = if store.is_loaded() {
            wording::empty(!store.items().is_empty())
        } else {
            (wording::texts().loading, "")
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .child(
                div()
                    .text_size(TEXT_TITLE)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_size(TEXT_DETAIL)
                    .text_color(cx.theme().dim)
                    .child(hint),
            )
    }

    /// Always the same height, so that nothing jumps while selecting.
    fn render_details(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let store = self.store.read(cx);
        let item = self
            .results
            .item(self.results.selected())
            .and_then(|index| store.items().get(index));
        let text = item.map(|item| {
            let session = item.session.as_ref();
            let name = session.map_or(&item.project.name, |session| &session.title);
            let name = match item.next_step() {
                Some(step) => wording::next_step(step),
                None => name.clone(),
            };
            let noted = Some(&item.memo().text).filter(|text| !text.is_empty());
            let name = noted.cloned().unwrap_or(name);
            let titled = noted.is_some() || session.is_some() || item.next_step().is_some();
            match &item.inspection {
                Inspection::Known(state) if titled => (name, wording::details(state)),
                Inspection::Known(state) => {
                    let last = state.last_commit.as_ref();
                    let title = last.map(|commit| wording::last_commit(&commit.subject));
                    (title.unwrap_or(name), wording::details(state))
                }
                Inspection::Failed(failure) => (name, wording::failure(failure)),
                Inspection::Pending | Inspection::NoRepository => {
                    let origin = session.map(|s| wording::session_origin(s, unix_now()));
                    let kind = || wording::kind(item.project.kind).to_owned();
                    (name, origin.unwrap_or_else(kind))
                }
            }
        });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .justify_center()
            .gap(px(4.))
            .h(px(76.))
            .px(px(20.))
            .border_t_1()
            .border_color(theme.line)
            .bg(theme.details)
            .children(
                text.map(|(title, facts)| {
                    [
                        div()
                            .truncate()
                            .text_size(TEXT_TITLE)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                        div()
                            .truncate()
                            .text_size(TEXT_DETAIL)
                            .text_color(theme.dim)
                            .child(facts),
                    ]
                })
                .into_iter()
                .flatten(),
            )
    }

    fn render_footer(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(8.))
            .h(px(50.))
            .px(px(16.))
            .border_t_1()
            .border_color(theme.line)
            .bg(theme.footer)
            .child(img(LOGO).size(px(24.)).flex_none())
            .child(
                div()
                    .flex_none()
                    .text_size(TEXT_BODY)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.dim)
                    .child(concat!("Codepick ", env!("CODEPICK_VERSION"))),
            )
            .child(
                div()
                    .id("notice")
                    .role(Role::Status)
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(TEXT_DETAIL)
                    .text_color(theme.accent)
                    .children(self.notice.clone()),
            )
            .map(|footer| match self.page.as_ref().map(|page| &page.view) {
                Some(PageView::Sessions(_)) => footer
                    .child(Command::new(wording::texts().new_session, StartAgent))
                    .child(Command::new(
                        wording::texts().continue_session,
                        ContinueSession,
                    ))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Briefing(_)) => footer
                    .child(Command::new(wording::texts().summarize, Summarize))
                    .child(Command::new(wording::texts().understood, Understood))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Decisions(_)) => footer
                    .child(Command::new(wording::texts().briefing, ShowBriefing))
                    .child(Command::new(wording::texts().sessions, ShowSessions))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Settings(view)) => footer
                    .when(view.read(cx).can_change_keys(cx), |footer| {
                        footer.child(Command::new(wording::texts().change_keys, ChangeKeys))
                    })
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().back, Dismiss)),
                Some(PageView::Note(_) | PageView::Command(_)) => footer
                    .child(Command::new(wording::texts().save, Save))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().cancel, Dismiss)),
                None if self.results.is_empty() => {
                    footer.child(Command::new(wording::texts().add_project, AddProject))
                }
                None => footer
                    .child(Command::new(wording::texts().open, Open))
                    .child(div().w(px(1.)).h(px(18.)).bg(theme.line))
                    .child(Command::new(wording::texts().actions, ShowActions)),
            })
    }
}

/// What the empty search field says, also to a screen reader.
pub(super) fn name_search(
    input: &mut InputState,
    window: &mut Window,
    cx: &mut Context<InputState>,
) {
    input.set_placeholder(wording::texts().search_placeholder, window, cx);
    input.set_accessibility(
        InputAccessibility::new(Some(Role::SearchInput))
            .with_label(Some(wording::texts().search_label.into())),
    );
}

impl Render for Palette {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let menu = self.menu.as_ref().map(|menu| {
            div()
                .absolute()
                .right(px(12.))
                .bottom(px(56.))
                .child(menu.view.clone())
        });
        div()
            .key_context(if self.page.is_some() { PAGE } else { PALETTE })
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .overflow_hidden()
            .bg(theme.base)
            .text_color(theme.ink)
            // macOS and Windows round and frame the window themselves.
            .when(
                cfg!(any(target_os = "linux", target_os = "freebsd")),
                |root| root.rounded(px(13.)).border_1().border_color(theme.line),
            )
            .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.move_by(1, cx)))
            .on_action(cx.listener(|this, _: &SelectPrevious, _, cx| this.move_by(-1, cx)))
            .on_action(cx.listener(|this, _: &Open, window, cx| {
                this.open(this.results.selected(), OpenIn::SameWindow, window, cx)
            }))
            .on_action(cx.listener(|this, _: &OpenInNewWindow, window, cx| {
                this.open(this.results.selected(), OpenIn::NewWindow, window, cx)
            }))
            .on_action(cx.listener(|this, result: &OpenResult, window, cx| {
                this.open(result.0, OpenIn::SameWindow, window, cx)
            }))
            .on_action(cx.listener(|this, _: &TogglePin, _, cx| {
                if let Some(project) = this.selected() {
                    this.store
                        .update(cx, |store, cx| store.toggle_pin(project, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &CopyPath, _, cx| {
                if let Some(project) = this.selected() {
                    let path = project.path.display().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(path));
                    this.tell(wording::texts().path_copied, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Reveal, _, cx| {
                if let Some(project) = this.selected() {
                    tracing::info!(path = %project.path.display(), "revealing");
                    cx.reveal_path(&project.path);
                }
            }))
            .on_action(cx.listener(|this, _: &FocusSearch, window, cx| {
                this.search
                    .update(cx, |search, cx| search.focus(window, cx));
            }))
            .on_action(
                cx.listener(|this, _: &ShowActions, window, cx| this.show_actions(window, cx)),
            )
            .on_action(cx.listener(|this, _: &ShowSessions, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_sessions(project, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowDecisions, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_decisions(project, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowBriefing, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_briefing(project, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ShowNote, window, cx| {
                if let Some(project) = this.subject() {
                    this.show_note(project, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &ShowSettings, window, cx| this.show_settings(window, cx)),
            )
            .on_action(cx.listener(|this, _: &StartAgent, _, cx| this.start_agent(None, cx)))
            .on_action(cx.listener(|this, agent: &StartCertainAgent, _, cx| {
                this.start_agent(Some(agent.0), cx);
            }))
            .on_action(
                cx.listener(|this, _: &ChooseAgent, window, cx| this.choose_agent(window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ChooseOpener, window, cx| this.choose_opener(window, cx)),
            )
            .on_action(cx.listener(|this, _: &AddProject, window, cx| this.add_project(window, cx)))
            .on_action(cx.listener(|this, _: &NameOpener, window, cx| {
                this.name_opener_of_selected(window, cx);
            }))
            .on_action(cx.listener(|this, _: &NameOpenerForAll, window, cx| {
                this.name_first_opener(window, cx);
            }))
            .on_action(cx.listener(|this, opener: &OpenAllWith, _, cx| {
                this.open_all_with(opener.0.clone(), cx);
            }))
            .on_action(cx.listener(|this, opener: &UseOpener, window, cx| {
                this.use_opener(opener.0.clone(), window, cx);
            }))
            .on_action(cx.listener(|this, _: &Hide, _, cx| this.hide(cx)))
            .on_action(cx.listener(|_, _: &Dismiss, _, cx| cx.emit(DismissEvent)))
            .on_action(cx.listener(|_, _: &CloseWindow, _, cx| cx.emit(DismissEvent)))
            .map(|root| match self.page.as_ref().map(|page| &page.view) {
                Some(PageView::Sessions(view)) => root.child(view.clone()),
                Some(PageView::Briefing(view)) => root.child(view.clone()),
                Some(PageView::Decisions(view)) => root.child(view.clone()),
                Some(PageView::Settings(view)) => root.child(view.clone()),
                Some(PageView::Note(view)) => root.child(view.clone()),
                Some(PageView::Command(view)) => root.child(view.clone()),
                None => root
                    .child(self.render_header(cx))
                    .child(self.render_list(cx))
                    .child(self.render_details(cx)),
            })
            .child(self.render_footer(cx))
            .children(menu)
    }
}
