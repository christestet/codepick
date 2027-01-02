//! What the user can do, and the keys for it.
//!
//! This table is the only place that names keys: key caps, menus and accessibility read
//! the shortcut of an action back from GPUI's keymap (see [`shortcut`]).

use gpui::{Action, App, KeyBinding, Keystroke, actions};

actions!(
    codepick,
    [
        /// Opens the selected project in its editor.
        Open,
        OpenInNewWindow,
        SelectNext,
        SelectPrevious,
        TogglePin,
        CopyPath,
        Reveal,
        FocusSearch,
        ShowActions,
        /// Past sessions of coding agents in the selected project.
        ShowSessions,
        ContinueSession,
        /// What the user noted about the selected project.
        ShowNote,
        /// What was typed on a page.
        Save,
        /// Puts a folder into the list.
        AddProject,
        /// Asks for a program of one's own.
        NameOpener,
        /// The same for all projects, to open the selected one with it.
        NameOpenerForAll,
        /// Asks what Enter shall open the selected project with.
        ChooseOpener,
        /// Begins a session with the preferred agent.
        StartAgent,
        /// Asks which agent to begin a session with.
        ChooseAgent,
        /// What agents asked in the selected project, and what the user decided.
        ShowDecisions,
        /// Where the selected project stands and how it got there.
        ShowBriefing,
        /// Sends the facts of the briefing to an agent.
        Summarize,
        /// Confirms the state shown, so that only newer commits count.
        Understood,
        ScrollUp,
        ScrollDown,
        /// Closes what is on top: the menu, else the window.
        Dismiss,
        /// Runs the marked menu entry.
        Confirm,
        ShowSettings,
        /// Takes the selected project out of the list.
        Hide,
        SelectLeft,
        SelectRight,
        /// Waits for new keys for the shortcut that works everywhere.
        ChangeKeys,
        /// Whatever is open in it. Codepick stays in the background.
        CloseWindow,
        /// Ends Codepick, also in the background.
        Quit,
    ]
);

/// Cmd on macOS and Ctrl elsewhere.
macro_rules! secondary {
    ($key:literal) => {
        if cfg!(target_os = "macos") {
            concat!("cmd-", $key)
        } else {
            concat!("ctrl-", $key)
        }
    };
}

/// These are also in the menu of the icon.
pub const SETTINGS_KEYS: &str = secondary!(",");
pub const QUIT_KEYS: &str = secondary!("q");

/// Opens the n-th result, counted from 0.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = codepick, no_json)]
pub struct OpenResult(pub usize);

/// Begins a session with the agent that has this id.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = codepick, no_json)]
pub struct StartCertainAgent(pub &'static str);

/// Opens the selected project with this from now on, see `codepick_core::Opener::id`. `None`
/// goes by the settings.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = codepick, no_json)]
pub struct UseOpener(pub Option<String>);

/// Opens the selected project with this, and from now on all that have nothing of their own.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = codepick, no_json)]
pub struct OpenAllWith(pub String);

/// Results that have a number key.
pub const NUMBERED: usize = NUMBER_KEYS.len();

const NUMBER_KEYS: [&str; 9] = [
    secondary!("1"),
    secondary!("2"),
    secondary!("3"),
    secondary!("4"),
    secondary!("5"),
    secondary!("6"),
    secondary!("7"),
    secondary!("8"),
    secondary!("9"),
];

/// Key contexts. Keys reach the innermost context first, and the text field, which lies
/// inside the palette, passes on what it has no use for.
pub const PALETTE: &str = "Palette";
pub const MENU: &str = "ActionsMenu";
pub const SESSIONS: &str = "Sessions";
pub const BRIEFING: &str = "Briefing";
pub const DECISIONS: &str = "Decisions";
pub const SETTINGS: &str = "Settings";
pub const NOTE: &str = "Note";
pub const COMMAND: &str = "Command";
/// Instead of [`PALETTE`] while a page is open, so that keys for the hidden list are off.
pub const PAGE: &str = "Page";

pub fn bind_keys(cx: &mut App) {
    let palette = Some(PALETTE);
    let menu = Some(MENU);
    let sessions = Some(SESSIONS);
    let briefing = Some(BRIEFING);
    let decisions = Some(DECISIONS);
    let settings = Some(SETTINGS);
    let page = Some(PAGE);
    let note = Some(NOTE);
    cx.bind_keys([
        KeyBinding::new("enter", Open, palette),
        KeyBinding::new("shift-enter", OpenInNewWindow, palette),
        KeyBinding::new("down", SelectNext, palette),
        KeyBinding::new("up", SelectPrevious, palette),
        KeyBinding::new(secondary!("p"), TogglePin, palette),
        KeyBinding::new(secondary!("c"), CopyPath, palette),
        KeyBinding::new(secondary!("o"), Reveal, palette),
        KeyBinding::new(secondary!("l"), FocusSearch, palette),
        KeyBinding::new(secondary!("k"), ShowActions, palette),
        KeyBinding::new("escape", Dismiss, palette),
        KeyBinding::new("down", SelectNext, menu),
        KeyBinding::new("up", SelectPrevious, menu),
        KeyBinding::new("enter", Confirm, menu),
        KeyBinding::new("escape", Dismiss, menu),
        KeyBinding::new(secondary!("k"), Dismiss, menu),
        KeyBinding::new(secondary!("s"), ShowSessions, palette),
        KeyBinding::new("down", SelectNext, sessions),
        KeyBinding::new("up", SelectPrevious, sessions),
        KeyBinding::new("pagedown", ScrollDown, page),
        KeyBinding::new("pageup", ScrollUp, page),
        KeyBinding::new("escape", Dismiss, page),
        KeyBinding::new(secondary!("b"), ShowBriefing, palette),
        KeyBinding::new(secondary!("b"), ShowBriefing, sessions),
        KeyBinding::new("down", SelectNext, briefing),
        KeyBinding::new("up", SelectPrevious, briefing),
        KeyBinding::new(secondary!("r"), Summarize, briefing),
        KeyBinding::new(secondary!("u"), Understood, briefing),
        KeyBinding::new(secondary!("s"), ShowSessions, briefing),
        KeyBinding::new(secondary!("b"), Dismiss, briefing),
        KeyBinding::new(secondary!("j"), ShowDecisions, palette),
        KeyBinding::new(secondary!("j"), ShowDecisions, sessions),
        KeyBinding::new(secondary!("j"), ShowDecisions, briefing),
        KeyBinding::new(secondary!("j"), Dismiss, decisions),
        KeyBinding::new("down", SelectNext, decisions),
        KeyBinding::new("up", SelectPrevious, decisions),
        KeyBinding::new(secondary!("b"), ShowBriefing, decisions),
        KeyBinding::new(secondary!("s"), ShowSessions, decisions),
        KeyBinding::new(secondary!("m"), ShowNote, palette),
        KeyBinding::new(secondary!("e"), ChooseOpener, palette),
        KeyBinding::new(secondary!("d"), AddProject, palette),
        KeyBinding::new("enter", Save, note),
        KeyBinding::new("enter", Save, Some(COMMAND)),
        KeyBinding::new("down", SelectNext, note),
        KeyBinding::new("up", SelectPrevious, note),
        KeyBinding::new(secondary!("n"), StartAgent, palette),
        KeyBinding::new(secondary!("n"), StartAgent, sessions),
        KeyBinding::new(secondary!("n"), StartAgent, briefing),
        KeyBinding::new(secondary!("shift-n"), ChooseAgent, palette),
        KeyBinding::new(secondary!("shift-h"), Hide, palette),
        KeyBinding::new(SETTINGS_KEYS, ShowSettings, palette),
        KeyBinding::new(SETTINGS_KEYS, Dismiss, settings),
        KeyBinding::new("down", SelectNext, settings),
        KeyBinding::new("up", SelectPrevious, settings),
        KeyBinding::new("left", SelectLeft, settings),
        KeyBinding::new("right", SelectRight, settings),
        KeyBinding::new("enter", Confirm, settings),
        KeyBinding::new("space", Confirm, settings),
        KeyBinding::new(secondary!("r"), ChangeKeys, settings),
        KeyBinding::new("enter", ContinueSession, sessions),
        KeyBinding::new(secondary!("s"), Dismiss, sessions),
        KeyBinding::new(QUIT_KEYS, Quit, None),
    ]);
    cx.bind_keys(
        NUMBER_KEYS
            .into_iter()
            .enumerate()
            .map(|(index, keys)| KeyBinding::new(keys, OpenResult(index), palette)),
    );
    if cfg!(target_os = "macos") {
        cx.bind_keys([KeyBinding::new("cmd-w", CloseWindow, None)]);
    }
}

/// The keys to show for an action, if it has any.
pub fn shortcut(action: &dyn Action, cx: &App) -> Option<Keystroke> {
    let keymap = cx.key_bindings();
    let keymap = keymap.borrow();
    let binding = keymap.bindings_for_action(action).next()?;
    Some(binding.keystrokes().first()?.inner().clone())
}
