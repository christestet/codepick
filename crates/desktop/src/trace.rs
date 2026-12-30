//! Following one thing the user did from the key press to the last Git call.
//!
//! Every action that reaches outside the window is an [`Operation`] with a number. All log
//! lines below it carry that number, also from background threads, and a failure shown in
//! the window names it. So `#7` on a screenshot leads to `"op":7` in the log.

use std::fmt::Display;
use std::future::Future;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use codepick_core::Error;
use tracing::{Instrument, Span, field, info, info_span, warn};

#[derive(Clone, Debug)]
pub struct Operation {
    number: u64,
    span: Span,
    start: Instant,
}

/// An error together with the operation it happened in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub error: Error,
    pub operation: u64,
}

impl Operation {
    pub fn start(action: &'static str) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let span = info_span!("operation", op = number, action, path = field::Empty);
        span.in_scope(|| info!("started"));
        Self {
            number,
            span,
            start: Instant::now(),
        }
    }

    /// What it is about.
    pub fn on(self, path: impl Display) -> Self {
        self.span.record("path", field::display(path));
        self
    }

    /// Runs `work` as part of this operation, on whatever thread.
    pub fn run<T>(&self, work: impl FnOnce() -> T) -> T {
        self.span.in_scope(work)
    }

    /// The same for a future.
    pub fn follow<F: Future>(&self, future: F) -> impl Future<Output = F::Output> + use<F> {
        future.instrument(self.span.clone())
    }

    /// Logs a failure that does not end the operation.
    pub fn failed(&self, error: Error) -> Failure {
        self.run(|| warn!(code = error.code(), %error, "failed"));
        Failure {
            error,
            operation: self.number,
        }
    }

    /// The same for one project among many.
    pub fn failed_on(&self, project: &Path, error: Error) -> Failure {
        let project = project.display();
        let span = self.run(|| info_span!("project", %project));
        span.in_scope(|| warn!(code = error.code(), %error, "failed"));
        Failure {
            error,
            operation: self.number,
        }
    }

    /// Logs how it ended.
    pub fn finish<T>(self, result: Result<T, Error>) -> Result<T, Failure> {
        let result = result.map_err(|error| self.failed(error));
        let ms = self.start.elapsed().as_millis() as u64;
        self.run(|| info!(ms, ok = result.is_ok(), "finished"));
        result
    }
}
