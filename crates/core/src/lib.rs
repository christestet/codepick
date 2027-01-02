//! What Codepick knows and decides.
//!
//! No I/O, no clock and no user interface: everything here is a plain function or type, so
//! it runs and is tested the same on every platform. Whatever has to touch the computer is
//! a trait in [`ports`], implemented by `codepick-system`. Results are facts, never
//! sentences; the wording belongs to the front end.

pub mod briefing;
pub mod decision;
pub mod editor;
pub mod error;
pub mod git;
pub mod memo;
pub mod notices;
pub mod ports;
pub mod project;
pub mod resume;
pub mod search;
pub mod services;
pub mod session;
pub mod settings;
pub mod state;

pub use briefing::{Briefing, Facts, Summary};
pub use decision::Decision;
pub use editor::{Editor, Opener};
pub use error::Error;
pub use memo::Memo;
pub use notices::{About, Claim, News, Notice};
pub use ports::{
    Catalog, DecisionLog, EditorHistory, History, Inspector, Latest, Launcher, Listing, Note,
    Notebook, Notes, OpenIn, Options, Preferences, Searched, Summarizer, Terminal, Transcripts,
};
pub use project::{Kind, Project, Section};
pub use resume::Continuation;
pub use services::{Decisions, Services};
pub use session::{Agent, Session};
pub use settings::{Change, Settings};
pub use state::{Level, ProjectState};
