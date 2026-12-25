//! Tauri plugins. The optional ones are cargo features, switched on by the
//! list `features` in `app.toml`.

use std::path::Path;

use tauri::{AppHandle, Builder, Emitter as _, Manager as _, Wry};
use tauri_plugin_log::{RotationStrategy, Target, TargetKind};
use tauri_plugin_window_state::StateFlags;

use crate::commands::Opened;
use crate::config::Config;
use crate::{actions, window};

pub const OPENED_EVENT: &str = "opened";
const MAX_LOG_BYTES: u128 = 1024 * 1024;

pub fn register(mut builder: Builder<Wry>) -> Builder<Wry> {
    // Must stay the first one: a second copy ends here and does nothing else.
    builder = builder.plugin(tauri_plugin_single_instance::init(|app, args, folder| {
        let args: Vec<_> = args.into_iter().skip(1).collect();
        remember_opened(app, &args, Path::new(&folder));
        actions::from_args(app, &args);
        window::open_later(app);
    }));
    let level = if cfg!(debug_assertions) {
        log::LevelFilter::Debug
    } else {
        log::LevelFilter::Info
    };
    builder = builder
        .plugin(
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Warn)
                .level_for("desktop_lib", level)
                .rotation_strategy(RotationStrategy::KeepOne)
                .max_file_size(MAX_LOG_BYTES)
                .clear_targets()
                .target(Target::new(TargetKind::Stdout))
                .target(Target::new(TargetKind::LogDir {
                    file_name: Some("app".into()),
                }))
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_store::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::new()
                // The app itself decides when a window appears.
                .with_state_flags(StateFlags::all() - StateFlags::VISIBLE - StateFlags::DECORATIONS)
                .build(),
        );

    #[cfg(feature = "autostart")]
    {
        builder = builder.plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(crate::HIDDEN)
                .build(),
        );
    }
    #[cfg(feature = "clipboard")]
    {
        builder = builder.plugin(tauri_plugin_clipboard_manager::init());
    }
    #[cfg(feature = "deep-link")]
    {
        builder = builder.plugin(tauri_plugin_deep_link::init());
    }
    #[cfg(feature = "dialog")]
    {
        builder = builder.plugin(tauri_plugin_dialog::init());
    }
    #[cfg(feature = "fs")]
    {
        builder = builder.plugin(tauri_plugin_fs::init());
    }
    #[cfg(feature = "global-shortcut")]
    {
        builder = builder.plugin(tauri_plugin_global_shortcut::Builder::new().build());
    }
    #[cfg(feature = "http")]
    {
        builder = builder.plugin(tauri_plugin_http::init());
    }
    #[cfg(feature = "network")]
    {
        builder = builder.plugin(tauri_plugin_network::init());
    }
    #[cfg(feature = "notification")]
    {
        builder = builder.plugin(tauri_plugin_notification::init());
    }
    #[cfg(feature = "os")]
    {
        builder = builder.plugin(tauri_plugin_os::init());
    }
    #[cfg(feature = "process")]
    {
        builder = builder.plugin(tauri_plugin_process::init());
    }
    #[cfg(feature = "shell")]
    {
        builder = builder.plugin(tauri_plugin_shell::init());
    }
    #[cfg(feature = "sql")]
    {
        builder = builder.plugin(tauri_plugin_sql::Builder::new().build());
    }
    #[cfg(feature = "upload")]
    {
        builder = builder.plugin(tauri_plugin_upload::init());
    }
    #[cfg(feature = "websocket")]
    {
        builder = builder.plugin(tauri_plugin_websocket::init());
    }
    builder
}

/// Plugins that need a folder, a setting, or a complete configuration.
#[cfg_attr(
    not(any(feature = "cli", feature = "stronghold", feature = "updater")),
    expect(unused_variables)
)]
pub fn register_late(app: &AppHandle) -> anyhow::Result<()> {
    #[cfg(feature = "cli")]
    if app.config().plugins.0.contains_key("cli") {
        app.plugin(tauri_plugin_cli::init())?;
    }
    #[cfg(feature = "stronghold")]
    {
        let folder = app.path().app_local_data_dir()?;
        std::fs::create_dir_all(&folder)?;
        let salt = folder.join("salt.txt");
        app.plugin(tauri_plugin_stronghold::Builder::with_argon2(&salt).build())?;
    }
    #[cfg(feature = "updater")]
    if app.config().plugins.0.contains_key("updater") {
        app.plugin(tauri_plugin_updater::Builder::new().build())?;
    }
    Ok(())
}

pub fn remember_opened(app: &AppHandle, args: &[String], folder: &Path) {
    let schemes = &app.state::<Config>().integration.url_schemes;
    let found = opened(args, folder, schemes);
    if !found.is_empty() {
        let scopes = app.state::<tauri::scope::Scopes>();
        for file in found.iter().filter(|item| Path::new(item).is_absolute()) {
            let _ = scopes.allow_file(file);
        }
        app.state::<Opened>().0.lock().unwrap().extend(found);
        let _ = app.emit(OPENED_EVENT, ());
    }
}

/// Existing files and links with a scheme of this app. Anybody can start the
/// program with any arguments, so the page still has to check what it got.
fn opened(args: &[String], folder: &Path, schemes: &[String]) -> Vec<String> {
    args.iter()
        .filter(|arg| !arg.starts_with('-'))
        .filter_map(|arg| {
            let is_link = schemes.iter().any(|scheme| {
                arg.strip_prefix(scheme.as_str())
                    .is_some_and(|rest| rest.starts_with("://"))
            });
            if is_link {
                return Some(arg.clone());
            }
            let file = folder.join(arg);
            file.is_file().then(|| file.display().to_string())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_and_own_links_are_opened() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("a.txt");
        std::fs::write(&file, "").unwrap();
        let args = [
            "--hidden",
            "a.txt",
            "missing.txt",
            "my-app://open/1",
            "my-apps://x",
            "https://example.com",
        ]
        .map(String::from);
        assert_eq!(
            opened(&args, folder.path(), &["my-app".into()]),
            [file.display().to_string(), "my-app://open/1".into()]
        );
    }
}
