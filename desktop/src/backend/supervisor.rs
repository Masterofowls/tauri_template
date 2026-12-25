//! A thread that starts the backend, waits until it answers, watches it, and
//! starts it again after a crash.

use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use reqwest::Method;
use serde::Serialize;
use tauri::async_runtime;

use super::http::{Connection, Event, Http};
use super::process::{HOST, Launch, Process};
use super::workers::Workers;
use crate::config::{BackendConfig, BackendMode, LaunchConfig};
use crate::notifications::Notification;

const POLL: Duration = Duration::from_millis(100);
const WATCH: Duration = Duration::from_millis(500);
const RECONNECT: Duration = Duration::from_secs(3);
const SHUTDOWN: Duration = Duration::from_secs(5);
/// Pauses before the new starts. When they run out within `CRASH_WINDOW`, the
/// backend stays stopped: something is wrong with it, not with the moment.
const RESTART_PAUSES: [Duration; 3] = [
    Duration::from_millis(500),
    Duration::from_secs(2),
    Duration::from_secs(5),
];
const CRASH_WINDOW: Duration = Duration::from_secs(120);

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "state", rename_all = "camelCase")]
pub enum Status {
    /// `mode = "none"` in `app.toml`.
    Off,
    Starting,
    Ready,
    Restarting(Failure),
    Failed(Failure),
}

/// The page translates `code` and shows `detail` as it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Failure {
    pub code: FailureCode,
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureCode {
    NotStarted,
    Exited,
    Timeout,
}

pub enum Update {
    Status(Status, Option<Connection>),
    Notification(Notification),
    Badge(u32),
}

pub struct Paths {
    pub resources: PathBuf,
    pub data: PathBuf,
    pub logs: PathBuf,
    pub origins: String,
}

type Listener = Arc<dyn Fn(Update) + Send + Sync>;

/// Stops the backend when dropped.
pub struct Supervisor {
    stop: Option<mpsc::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Supervisor {
    pub fn start(
        config: BackendConfig,
        paths: Paths,
        listener: impl Fn(Update) + Send + Sync + 'static,
    ) -> Self {
        let (stop, stopped) = mpsc::channel();
        let run = Run {
            config,
            paths,
            listener: Arc::new(listener),
            stopped,
        };
        Self {
            stop: Some(stop),
            thread: Some(thread::spawn(move || run.supervise())),
        }
    }
}

impl Drop for Supervisor {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Run {
    config: BackendConfig,
    paths: Paths,
    listener: Listener,
    stopped: mpsc::Receiver<()>,
}

/// `Ok` means that the app asked to stop.
type Outcome = Result<(), Failure>;

impl Run {
    fn supervise(&self) {
        self.report(Status::Starting, None);
        let result = match self.config.mode {
            BackendMode::None => Ok(()),
            BackendMode::Remote => self.watch_remote(),
            BackendMode::Process => self.keep_running(),
        };
        if let Err(failure) = result {
            log::error!("backend: {failure:?}");
            self.report(Status::Failed(failure), None);
        }
    }

    fn report(&self, status: Status, connection: Option<Connection>) {
        (self.listener)(Update::Status(status, connection));
    }

    fn watch_remote(&self) -> Outcome {
        let token = std::env::var("APP_TOKEN").unwrap_or_default();
        let http = Http::new(&self.config.url, &token).map_err(not_started)?;
        if self.wait_until_healthy(&http, None)? {
            let _events = self.ready(&http);
            // Without a message this blocks until the app asks to stop.
            let _ = self.stopped.recv();
        }
        Ok(())
    }

    fn keep_running(&self) -> Outcome {
        let (launch, base) = self
            .config
            .launch(&self.paths.resources)
            .map_err(not_started)?;
        let mut crashes: Vec<Instant> = Vec::new();
        loop {
            let Err(failure) = self.run_once(&launch, &base) else {
                return Ok(());
            };
            let pause = next_pause(&mut crashes);
            let (FailureCode::Exited, Some(pause)) = (failure.code, pause) else {
                return Err(failure);
            };
            log::warn!("backend: {failure:?}, starting again in {pause:?}");
            self.report(Status::Restarting(failure), None);
            if self.stop_requested(pause) {
                return Ok(());
            }
        }
    }

    fn run_once(&self, launch: &LaunchConfig, base: &Path) -> Outcome {
        let port = free_port().map_err(not_started)?;
        let token = random_token().map_err(not_started)?;
        let start = |name: &str, config: &LaunchConfig, base: &Path| {
            Process::start(&Launch {
                config,
                base,
                port,
                token: &token,
                origins: &self.paths.origins,
                data: &self.paths.data,
                log: &self.paths.logs.join(format!("{name}.log")),
            })
        };
        let mut process = start("backend", launch, base).map_err(not_started)?;
        let http = Http::new(&format!("http://{HOST}:{port}"), &token).map_err(not_started)?;
        if !self.wait_until_healthy(&http, Some(&mut process))? {
            return Ok(());
        }
        let workers = self.config.launch_workers(&self.paths.resources);
        let mut workers = Workers::new(workers.map_err(not_started)?);
        let _events = self.ready(&http);
        loop {
            check_running(&mut process)?;
            workers.keep_running(&start)?;
            if self.stop_requested(WATCH) {
                break;
            }
        }
        // They may still need the main process while they finish.
        drop(workers);
        let path = &self.config.shutdown;
        if !path.is_empty() && async_runtime::block_on(http.succeeds(Method::POST, path)) {
            process.wait(SHUTDOWN);
        }
        Ok(())
    }

    /// `false` means that the app asked to stop first.
    fn wait_until_healthy(
        &self,
        http: &Http,
        mut process: Option<&mut Process>,
    ) -> Result<bool, Failure> {
        let limit = Duration::from_secs(self.config.start_timeout_seconds);
        let deadline = Instant::now() + limit;
        while !async_runtime::block_on(http.succeeds(Method::GET, &self.config.health)) {
            if let Some(process) = process.as_mut() {
                check_running(process)?;
            }
            if Instant::now() > deadline {
                return Err(Failure {
                    code: FailureCode::Timeout,
                    detail: limit.as_secs().to_string(),
                });
            }
            if self.stop_requested(POLL) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn ready(&self, http: &Http) -> EventTask {
        log::info!("backend answers at {}", http.connection.url);
        self.report(Status::Ready, Some(http.connection.clone()));
        if self.config.events.is_empty() {
            return EventTask(None);
        }
        let (http, path) = (http.clone(), self.config.events.clone());
        let listener = Arc::clone(&self.listener);
        EventTask(Some(async_runtime::spawn(async move {
            loop {
                let report = |event| {
                    listener(match event {
                        Event::Notification(notification) => Update::Notification(notification),
                        Event::Badge(count) => Update::Badge(count),
                    });
                };
                if let Err(error) = http.listen(&path, report).await {
                    log::debug!("events: {error}");
                }
                tokio::time::sleep(RECONNECT).await;
            }
        })))
    }

    fn stop_requested(&self, wait: Duration) -> bool {
        !matches!(
            self.stopped.recv_timeout(wait),
            Err(RecvTimeoutError::Timeout)
        )
    }
}

/// Ends the event stream together with the backend it belongs to.
struct EventTask(Option<async_runtime::JoinHandle<()>>);

impl Drop for EventTask {
    fn drop(&mut self) {
        if let Some(task) = &self.0 {
            task.abort();
        }
    }
}

/// How long to wait before the next start, or `None` when it is time to give up.
pub(super) fn next_pause(crashes: &mut Vec<Instant>) -> Option<Duration> {
    crashes.retain(|moment| moment.elapsed() < CRASH_WINDOW);
    let pause = RESTART_PAUSES.get(crashes.len()).copied();
    crashes.push(Instant::now());
    pause
}

pub(super) fn not_started(error: impl std::fmt::Display) -> Failure {
    Failure {
        code: FailureCode::NotStarted,
        detail: format!("{error:#}"),
    }
}

fn check_running(process: &mut Process) -> Outcome {
    match process.exited() {
        Some(status) => Err(Failure {
            code: FailureCode::Exited,
            detail: status.to_string(),
        }),
        None => Ok(()),
    }
}

fn free_port() -> std::io::Result<u16> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    Ok(listener.local_addr()?.port())
}

fn random_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| std::io::Error::other(error.to_string()))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

#[cfg(test)]
mod tests;
