//! Processes beside the main one, such as a queue: `[backend.workers]`.

use std::io;
use std::path::{Path, PathBuf};
use std::time::Instant;

use super::process::Process;
use super::supervisor::{Failure, FailureCode, next_pause, not_started};
use crate::config::LaunchConfig;

/// Stops them all when dropped.
pub struct Workers(Vec<Worker>);

struct Worker {
    name: String,
    launch: LaunchConfig,
    base: PathBuf,
    crashes: Vec<Instant>,
    state: State,
}

enum State {
    Waiting(Instant),
    Running(Process),
    /// It ended without an error, so its work is done.
    Finished,
}

impl Workers {
    pub fn new(list: Vec<(String, LaunchConfig, PathBuf)>) -> Self {
        let create = |(name, launch, base)| Worker {
            name,
            launch,
            base,
            crashes: Vec::new(),
            state: State::Waiting(Instant::now()),
        };
        Self(list.into_iter().map(create).collect())
    }

    /// Starts what has to run now. A worker that keeps crashing is a failure of
    /// the whole backend.
    pub fn keep_running(
        &mut self,
        start: &impl Fn(&str, &LaunchConfig, &Path) -> io::Result<Process>,
    ) -> Result<(), Failure> {
        for worker in &mut self.0 {
            worker.keep_running(start)?;
        }
        Ok(())
    }
}

impl Worker {
    fn keep_running(
        &mut self,
        start: &impl Fn(&str, &LaunchConfig, &Path) -> io::Result<Process>,
    ) -> Result<(), Failure> {
        let name = &self.name;
        match &mut self.state {
            State::Waiting(moment) if *moment <= Instant::now() => {
                let process = start(name, &self.launch, &self.base)
                    .map_err(|error| not_started(format!("{name}: {error}")))?;
                self.state = State::Running(process);
            }
            State::Running(process) => match process.exited() {
                Some(status) if status.success() => {
                    log::info!("{name} has finished");
                    self.state = State::Finished;
                }
                Some(status) => {
                    let Some(pause) = next_pause(&mut self.crashes) else {
                        return Err(Failure {
                            code: FailureCode::Exited,
                            detail: format!("{name}: {status}"),
                        });
                    };
                    log::warn!("{name}: {status}, starting again in {pause:?}");
                    self.state = State::Waiting(Instant::now() + pause);
                }
                None => {}
            },
            State::Waiting(_) | State::Finished => {}
        }
        Ok(())
    }
}
