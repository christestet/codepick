#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod actions;
mod app;
mod assets;
mod doctor;
mod logging;
mod palette;
mod store;
mod theme;
mod trace;
mod ui;
mod wording;

use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let start = Instant::now();
    let argument = std::env::args().nth(1);
    let measure = match argument.as_deref() {
        None => None,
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
                "Usage: codepick-desktop [--version | --doctor | --try-summary | --measure-start]"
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
    app::run(app::Options { measure });
    ExitCode::SUCCESS
}
