//! Pictures of the window, drawn by the real renderer without a screen:
//!
//!     cargo test -p codepick-desktop pictures -- --ignored
//!
//! They land in `target/pictures`. Ignored, because they need a graphics card.

use codepick_core::git::{Commit, Status};
use gpui::{HeadlessAppContext, PlatformTextSystem, WindowAppearance, size};

use super::*;
use crate::assets::Assets;
use crate::store::unix_now;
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
    let services = Services {
        catalog: computer.clone(),
        inspector: computer.clone(),
        launcher: computer,
    };
    let store = cx.update(|cx| cx.new(|cx| ProjectStore::new(services, cx)));
    let window = cx
        .open_window(size(gpui::px(720.), gpui::px(640.)), |window, cx| {
            let palette = cx.new(|cx| Palette::new(store, window, cx));
            palette.focus_handle(cx).focus(window, cx);
            palette
        })
        .unwrap();
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    std::fs::create_dir_all(folder).unwrap();
    for (name, appearance) in [
        ("light", WindowAppearance::Light),
        ("dark", WindowAppearance::Dark),
    ] {
        cx.update(|cx| Theme::install(appearance, cx));
        for menu in [false, true] {
            window
                .update(&mut cx, |palette, window, cx| {
                    if menu {
                        palette.show_actions(window, cx);
                    } else {
                        palette.close_menu(window, cx);
                    }
                })
                .unwrap();
            cx.run_until_parked();
            let view = if menu { "menu" } else { "palette" };
            let image = cx.capture_screenshot(window.into()).unwrap();
            image.save(format!("{folder}/{view}-{name}.png")).unwrap();
        }
    }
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
            by_agent,
            ..Commit::default()
        };
        let status = Status {
            branch: "main".to_owned(),
            dirty,
            ahead,
            ..Status::default()
        };
        ProjectState::assess(status, Some(commit.clone()), &[commit])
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
    Computer {
        names: vec![
            "signal",
            "atlas-studio",
            "field-notes",
            "customer-portal",
            "weather-station",
            "dotfiles",
            "book-shelf",
        ],
        pins: Mutex::new(["signal", "atlas-studio"].map(str::to_owned).into()),
        states: states.into(),
        damaged: vec!["weather-station"],
        ..Computer::default()
    }
}
