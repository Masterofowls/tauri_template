//! Looks for a newer version and installs it when the user agrees.

use std::sync::Mutex;
use std::time::Duration;

use serde::Serialize;
use tauri::ipc::Channel;
use tauri::utils::platform::bundle_type;
use tauri::{AppHandle, Emitter as _, Manager as _, Url};
use tauri_plugin_updater::{Update, UpdaterExt as _};

use crate::backend::Backend;
use crate::config::Config;
use crate::locale::Language;
use crate::notifications::{self, Notification};
use crate::settings::{Channel as Versions, Settings};
use crate::taskbar::{self, ProgressKind};
use crate::window;

pub const EVENT: &str = "update-available";
const FIRST_CHECK: Duration = Duration::from_secs(10);
const NEXT_CHECK: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
pub struct Pending(Mutex<Option<Update>>);

#[derive(Clone, Serialize)]
pub struct NewVersion {
    version: String,
    notes: Option<String>,
}

/// A copy that was not installed has nothing that could replace it.
pub fn is_available(app: &AppHandle) -> bool {
    app.config().plugins.0.contains_key("updater") && bundle_type().is_some()
}

pub async fn check(app: &AppHandle) -> tauri_plugin_updater::Result<Option<NewVersion>> {
    let handle = app.clone();
    let mut builder = app.updater_builder();
    let beta = app.state::<Config>().updates.beta_endpoint.clone();
    if !beta.is_empty()
        && Settings::load(app).channel == Versions::Beta
        && let Ok(address) = Url::parse(&beta)
    {
        builder = builder.endpoints(vec![address])?;
    }
    let update = builder
        // On Windows the process ends without the usual exit event, and the
        // installer cannot replace the files of a backend that still runs.
        .on_before_exit(move || {
            handle.state::<Backend>().stop();
            handle.cleanup_before_exit();
        })
        .build()?
        .check()
        .await?;
    let version = update.as_ref().map(|update| NewVersion {
        version: update.version.clone(),
        notes: update.body.clone(),
    });
    *app.state::<Pending>().0.lock().unwrap() = update;
    Ok(version)
}

/// Reports the progress in percent. The app starts again by itself afterwards.
pub async fn install(app: &AppHandle, progress: &Channel<u8>) -> anyhow::Result<()> {
    let update = app.state::<Pending>().0.lock().unwrap().clone();
    let update = update.ok_or_else(|| anyhow::anyhow!("no update was found"))?;
    let (mut received, mut reported) = (0, 0);
    let on_chunk = |chunk: usize, total: Option<u64>| {
        received += chunk as u64;
        let percent = percent(received, total);
        if percent > reported {
            reported = percent;
            let _ = progress.send(percent);
            taskbar::set_progress(app, Some(percent), ProgressKind::Normal);
        }
    };
    let result = update.download_and_install(on_chunk, || {}).await;
    taskbar::set_progress(app, None, ProgressKind::Normal);
    result?;
    // Windows does not get here: its installer has already closed the app.
    app.request_restart();
    Ok(())
}

pub fn check_regularly(app: &AppHandle) {
    if !is_available(app) {
        return;
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let mut announced = None;
        let mut pause = FIRST_CHECK;
        loop {
            tokio::time::sleep(pause).await;
            pause = NEXT_CHECK;
            let settings = Settings::load(&app).complete(&app);
            if settings.check_updates != Some(true) {
                continue;
            }
            match check(&app).await {
                Ok(Some(new)) if announced.as_ref() != Some(&new.version) => {
                    announced = Some(new.version.clone());
                    announce(&app, new, Language::resolve(settings.language));
                }
                Ok(_) => {}
                Err(error) => log::warn!("update check: {error}"),
            }
        }
    });
}

fn announce(app: &AppHandle, new: NewVersion, language: Language) {
    if !window::is_visible(app) {
        let title = language
            .text("update.available")
            .replace("{version}", &new.version);
        let notification = Notification {
            title,
            body: language.text("update.open").into(),
            ..Notification::default()
        };
        notifications::show(app, &notification);
    }
    let _ = app.emit(EVENT, new);
}

fn percent(received: u64, total: Option<u64>) -> u8 {
    match total {
        Some(total) if total > 0 => (received.saturating_mul(100) / total).min(100) as u8,
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::percent;

    #[test]
    fn progress_stays_between_0_and_100() {
        assert_eq!(percent(0, Some(200)), 0);
        assert_eq!(percent(50, Some(200)), 25);
        assert_eq!(percent(300, Some(200)), 100);
        assert_eq!(percent(300, Some(0)), 0);
        assert_eq!(percent(300, None), 0);
    }
}
