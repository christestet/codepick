#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod actions;
mod app;
mod assets;
mod doctor;
mod logging;
mod palette;
mod presence;
mod settings;
mod store;
mod theme;
mod trace;
mod ui;
mod watch;
mod wording;

use std::process::ExitCode;
use std::time::{Instant, UNIX_EPOCH};

use codepick_system::Claim;

use crate::trace::Operation;

fn main() -> ExitCode {
    let start = Instant::now();
    let argument = std::env::args().nth(1);
    let mut hidden = false;
    let measure = match argument.as_deref() {
        None => None,
        Some(codepick_system::IN_BACKGROUND) => {
            hidden = true;
            None
        }
        Some("--measure-start") => Some(start),
        Some("--version") => {
            println!("Codepick {}", env!("CODEPICK_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(option @ ("--doctor" | "--try-summary")) => {
            logging::init();
            let services = app::services();
            let report = if option == "--doctor" {
                doctor::examine(&services)
            } else {
                doctor::try_summary(&services)
            };
            print!("{}", report.text);
            return if report.healthy {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
        Some(_) => {
            eprintln!(
                "Usage: codepick-desktop [--background | --version | --doctor | --try-summary | --measure-start]"
            );
            return ExitCode::from(2);
        }
    };
    logging::init();
    tracing::info!(
        version = env!("CODEPICK_VERSION"),
        os = std::env::consts::OS,
        "starting"
    );
    if let Some(start) = measure {
        app::measure(start);
        return ExitCode::SUCCESS;
    }
    if hidden && codepick_system::is_running() {
        // Calling it would open its window.
        tracing::info!("one runs already");
        return ExitCode::SUCCESS;
    }
    let operation = Operation::start("claim");
    let claim = operation.run(|| codepick_system::claim(&build()));
    match operation.finish(claim) {
        Ok(Claim::Called) => tracing::info!("the one that runs shows its window"),
        Ok(Claim::First(instance)) => app::run(instance, hidden),
        // Better one too many than none.
        Err(failure) => app::run_alone(failure),
    }
    ExitCode::SUCCESS
}

/// Differs after an update, so that the new program replaces the old one in the background.
fn build() -> String {
    let changed = std::env::current_exe()
        .and_then(|path| path.metadata()?.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok());
    let changed = changed.map_or(0, |time| time.as_millis());
    format!("{} {changed}", env!("CODEPICK_VERSION"))
}
