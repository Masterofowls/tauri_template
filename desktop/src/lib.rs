//! The desktop part: windows, tray, settings, updates, and the backend process.
//! It is the same for every product, the differences are in `app.toml`.

mod actions;
mod appearance;
mod backend;
mod commands;
mod config;
mod files;
mod locale;
mod menus;
mod notifications;
mod plugins;
mod settings;
#[cfg(feature = "global-shortcut")]
mod shortcut;
mod state;
mod taskbar;
#[cfg(feature = "tray")]
mod tray;
#[cfg(feature = "updater")]
mod updates;
mod webview;
mod window;

use tauri::{AppHandle, Manager as _, RunEvent, WindowEvent};

use backend::Backend;
use commands::Opened;
use config::{Config, InTray};
use settings::Settings;

/// Starts the program without its window, for example together with the system.
const HIDDEN: &str = "--hidden";

pub fn run() {
    if let Err(error) = try_run() {
        show_failure(&format!("{error:#}"));
        std::process::exit(1);
    }
}

fn try_run() -> anyhow::Result<()> {
    let config = Config::load()?;
    taskbar::name_process(&config.app.id);
    let builder = tauri::Builder::default();
    #[cfg(feature = "localhost")]
    let (builder, localhost) = {
        let port = std::net::TcpListener::bind(("127.0.0.1", 0))?
            .local_addr()?
            .port();
        let plugin = tauri_plugin_localhost::Builder::new(port).build();
        (builder.plugin(plugin), window::Localhost(Some(port)))
    };
    #[cfg(not(feature = "localhost"))]
    let localhost = window::Localhost(None);

    #[cfg_attr(not(feature = "updater"), expect(unused_mut))]
    let mut builder = plugins::register(builder)
        .manage(config)
        .manage(localhost)
        .manage(Backend::default())
        .manage(Opened::default())
        .manage(actions::Waiting::default())
        .manage(menus::Open::default())
        .manage(taskbar::Counter::default())
        .manage(state::LastAccent::default())
        .manage(webview::Browser::default())
        .manage(window::LastPage::default())
        .manage(window::Shown::default());
    #[cfg(feature = "global-shortcut")]
    {
        builder = builder.manage(shortcut::Registered::default());
    }
    #[cfg(feature = "updater")]
    {
        builder = builder.manage(updates::Pending::default());
    }
    let app = builder
        .invoke_handler(tauri::generate_handler![
            commands::desktop_state,
            commands::backend_connection,
            commands::restart_backend,
            commands::open_log_folder,
            commands::save_settings,
            commands::set_autostart,
            commands::open_window,
            commands::open_external,
            commands::show_edit_menu,
            commands::take_opened,
            commands::notify,
            commands::take_actions,
            commands::set_badge,
            commands::set_progress,
            commands::show_menu,
            commands::drag_files,
            commands::check_update,
            commands::install_update,
        ])
        .on_menu_event(|app, event| menus::chosen(app, event.id().as_ref()))
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => window::close_requested(window, api),
            WindowEvent::Focused(true) | WindowEvent::ThemeChanged(_) => {
                state::check_accent(window.app_handle());
            }
            WindowEvent::Destroyed if window.app_handle().webview_windows().is_empty() => {
                webview::finish_later(window.app_handle());
            }
            _ => {}
        })
        .setup(|app| Ok(set_up(app.handle())?))
        .build(tauri::generate_context!())?;
    app.run(|app, event| match event {
        // The last window is closed, but the program stays in the tray.
        RunEvent::ExitRequested {
            code: None, api, ..
        } if window::stays_in_tray(app) => {
            api.prevent_exit();
        }
        RunEvent::Exit => {
            app.state::<Backend>().stop();
            webview::finish(app);
        }
        _ => {}
    });
    Ok(())
}

fn set_up(app: &AppHandle) -> anyhow::Result<()> {
    plugins::register_late(app)?;
    let settings = Settings::load(app);
    let args: Vec<_> = std::env::args().skip(1).collect();
    let hidden = args.iter().any(|arg| arg == HIDDEN) && window::has_tray();
    let folder = std::env::current_dir().unwrap_or_default();
    plugins::remember_opened(app, &args, &folder);
    notifications::listen(app);

    #[cfg(feature = "tray")]
    if window::has_tray() {
        tray::create(app, locale::Language::resolve(settings.language))?;
    }
    backend::start(app)?;
    apply_settings(app, &settings);
    // Such a window is created when the user opens it from the tray.
    let starts_empty = hidden && app.state::<Config>().window.in_tray == InTray::Unload;
    if !starts_empty {
        window::create_main(app, !hidden)?;
    }
    actions::from_args(app, &args);
    #[cfg(feature = "updater")]
    updates::check_regularly(app);
    Ok(())
}

pub(crate) fn apply_settings(app: &AppHandle, settings: &Settings) {
    for window in app.webview_windows().values() {
        let _ = window.set_theme(settings.theme.window_theme());
    }
    let language = locale::Language::resolve(settings.language);
    #[cfg(feature = "tray")]
    tray::translate(app, language);
    taskbar::set_actions(app, language);
    #[cfg(feature = "global-shortcut")]
    shortcut::apply(app, settings.clone().complete(app).shortcut == Some(true));
}

/// Without this the program would simply not appear, with no reason given.
#[cfg(windows)]
fn show_failure(reason: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(reason), wide(env!("CARGO_PKG_NAME")));
    // SAFETY: both strings end with zero and outlive the call.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_ICONERROR,
        )
    };
}

#[cfg(not(windows))]
fn show_failure(reason: &str) {
    eprintln!("{reason}");
}
