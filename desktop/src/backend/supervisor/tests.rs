use std::collections::BTreeMap;
use std::io::{Read as _, Write as _};
use std::sync::mpsc::{Receiver, channel};

use tempfile::TempDir;

use super::*;
use crate::config::WorkerConfig;

const FAKE: &str = "backend::supervisor::tests::fake_backend";
const PATIENCE: Duration = Duration::from_secs(30);

/// Not a test: the tests start this same binary again as their backend.
#[test]
#[ignore = "runs as the backend of the other tests"]
fn fake_backend() {
    let Ok(port) = std::env::var("APP_PORT") else {
        return;
    };
    let token = std::env::var("APP_TOKEN").unwrap();
    let server = TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    for stream in server.incoming() {
        let mut stream = stream.unwrap();
        let mut request = [0u8; 4096];
        let length = stream.read(&mut request).unwrap_or(0);
        let request = String::from_utf8_lossy(&request[..length]).to_lowercase();
        let (status, body) = if !request.contains(&format!("bearer {token}")) {
            ("401 Unauthorized", "")
        } else if request.starts_with("get /events") {
            (
                "200 OK",
                "event: notification\ndata: {\"title\":\"hello\"}\n\n",
            )
        } else if request.starts_with("post /exit") {
            std::process::exit(3);
        } else {
            ("200 OK", "{}")
        };
        let _ = write!(
            stream,
            "HTTP/1.1 {status}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
            body.len()
        );
    }
}

const FAKE_WORKER: &str = "backend::supervisor::tests::fake_worker";

/// Not a test either: shows that it works by writing the same file again.
#[test]
#[ignore = "runs as a worker of the other tests"]
fn fake_worker() {
    let (Ok(folder), Ok(port)) = (std::env::var("APP_DATA_DIR"), std::env::var("APP_PORT")) else {
        return;
    };
    loop {
        std::fs::write(Path::new(&folder).join("beat"), &port).unwrap();
        thread::sleep(POLL);
    }
}

fn config(mode: BackendMode) -> BackendConfig {
    BackendConfig {
        mode,
        url: String::new(),
        health: "/health".into(),
        events: String::new(),
        shutdown: String::new(),
        actions: String::new(),
        start_timeout_seconds: 20,
        dev: Some(LaunchConfig {
            dir: ".".into(),
            program: std::env::current_exe().unwrap().display().to_string(),
            args: ["--exact", FAKE, "--ignored", "--nocapture"]
                .map(String::from)
                .into(),
            ..LaunchConfig::default()
        }),
        release: None,
        workers: BTreeMap::new(),
    }
}

/// The test binary again, but it ends at once.
fn worker(args: &[&str]) -> WorkerConfig {
    let dev = config(BackendMode::Process).dev.map(|dev| LaunchConfig {
        args: args.iter().map(ToString::to_string).collect(),
        ..dev
    });
    WorkerConfig { dev, release: None }
}

fn start(config: BackendConfig) -> (Supervisor, Receiver<Update>, TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let paths = Paths {
        resources: folder.path().into(),
        data: folder.path().into(),
        logs: folder.path().into(),
        origins: "tauri://localhost".into(),
    };
    let (sender, receiver) = channel();
    let supervisor = Supervisor::start(config, paths, move |update| {
        let _ = sender.send(update);
    });
    (supervisor, receiver, folder)
}

fn next_status(updates: &Receiver<Update>) -> (Status, Option<Connection>) {
    loop {
        if let Update::Status(status, connection) = updates.recv_timeout(PATIENCE).unwrap() {
            return (status, connection);
        }
    }
}

fn wait_ready(updates: &Receiver<Update>) -> Http {
    loop {
        match next_status(updates) {
            (Status::Ready, Some(connection)) => {
                return Http::new(&connection.url, &connection.token).unwrap();
            }
            (Status::Failed(failure), _) => panic!("{failure:?}"),
            _ => {}
        }
    }
}

fn healthy(http: &Http) -> bool {
    async_runtime::block_on(http.succeeds(Method::GET, "/health"))
}

#[test]
fn starts_the_process_receives_notifications_and_stops_it() {
    let mut config = config(BackendMode::Process);
    config.events = "/events".into();
    let (supervisor, updates, _folder) = start(config);
    let http = wait_ready(&updates);
    assert!(healthy(&http));
    let stranger = Http::new(&http.connection.url, "guess").unwrap();
    assert!(!healthy(&stranger));
    let Update::Notification(notification) = updates.recv_timeout(PATIENCE).unwrap() else {
        panic!("no notification");
    };
    assert_eq!(notification.title, "hello");

    drop(supervisor);
    assert!(!healthy(&http), "the process outlived the app");
}

#[test]
fn a_crashed_backend_starts_again_with_a_new_token() {
    let (_supervisor, updates, _folder) = start(config(BackendMode::Process));
    let first = wait_ready(&updates);
    async_runtime::block_on(first.succeeds(Method::POST, "/exit"));
    let (status, connection) = next_status(&updates);
    assert!(
        matches!(&status, Status::Restarting(failure)
            if failure.code == FailureCode::Exited && failure.detail.contains('3')),
        "{status:?}"
    );
    assert_eq!(connection, None);
    let second = wait_ready(&updates);
    assert_ne!(first.connection.token, second.connection.token);
}

#[test]
fn a_backend_that_always_crashes_is_given_up() {
    let mut config = config(BackendMode::Process);
    // The test binary ends at once when no test has this name.
    config.dev.as_mut().unwrap().args = vec!["no-such-test".into(), "--exact".into()];
    let (_supervisor, updates, _folder) = start(config);
    let mut restarts = 0;
    let failure = loop {
        match next_status(&updates).0 {
            Status::Restarting(_) => restarts += 1,
            Status::Failed(failure) => break failure,
            _ => {}
        }
    };
    assert_eq!(restarts, RESTART_PAUSES.len());
    assert_eq!(failure.code, FailureCode::Exited);
}

#[test]
fn workers_run_beside_the_backend_and_end_with_it() {
    let mut config = config(BackendMode::Process);
    config.workers = BTreeMap::from([
        ("once".into(), worker(&["no-such-test", "--exact"])),
        (
            "jobs".into(),
            worker(&["--exact", FAKE_WORKER, "--ignored", "--nocapture"]),
        ),
    ]);
    let (supervisor, updates, folder) = start(config);
    let http = wait_ready(&updates);
    let port = http.connection.url.rsplit(':').next().unwrap().to_owned();
    let beat = folder.path().join("beat");
    let deadline = Instant::now() + PATIENCE;
    while std::fs::read_to_string(&beat).unwrap_or_default() != port {
        assert!(Instant::now() < deadline, "the worker did not start");
        thread::sleep(POLL);
    }
    assert!(folder.path().join("jobs.log").exists());
    assert!(healthy(&http), "a finished worker is not a crash");

    drop(supervisor);
    std::fs::remove_file(&beat).unwrap();
    thread::sleep(POLL * 5);
    assert!(!beat.exists(), "the worker outlived the app");
}

#[test]
fn a_worker_that_always_crashes_stops_the_backend() {
    let mut config = config(BackendMode::Process);
    config.workers = BTreeMap::from([("jobs".into(), worker(&["--no-such-option"]))]);
    let (_supervisor, updates, _folder) = start(config);
    wait_ready(&updates);
    let (Status::Restarting(failure), _) = next_status(&updates) else {
        panic!("the crash was not noticed");
    };
    assert!(failure.detail.starts_with("jobs: "), "{failure:?}");
}

#[test]
fn a_missing_program_is_reported() {
    let mut config = config(BackendMode::Process);
    config.dev.as_mut().unwrap().program = "no-such-program".into();
    let (_supervisor, updates, _folder) = start(config);
    next_status(&updates);
    let (Status::Failed(failure), _) = next_status(&updates) else {
        panic!("started");
    };
    assert_eq!(failure.code, FailureCode::NotStarted);
    assert!(failure.detail.contains("no-such-program"), "{failure:?}");
}

#[test]
fn an_unreachable_server_times_out() {
    let mut config = config(BackendMode::Remote);
    config.url = "http://127.0.0.1:1".into();
    config.start_timeout_seconds = 0;
    let (_supervisor, updates, _folder) = start(config);
    next_status(&updates);
    assert!(matches!(
        next_status(&updates).0,
        Status::Failed(Failure {
            code: FailureCode::Timeout,
            ..
        })
    ));
}

#[test]
fn stopping_does_not_wait_for_the_start_timeout() {
    let mut config = config(BackendMode::Remote);
    config.url = "http://127.0.0.1:1".into();
    config.start_timeout_seconds = 600;
    let (supervisor, _updates, _folder) = start(config);
    let started = Instant::now();
    drop(supervisor);
    assert!(started.elapsed() < Duration::from_secs(10));
}
