//! `codepick`: for programs, not for people. Agents say through it what no transcript shows,
//! and panels read where the projects stand. Whatever the window can do is not here, and
//! neither is "Understood": an agent could then confirm its own work.

mod status;

use std::io::{self, Read, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use codepick_system::Signals;

const USAGE: &str = "\
Usage: codepick status --json    where all projects stand
       codepick hook AGENT       takes on standard input what a hook of this agent gets
       codepick --version

The window is codepick-desktop. More in docs/cli.md.";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args().skip(1).collect();
    let arguments: Vec<_> = arguments.iter().map(String::as_str).collect();
    match arguments[..] {
        ["hook", agent] => {
            hook(agent);
            ExitCode::SUCCESS
        }
        ["status", "--json"] => match status::report(&codepick_system::services(), now()) {
            Ok(report) => print(&report),
            Err(error) => {
                eprintln!("codepick: {error}");
                ExitCode::FAILURE
            }
        },
        ["--version"] => print(concat!("Codepick ", env!("CARGO_PKG_VERSION"))),
        ["--help" | "-h"] => print(USAGE),
        _ => {
            eprintln!("{USAGE}");
            // Not 2: agents take that from a hook as a "no" to what they want to do.
            ExitCode::FAILURE
        }
    }
}

/// Whatever happens, the agent goes on as if there were no hook. So this neither fails nor
/// writes to standard output, which some agents pass on to the model.
fn hook(agent: &str) {
    let mut said = Vec::new();
    let taken = io::stdin()
        .read_to_end(&mut said)
        .map_err(|error| error.to_string())
        .and_then(|_| serde_json::from_slice(&said).map_err(|error| error.to_string()))
        .and_then(|said| {
            let taken = Signals::new().take(agent, &said, now());
            taken.map_err(|error| error.to_string())
        });
    match taken {
        Ok(true) => {
            // If none runs, the next one reads it at its start.
            codepick_system::tell_running();
        }
        Ok(false) => {}
        Err(error) => eprintln!("codepick: {error}"),
    }
}

/// Fails if nobody reads it to the end.
fn print(text: &str) -> ExitCode {
    match writeln!(io::stdout().lock(), "{text}") {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_secs() as i64)
}
