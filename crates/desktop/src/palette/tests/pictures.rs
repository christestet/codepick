//! Pictures of the window, drawn by the real renderer without a screen:
//!
//!     cargo test -p codepick-desktop pictures -- --ignored
//!
//! They land in `target/pictures`. Ignored, because they need a graphics card.

use codepick_core::briefing::{SummaryText, mark};
use codepick_core::memo::Progress;
use gpui::{HeadlessAppContext, PlatformTextSystem, WindowAppearance, size};

use super::*;
use crate::assets::Assets;
use crate::theme::Theme;

#[test]
#[ignore = "needs a graphics card"]
fn pictures() {
    let mut cx = HeadlessAppContext::with_platform(
        text_system(),
        Arc::new(Assets),
        gpui_platform::current_headless_renderer,
    );
    cx.update(app::init);
    let computer = Arc::new(demo());
    let services = services(&computer);
    let settings = cx.update(|cx| cx.new(|_| settings_store(&computer)));
    let store = cx.update(|cx| cx.new(|cx| ProjectStore::new(services, cx)));
    let window = cx
        .open_window(size(gpui::px(720.), gpui::px(640.)), |window, cx| {
            let palette = cx.new(|cx| Palette::new(store, settings.clone(), window, cx));
            palette.focus_handle(cx).focus(window, cx);
            palette
        })
        .unwrap();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    std::fs::create_dir_all(folder).unwrap();
    for (name, appearance, language) in [
        ("light", WindowAppearance::Light, "en"),
        ("dark", WindowAppearance::Dark, "en"),
        ("german", WindowAppearance::Dark, "de"),
    ] {
        let change = Change::Language(Some(language.to_owned()));
        cx.update(|cx| settings.update(cx, |settings, cx| settings.change(change, cx)));
        cx.run_until_parked();
        cx.update(|cx| Theme::install(appearance, cx));
        for view in [
            "palette",
            "menu",
            "sessions",
            "decisions",
            "briefing",
            "facts",
            "settings",
            "sending",
            "note",
            "openers",
            "command",
        ] {
            window
                .update(&mut cx, |palette, window, cx| {
                    palette.close_menu(window, cx);
                    palette.close_page(window, cx);
                    // The third has no summary.
                    palette.select(
                        match view {
                            "facts" => 2,
                            "note" => 3,
                            _ => 0,
                        },
                        cx,
                    );
                    match view {
                        "menu" => palette.show_actions(window, cx),
                        "sessions" => {
                            palette.show_sessions(palette.selected().unwrap(), window, cx)
                        }
                        "decisions" => {
                            palette.show_decisions(palette.selected().unwrap(), window, cx)
                        }
                        "command" => palette.name_opener_of_selected(window, cx),
                        "openers" => palette.choose_opener(window, cx),
                        "note" => palette.show_note(palette.selected().unwrap(), window, cx),
                        "settings" | "sending" => palette.show_settings(window, cx),
                        "briefing" | "facts" => {
                            palette.show_briefing(palette.selected().unwrap(), window, cx)
                        }
                        _ => {}
                    }
                })
                .unwrap();
            cx.run_until_parked();
            if view == "sending" {
                // Further down: what goes to an agent.
                window
                    .update(&mut cx, |palette, _, cx| {
                        if let Some(PageView::Settings(view)) =
                            palette.page.as_ref().map(|p| &p.view)
                        {
                            view.update(cx, |view, cx| {
                                view.select_title(crate::wording::texts().renew_summaries, cx)
                            });
                        }
                    })
                    .unwrap();
                cx.run_until_parked();
            }
            let image = cx.capture_screenshot(window.into()).unwrap();
            image.save(format!("{folder}/{view}-{name}.png")).unwrap();
        }
    }

    // The film in the README: each step with its seconds. `make pictures` puts them together.
    let english = Change::Language(Some("en".to_owned()));
    cx.update(|cx| settings.update(cx, |settings, cx| settings.change(english, cx)));
    let folder = format!("{folder}/demo");
    std::fs::create_dir_all(&folder).unwrap();
    let mut list = String::new();
    for (number, (step, seconds)) in [
        ("", 2.2),
        ("s", 0.3),
        ("si", 0.3),
        ("sig", 1.2),
        ("briefing", 4.0),
        ("sessions", 3.0),
        ("decisions", 3.5),
    ]
    .into_iter()
    .enumerate()
    {
        window
            .update(&mut cx, |palette, window, cx| {
                palette.close_page(window, cx);
                let project = palette.selected();
                match step {
                    "briefing" => palette.show_briefing(project.unwrap(), window, cx),
                    "sessions" => palette.show_sessions(project.unwrap(), window, cx),
                    "decisions" => palette.show_decisions(project.unwrap(), window, cx),
                    typed => {
                        palette
                            .search
                            .update(cx, |search, cx| search.set_value(typed, window, cx));
                        // Only real typing starts a search.
                        palette.find(None, cx);
                    }
                }
            })
            .unwrap();
        cx.run_until_parked();
        if step.is_empty() {
            window
                .update(&mut cx, |palette, _, cx| palette.select(0, cx))
                .unwrap();
            cx.run_until_parked();
        }
        let image = cx.capture_screenshot(window.into()).unwrap();
        image.save(format!("{folder}/{number}.png")).unwrap();
        list += &format!("file '{number}.png'\nduration {seconds}\n");
    }
    // ffmpeg takes the duration of the last picture only if another one follows.
    list += "file '6.png'\n";
    std::fs::write(format!("{folder}/list"), list).unwrap();
}

/// The whole macOS platform insists on the main thread, which tests do not run on.
fn text_system() -> Arc<dyn PlatformTextSystem> {
    #[cfg(target_os = "macos")]
    return Arc::new(gpui_platform_apple::AppleTextSystem::new());
    #[cfg(not(target_os = "macos"))]
    return gpui_platform::current_platform(true).text_system();
}

fn demo() -> Computer {
    const HOUR: i64 = 3600;
    let state = |subject: &str, age, by_agent, dirty, ahead| {
        let commit = Commit {
            at: unix_now() - age,
            subject: subject.to_owned(),
            sha: subject.to_owned(),
            why: "The old way broke whenever the laptop was closed.".to_owned(),
            added: 48,
            removed: 12,
            by_agent,
        };
        let status = Status {
            branch: "main".to_owned(),
            dirty,
            ahead,
            ..Status::default()
        };
        ProjectState::assess(status, Some(commit.clone()), vec![commit])
    };
    let states = [
        (
            "signal",
            state("fix: reconnect after sleep", 2 * HOUR, false, 0, 0),
        ),
        (
            "atlas-studio",
            state("feat: export as PDF", HOUR / 3, true, 0, 0),
        ),
        (
            "field-notes",
            state("docs: describe sync", 25 * HOUR, false, 2, 0),
        ),
        (
            "customer-portal",
            state("feat: invoices", 48 * HOUR, false, 0, 3),
        ),
        ("dotfiles", state("fix: prompt", 190 * HOUR, false, 0, 0)),
    ];
    let states: HashMap<_, _> = states.into();
    let talks = talks();
    let summary = Summary {
        path: "/work/signal".into(),
        mark: mark(states.get("signal"), talks.first()),
        at: unix_now() - 120,
        by: "claude".to_owned(),
        text: SummaryText {
            goal: "The connection should survive when the laptop sleeps.".to_owned(),
            state: "The fix is in place and committed; a test is missing.".to_owned(),
            changed: vec![
                "The socket is closed when the system goes to sleep".to_owned(),
                "New attempts wait from one second up to a minute, so that a server that is \
                 just starting is not flooded"
                    .to_owned(),
            ],
            why: "The client kept writing into a dead connection.".to_owned(),
            open: vec!["Should a test put the system to sleep?".to_owned()],
            next: "Decide on the sleep test".to_owned(),
            check: vec!["Why does the pause grow?".to_owned()],
        },
    };
    let memo = |text: &str, progress| Note {
        memo: Memo::new(text, progress, unix_now()),
        ..Note::default()
    };
    let note = Note {
        summary: Some(summary),
        ..Note::default()
    };
    Computer {
        notes: Mutex::new(
            [
                ("/work/signal".into(), note),
                ("/work/field-notes".into(), memo("", Progress::Going)),
                (
                    "/work/customer-portal".into(),
                    memo(
                        "Waits for the new contract; Anna asks the customer again on Monday \
                         and tells us which invoices are affected",
                        Progress::Blocked,
                    ),
                ),
            ]
            .into(),
        ),
        answer: Some(""),
        two_agents: true,
        own_openers: Mutex::new([("/work/signal".into(), "zed".to_owned())].into()),
        names: vec![
            "signal",
            "atlas-studio",
            "field-notes",
            "customer-portal",
            "weather-station",
            "dotfiles",
            "book-shelf",
        ],
        settings: Mutex::new(Settings {
            roots: vec!["/disk".into()],
            ..Settings::default()
        }),
        on_disk: vec!["bird-feeder", "tide-table"],
        hidden: Mutex::new([PathBuf::from("/disk/old-experiment")].into()),
        pins: Mutex::new(["signal", "atlas-studio"].map(str::to_owned).into()),
        states,
        damaged: vec!["weather-station"],
        sessions: [
            ("signal", talks),
            (
                "field-notes",
                vec![session(
                    "f",
                    90_000,
                    "Describe how the sync works",
                    "Described.",
                )],
            ),
        ]
        .into(),
        ..Computer::default()
    }
}

fn talks() -> Vec<Session> {
    let mut first = session(
        "1",
        300,
        "The connection is lost when the laptop sleeps. Find out why and fix it.",
        "The socket was never closed, so the client kept writing into a dead connection.\n\n\
        I now close it when the system goes to sleep and connect again afterwards, with a \
        pause that grows from one second to a minute.\n\nShall I add a test that puts the \
        system to sleep?",
    );
    first.asked("Keep the pause short on the first try");
    first.replied(
        "The first attempt now comes after one second.\n\nShould the longest pause stay at a \
         minute, or may it grow to five when the server is down for long?",
    );
    first.title = "Reconnect after sleep".to_owned();
    first.files = ["src/socket.rs", "src/retry.rs", "tests/sleep.rs"]
        .map(str::to_owned)
        .into();
    vec![
        first.finish().unwrap(),
        session("2", 80_000, "Show the signal strength as bars", "Shown."),
        session(
            "3",
            400_000,
            "Set up the project with a small command line",
            "Set up.",
        ),
    ]
}
