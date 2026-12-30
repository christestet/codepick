use std::io::{self, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum Failure {
    #[error("not started: {0}")]
    NotStarted(String),
    #[error("stopped after {} ms", .0.as_millis())]
    TooSlow(Duration),
    /// With what the program said about it.
    #[error("{status}: {message}")]
    Failed { status: String, message: String },
}

/// Standard output of a successful run. A program that takes longer is stopped: one
/// repository on a dead network drive must not hold up the others.
pub fn capture(command: &mut Command, limit: Duration) -> Result<String, Failure> {
    converse(command, None, limit)
}

/// The same for a program that reads `input`.
pub fn converse(
    command: &mut Command,
    input: Option<String>,
    limit: Duration,
) -> Result<String, Failure> {
    let start = Instant::now();
    let not_started = |error: io::Error| Failure::NotStarted(error.to_string());
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(not_started)?;
    if let (Some(mut pipe), Some(input)) = (child.stdin.take(), input) {
        thread::spawn(move || {
            // A program that ends early closes the pipe; its status says why.
            if let Err(error) = pipe.write_all(input.as_bytes()) {
                tracing::debug!(%error, "input was not read to the end");
            }
        });
    }
    // Read both while it runs, or a full pipe would block it.
    let stdout = child.stdout.take().map(read_aside);
    let stderr = child.stderr.take().map(read_aside);
    let collect = |pipe: Option<mpsc::Receiver<Vec<u8>>>| {
        let left = limit.saturating_sub(start.elapsed());
        pipe.map_or(Ok(Vec::new()), |pipe| pipe.recv_timeout(left))
    };
    let (Ok(stdout), Ok(stderr)) = (collect(stdout), collect(stderr)) else {
        if let Err(error) = stop(&mut child) {
            tracing::warn!(%error, "a program that took too long could not be stopped");
        }
        return Err(Failure::TooSlow(limit));
    };
    let status = child.wait().map_err(not_started)?;
    if status.success() {
        Ok(String::from_utf8_lossy(&stdout).into_owned())
    } else {
        Err(Failure::Failed {
            status: status.to_string(),
            message: {
                let said = String::from_utf8_lossy(&stderr).trim().to_owned();
                // Some complain on standard output.
                if said.is_empty() {
                    String::from_utf8_lossy(&stdout).trim().to_owned()
                } else {
                    said
                }
            },
        })
    }
}

fn stop(child: &mut Child) -> io::Result<()> {
    if cfg!(windows) {
        // Many agents are scripts there, and only the script would end.
        let id = child.id().to_string();
        let mut tree = Command::new("taskkill");
        tree.args(["/T", "/F", "/PID", &id])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if quiet(&mut tree).status()?.success() {
            return child.wait().map(drop);
        }
    }
    child.kill().and_then(|()| child.wait()).map(drop)
}

fn read_aside(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<Vec<u8>> {
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Err(error) = pipe.read_to_end(&mut bytes) {
            tracing::warn!(%error, "output of a program was cut off");
        }
        // Nobody listens any more after a timeout.
        send.send(bytes).ok();
    });
    receive
}

/// Keeps a console window from flashing up on Windows.
pub fn quiet(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shell(script: &str) -> Command {
        let (program, option) = if cfg!(windows) {
            ("cmd", "/c")
        } else {
            ("sh", "-c")
        };
        let mut command = Command::new(program);
        command.args([option, script]);
        command
    }

    /// On Windows it is started by another one, as most agents are.
    fn slow_program() -> Command {
        shell(if cfg!(windows) {
            "ping -n 20 127.0.0.1"
        } else {
            "exec sleep 20"
        })
    }

    #[test]
    fn a_failure_says_why() {
        let run = |script| capture(&mut shell(script), Duration::from_secs(5));
        assert_eq!(run("echo hi").unwrap().trim(), "hi");
        let Err(Failure::Failed { status, message }) = run("echo broken>&2&& exit 3") else {
            panic!("must fail");
        };
        assert!(status.contains('3'), "{status}");
        assert_eq!(message, "broken");
        let missing = capture(
            &mut Command::new("/no/such/program"),
            Duration::from_secs(1),
        );
        assert!(matches!(missing, Err(Failure::NotStarted(_))));
    }

    #[test]
    fn stops_what_takes_too_long() {
        let start = Instant::now();
        let limit = Duration::from_millis(50);
        let slow = capture(&mut slow_program(), limit);
        assert_eq!(slow, Err(Failure::TooSlow(limit)));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
}
