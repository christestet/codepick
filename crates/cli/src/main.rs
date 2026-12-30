//! `codepick`: for places without the window. Agents say through it what no transcript shows,
//! panels and people in a terminal read where the projects stand. Nothing here opens, changes
//! or confirms anything: with "Understood", an agent could confirm its own work.

mod status;
mod table;

use std::io::{self, IsTerminal, Read, Write};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use codepick_system::Signals;

const USAGE: &str = "\
Usage: codepick status           where all projects stand
       codepick status --json    the same for programs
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
        ["status"] => {
            let services = codepick_system::services();
            let status = status::look(&services, now());
            let language = table::language(&*services.preferences);
            let printed = print(&table::draw(&status, &language, colors()));
            for problem in &status.problems {
                eprintln!("codepick: {}", problem.text);
            }
            printed
        }
        ["status", "--json"] => {
            let status = status::look(&codepick_system::services(), now());
            match serde_json::to_string(&status) {
                Ok(status) => print(&status),
                Err(error) => {
                    eprintln!("codepick: {error}");
                    ExitCode::FAILURE
                }
            }
        }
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

/// Only for eyes, and not for those who do not want them (<https://no-color.org>).
fn colors() -> bool {
    let is_set = |name| std::env::var_os(name).is_some_and(|value| !value.is_empty());
    io::stdout().is_terminal()
        && !is_set("NO_COLOR")
        && std::env::var_os("TERM").is_some_and(|terminal| terminal != "dumb")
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
