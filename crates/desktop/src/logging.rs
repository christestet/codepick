//! Where log lines go. They stay on this computer.
//!
//! The file gets JSON, one object per line; a terminal gets readable text. `CODEPICK_LOG`
//! sets what is written, for example `debug` or `codepick_system=debug`. Lines may name
//! paths, but never search texts, commit messages or file contents.

use std::backtrace::Backtrace;
use std::env;
use std::io::{self, IsTerminal};
use std::path::PathBuf;

use tracing::error;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer, fmt};

const DEFAULT: &str = "warn,codepick_desktop=info,codepick_system=info";
const DAYS: usize = 7;

pub fn init() {
    let mut problem = None;
    let file = open_file().unwrap_or_else(|error| {
        problem = Some(error);
        None
    });
    let file = file.map(|file| {
        // Written at once, not from a second thread: the last lines before a crash matter.
        fmt::layer()
            .json()
            .flatten_event(true)
            .with_current_span(false)
            .with_writer(std::sync::Mutex::new(file))
            .with_filter(filter())
    });
    let terminal = io::stderr()
        .is_terminal()
        .then(|| fmt::layer().with_writer(io::stderr).with_filter(filter()));
    let installed = tracing_subscriber::registry()
        .with(file)
        .with(terminal)
        .try_init();
    if let Err(error) = installed {
        eprintln!("codepick: no log: {error}");
    }
    if let Some(problem) = problem {
        eprintln!("codepick: no log file: {problem}");
    }
    log_panics();
}

fn filter() -> EnvFilter {
    EnvFilter::try_from_env("CODEPICK_LOG").unwrap_or_else(|_| EnvFilter::new(DEFAULT))
}

fn open_file() -> Result<Option<RollingFileAppender>, Box<dyn std::error::Error>> {
    let Some(folder) = folder() else {
        return Ok(None);
    };
    std::fs::create_dir_all(&folder)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(Some(
        RollingFileAppender::builder()
            .rotation(Rotation::DAILY)
            .filename_prefix("codepick")
            .filename_suffix("jsonl")
            .max_log_files(DAYS)
            .build(folder)?,
    ))
}

/// The usual place of each platform.
pub fn folder() -> Option<PathBuf> {
    let variable = |name| {
        env::var_os(name)
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    if cfg!(target_os = "macos") {
        Some(env::home_dir()?.join("Library/Logs/Codepick"))
    } else if cfg!(windows) {
        Some(variable("LOCALAPPDATA")?.join("Codepick").join("logs"))
    } else {
        let state = variable("XDG_STATE_HOME");
        Some(
            state
                .or_else(|| Some(env::home_dir()?.join(".local/state")))?
                .join("codepick"),
        )
    }
}

/// A crash leaves its reason and place in the log before the usual message appears.
fn log_panics() {
    let usual = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        let backtrace = Backtrace::force_capture();
        error!(code = "panic", %panic, %backtrace, "crashed");
        usual(panic);
    }));
}
