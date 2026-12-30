//! Only one Codepick runs at a time. A later start asks it for its window and ends.
//!
//! Who holds the lock is the one that runs; the system frees it even after a crash. Next to
//! it is a socket on which later starts say what they want.

use std::fs::{File, TryLockError};
use std::io;
#[cfg(unix)]
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use codepick_core::Error;
#[cfg(windows)]
use uds_windows::{UnixListener, UnixStream};

use crate::notes;

/// How long a start waits for the one that runs to answer or to end.
const PATIENCE: Duration = Duration::from_secs(3);

pub enum Claim {
    /// Nobody else runs.
    First(Instance),
    /// Another one does, and shows its window now.
    Called,
}

/// What a later start wants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// The window. The token lets it take the focus on Wayland.
    Show { token: Option<String> },
    /// To take over, as it is another build, for example after an update.
    Leave,
    /// Nothing, but there is something new to know: an agent asks for permission.
    News,
}

/// The right to be the only one, until dropped or the program ends.
pub struct Instance {
    build: String,
    _lock: File,
    socket: UnixListener,
}

/// `build` tells one build of the program from another.
pub fn claim(build: &str) -> Result<Claim, Error> {
    let folder = notes::folder().ok_or_else(|| failed("no home folder"))?;
    let token = std::env::var("XDG_ACTIVATION_TOKEN").ok();
    claim_in(&folder, build, token.as_deref(), PATIENCE)
}

/// Whether one runs, without disturbing it.
pub fn is_running() -> bool {
    let lock = notes::folder().and_then(|folder| File::open(paths(&folder).0).ok());
    lock.is_some_and(|lock| matches!(lock.try_lock(), Err(TryLockError::WouldBlock)))
}

/// Tells the one that runs that there is news. `false` if it did not hear that, usually
/// because none runs. Never starts, calls or ends one.
pub fn tell_running() -> bool {
    notes::folder().is_some_and(|folder| tell(&paths(&folder).1).is_ok())
}

fn failed(reason: impl ToString) -> Error {
    Error::InstanceUnclear {
        reason: reason.to_string(),
    }
}

fn paths(folder: &Path) -> (PathBuf, PathBuf) {
    (folder.join("desktop.lock"), folder.join("desktop.sock"))
}

fn claim_in(
    folder: &Path,
    build: &str,
    token: Option<&str>,
    patience: Duration,
) -> Result<Claim, Error> {
    let (lock_path, socket) = paths(folder);
    notes::create_private(&lock_path).map_err(failed)?;
    let lock = File::open(&lock_path).map_err(failed)?;
    let start = Instant::now();
    loop {
        match lock.try_lock() {
            Ok(()) => {
                return first(build, lock, &socket)
                    .map(Claim::First)
                    .map_err(failed);
            }
            Err(TryLockError::Error(error)) => return Err(failed(error)),
            Err(TryLockError::WouldBlock) => {}
        }
        // It may be starting and not listen yet, or be about to end.
        match call(&socket, build, token, patience) {
            Ok(Answer::Shown) => return Ok(Claim::Called),
            Ok(Answer::Leaving) => {}
            Err(error) if start.elapsed() >= patience => return Err(failed(error)),
            Err(error) => tracing::debug!(%error, "no answer yet"),
        }
        if start.elapsed() >= patience {
            return Err(failed("the other one does not end"));
        }
        thread::sleep(Duration::from_millis(30));
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Answer {
    Shown,
    Leaving,
}

fn first(build: &str, lock: File, socket: &Path) -> io::Result<Instance> {
    // Left over from the one before; as we have the lock, nobody listens there.
    match std::fs::remove_file(socket) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    Ok(Instance {
        build: build.to_owned(),
        _lock: lock,
        socket: UnixListener::bind(socket)?,
    })
}

/// One line each way: the build and the token, then the answer.
fn call(socket: &Path, build: &str, token: Option<&str>, patience: Duration) -> io::Result<Answer> {
    use std::io::{BufRead, BufReader, Write};

    let mut stream = UnixStream::connect(socket)?;
    stream.set_read_timeout(Some(patience))?;
    stream.set_write_timeout(Some(patience))?;
    let request = serde_json::json!({ "build": build, "token": token });
    stream.write_all(format!("{request}\n").as_bytes())?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer)?;
    match answer.trim() {
        "shown" => Ok(Answer::Shown),
        "leaving" => Ok(Answer::Leaving),
        other => Err(io::Error::other(format!("strange answer: {other:?}"))),
    }
}

/// Whoever tells is in a hurry: an agent waits for its hook.
fn tell(socket: &Path) -> io::Result<()> {
    use std::io::Write;

    let mut stream = UnixStream::connect(socket)?;
    stream.set_write_timeout(Some(Duration::from_millis(200)))?;
    stream.write_all(b"{\"news\":true}\n")
}

impl Instance {
    /// Passes on what later starts want, on a thread of its own.
    pub fn listen(self, called: impl Fn(Call) + Send + 'static) {
        thread::spawn(move || {
            for stream in self.socket.incoming() {
                match stream.and_then(|stream| self.answer(stream)) {
                    Ok(call) => called(call),
                    Err(error) => tracing::warn!(%error, "a later start was not understood"),
                }
            }
        });
    }

    fn answer(&self, mut stream: UnixStream) -> io::Result<Call> {
        use std::io::{BufRead, BufReader, Read, Write};

        #[derive(serde::Deserialize)]
        #[serde(untagged)]
        enum Request {
            // Without a build, as it comes from another program and not from a newer Codepick.
            News {
                news: bool,
            },
            Start {
                build: String,
                token: Option<String>,
            },
        }

        // Nobody may keep the others waiting, or fill the memory.
        let limit = Some(Duration::from_secs(1));
        let limits = stream
            .set_read_timeout(limit)
            .and_then(|()| stream.set_write_timeout(limit));
        match limits {
            // macOS says so once the other one has hung up, as those with news do at once.
            // What it wrote is still there, and nothing more can keep us waiting.
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => {}
            limits => limits?,
        }
        let mut line = String::new();
        BufReader::new((&stream).take(4096)).read_line(&mut line)?;
        let (answer, call) = match serde_json::from_str(&line)? {
            // Nobody waits for an answer.
            Request::News { news: true } => return Ok(Call::News),
            Request::News { news: false } => return Err(io::ErrorKind::InvalidData.into()),
            Request::Start { build, token } if build == self.build => {
                let token = token.filter(|token| !token.is_empty());
                ("shown\n", Call::Show { token })
            }
            Request::Start { .. } => ("leaving\n", Call::Leave),
        };
        stream.write_all(answer.as_bytes())?;
        Ok(call)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::panic, reason = "helpers of tests")]
mod tests {
    use super::*;
    use std::sync::mpsc;

    const SOON: Duration = Duration::from_millis(300);

    /// Sockets need short paths, which the usual temporary folder of macOS is not.
    fn folder() -> tempfile::TempDir {
        if cfg!(windows) {
            tempfile::tempdir().unwrap()
        } else {
            tempfile::tempdir_in("/tmp").unwrap()
        }
    }

    fn first(folder: &Path, build: &str) -> Instance {
        match claim_in(folder, build, None, SOON).unwrap() {
            Claim::First(instance) => instance,
            Claim::Called => panic!("nobody else runs"),
        }
    }

    #[test]
    fn a_later_start_calls_the_first() {
        let folder = folder();
        let (sender, calls) = mpsc::channel();
        first(folder.path(), "1").listen(move |call| sender.send(call).unwrap());
        for token in [None, Some("focus")] {
            let claim = claim_in(folder.path(), "1", token, SOON).unwrap();
            assert!(matches!(claim, Claim::Called));
            let token = token.map(str::to_owned);
            assert_eq!(calls.recv().unwrap(), Call::Show { token });
        }
    }

    #[test]
    fn a_new_build_takes_over_once_the_old_one_has_ended() {
        let folder = folder();
        let old = first(folder.path(), "1");
        let ending = thread::spawn(move || {
            let (stream, _) = old.socket.accept().unwrap();
            assert_eq!(old.answer(stream).unwrap(), Call::Leave);
            // Dropped here, as when the program ends.
        });
        first(folder.path(), "2");
        ending.join().unwrap();
    }

    #[test]
    fn what_a_crash_left_behind_is_no_obstacle() {
        let folder = folder();
        drop(first(folder.path(), "1"));
        assert!(paths(folder.path()).1.exists());
        first(folder.path(), "1");
    }

    #[test]
    fn one_that_does_not_answer_is_reported() {
        let folder = folder();
        let _hangs = first(folder.path(), "1");
        let error = claim_in(folder.path(), "1", None, SOON).err().unwrap();
        assert_eq!(error.code(), "instance_unclear");
    }

    #[test]
    fn news_neither_shows_nor_ends_it() {
        let folder = folder();
        let socket = paths(folder.path()).1;
        assert!(tell(&socket).is_err());
        let (sender, calls) = mpsc::channel();
        first(folder.path(), "1").listen(move |call| sender.send(call).unwrap());
        tell(&socket).unwrap();
        assert_eq!(calls.recv().unwrap(), Call::News);
    }

    #[test]
    fn nonsense_does_not_stop_it_from_listening() {
        use std::io::Write;
        let folder = folder();
        let (sender, calls) = mpsc::channel();
        first(folder.path(), "1").listen(move |call| sender.send(call).unwrap());
        let socket = paths(folder.path()).1;
        let mut stream = UnixStream::connect(socket).unwrap();
        stream.write_all(b"GET / HTTP/1.1\n").unwrap();
        claim_in(folder.path(), "1", None, SOON).unwrap();
        assert_eq!(calls.recv().unwrap(), Call::Show { token: None });
    }
}
