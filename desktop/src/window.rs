//! The main window, the extra windows, and where their pages may go.

use std::sync::Mutex;
use std::thread;
use std::time::Duration;

use tauri::utils::config::WindowEffectsConfig;
use tauri::utils::{WindowEffect, WindowEffectState};
use tauri::webview::{Cookie, NewWindowResponse, PageLoadEvent};
use tauri::{
    AppHandle, CloseRequestApi, Manager as _, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    Window,
};
use tauri_plugin_opener::OpenerExt as _;

use crate::backend::{Backend, Status};
use crate::config::{Config, Drop, FrontendMode, InTray, Material};
use crate::settings::Settings;
use crate::{appearance, state, taskbar, webview};

pub const MAIN: &str = "main";
/// Pages drawn by the backend prove with this cookie that the app opened them.
const COOKIE: &str = "desktop_token";
const NATIVE_JS: &str = include_str!("../inject/native.js");
/// The window appears after this time even if its page is still loading.
const SHOW_ANYWAY: Duration = Duration::from_secs(4);

/// Where the frontend is served from when the feature `localhost` is on.
pub struct Localhost(pub Option<u16>);

/// The page to return to after the backend has started again.
#[derive(Default)]
pub struct LastPage(Mutex<Option<String>>);

pub fn open(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN) {
        webview::resume(&window);
        window.unminimize()?;
        window.show()?;
        return window.set_focus();
    }
    create_main(app, true)
}

/// A window cannot be created inside an event handler: on Windows that blocks
/// the event loop.
pub fn open_later(app: &AppHandle) {
    let app = app.clone();
    thread::spawn(move || {
        if let Err(error) = open(&app) {
            log::error!("the window did not open: {error}");
        }
    });
}

pub fn create_main(app: &AppHandle, visible: bool) -> tauri::Result<()> {
    let config = app.state::<Config>();
    let window = builder(app, MAIN, start_page(app)?)?
        .title(&config.app.name)
        .inner_size(config.window.size[0], config.window.size[1])
        .min_inner_size(config.window.min_size[0], config.window.min_size[1])
        .build()?;
    webview::remember(&window);
    if visible {
        show_later(window);
    }
    follow_backend(app);
    Ok(())
}

/// Opens a window from `[window.extra]` or brings it to the front.
pub fn open_extra(app: &AppHandle, label: &str) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(label) {
        window.unminimize()?;
        return window.set_focus();
    }
    let config = app.state::<Config>();
    let Some(extra) = config.window.extra.get(label) else {
        return Err(tauri::Error::WindowNotFound);
    };
    let window = builder(app, label, page(app, &extra.path)?)?
        .title(&config.app.name)
        .inner_size(extra.size[0], extra.size[1])
        .center()
        .build()?;
    show_later(window);
    Ok(())
}

fn builder<'a>(
    app: &'a AppHandle,
    label: &'a str,
    url: WebviewUrl,
) -> tauri::Result<WebviewWindowBuilder<'a, tauri::Wry, AppHandle>> {
    let settings = Settings::load(app);
    let boot = serde_json::to_string(&state::collect(app, label))?;
    let script = format!("window.__DESKTOP_STATE__ = {boot};\n{NATIVE_JS}");
    let (guard, opener) = (app.clone(), app.clone());
    let mut builder = WebviewWindowBuilder::new(app, label, url)
        .visible(false)
        .theme(settings.theme.window_theme())
        .initialization_script(script)
        // What belongs to a browser and not to a program.
        .zoom_hotkeys_enabled(false)
        .browser_accelerator_keys(tauri::is_dev())
        .general_autofill_enabled(false)
        .on_navigation(move |url| {
            let allowed = is_own_page(&guard, url);
            if !allowed {
                open_external(&guard, url);
            }
            allowed
        })
        .on_new_window(move |url, _| {
            open_external(&opener, &url);
            NewWindowResponse::Deny
        })
        .on_page_load(|window, payload| {
            if payload.event() == PageLoadEvent::Finished {
                window.state::<Shown>().page_is_ready(&window);
            }
        });
    #[cfg(windows)]
    {
        builder = builder.scroll_bar_style(tauri::webview::ScrollBarStyle::FluentOverlay);
    }
    if app.state::<Config>().window.drop == Drop::Page {
        builder = builder.disable_drag_drop_handler();
    }
    if let Some(effect) = backdrop(app) {
        builder = builder
            .transparent(true)
            .no_redirection_bitmap(true)
            .effects(WindowEffectsConfig {
                effects: vec![effect],
                state: Some(WindowEffectState::FollowsWindowActiveState),
                radius: None,
                color: None,
                interactive: false,
            });
    }
    Ok(builder)
}

/// The system material behind the page, if this computer can draw it.
pub fn backdrop(app: &AppHandle) -> Option<WindowEffect> {
    if !appearance::has_backdrop() {
        return None;
    }
    match app.state::<Config>().window.material {
        Material::Mica => Some(WindowEffect::Mica),
        Material::Acrylic => Some(WindowEffect::Acrylic),
        Material::Tabbed => Some(WindowEffect::Tabbed),
        Material::None => None,
    }
}

/// Windows that wait for their page. A window shown earlier flashes white.
#[derive(Default)]
pub struct Shown(Mutex<Vec<String>>);

impl Shown {
    fn page_is_ready(&self, window: &WebviewWindow) {
        let mut waiting = self.0.lock().unwrap();
        if let Some(index) = waiting.iter().position(|label| label == window.label()) {
            waiting.swap_remove(index);
            let _ = window.show();
            let _ = window.set_focus();
            taskbar::show_badge(window.app_handle());
        }
    }
}

fn show_later(window: WebviewWindow) {
    let waiting = window.state::<Shown>();
    waiting.0.lock().unwrap().push(window.label().into());
    let window = window.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SHOW_ANYWAY).await;
        window.state::<Shown>().page_is_ready(&window);
    });
}

#[cfg_attr(not(feature = "updater"), expect(dead_code))]
pub fn is_visible(app: &AppHandle) -> bool {
    app.get_webview_window(MAIN)
        .is_some_and(|window| window.is_visible().unwrap_or(false))
}

#[cfg_attr(not(feature = "global-shortcut"), expect(dead_code))]
pub fn toggle(app: &AppHandle) {
    match app.get_webview_window(MAIN) {
        Some(window)
            if window.is_visible().unwrap_or(false) && window.is_focused().unwrap_or(false) =>
        {
            if stays_in_tray(app) {
                put_away(&window);
            } else {
                let _ = window.minimize();
            }
        }
        _ => open_later(app),
    }
}

pub fn quit(app: &AppHandle) {
    app.exit(0);
}

/// Whether the program goes on without its window.
pub fn stays_in_tray(app: &AppHandle) -> bool {
    has_tray() && Settings::load(app).complete(app).close_to_tray == Some(true)
}

#[cfg(feature = "tray")]
pub fn has_tray() -> bool {
    static AVAILABLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *AVAILABLE.get_or_init(crate::tray::is_available)
}

#[cfg(not(feature = "tray"))]
pub fn has_tray() -> bool {
    false
}

pub fn close_requested(window: &Window, api: &CloseRequestApi) {
    if window.label() != MAIN {
        return;
    }
    let app = window.app_handle();
    if !stays_in_tray(app) {
        // Extra windows do not keep the program running.
        return quit(app);
    }
    if app.state::<Config>().window.in_tray != InTray::Unload
        && let Some(window) = app.get_webview_window(MAIN)
    {
        api.prevent_close();
        put_away(&window);
    }
}

fn put_away(window: &WebviewWindow) {
    match window.state::<Config>().window.in_tray {
        InTray::Unload => {
            let _ = window.close();
        }
        InTray::Keep => {
            let _ = window.hide();
        }
        InTray::Suspend => {
            let _ = window.hide();
            webview::suspend(window);
        }
    }
}

/// In the mode `frontend = "backend"` the window shows the page of the backend
/// while it runs, and the built-in page with the reason while it does not.
pub fn follow_backend(app: &AppHandle) {
    if app.state::<Config>().frontend.mode != FrontendMode::Backend {
        return;
    }
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let backend = app.state::<Backend>();
    let result = match (backend.status(), backend.connection()) {
        (Status::Ready, Some(connection)) => show_backend_page(&window, &connection),
        (Status::Restarting(_) | Status::Failed(_), _) => show_waiting_page(&window),
        _ => Ok(()),
    };
    if let Err(error) = result {
        log::error!("the page did not open: {error}");
    }
}

fn show_backend_page(
    window: &WebviewWindow,
    connection: &crate::backend::Connection,
) -> tauri::Result<()> {
    let base = Url::parse(&connection.url).map_err(tauri::Error::InvalidUrl)?;
    if !connection.token.is_empty() {
        let host = base.host_str().unwrap_or_default().to_owned();
        let cookie = Cookie::build((COOKIE, connection.token.clone()))
            .domain(host)
            .path("/")
            .http_only(true)
            .secure(base.scheme() == "https")
            .same_site(tauri::webview::cookie::SameSite::Strict)
            .build();
        window.set_cookie(cookie)?;
    }
    let last = window.state::<LastPage>().0.lock().unwrap().take();
    let page = base.join(last.as_deref().unwrap_or("/"));
    window.navigate(page.map_err(tauri::Error::InvalidUrl)?)
}

fn show_waiting_page(window: &WebviewWindow) -> tauri::Result<()> {
    let current = window.url()?;
    if is_built_in(&current) {
        return Ok(());
    }
    let mut path = current.path().to_owned();
    if let Some(query) = current.query() {
        path = format!("{path}?{query}");
    }
    *window.state::<LastPage>().0.lock().unwrap() = Some(path);
    let page = Url::parse(built_in_origin()).map_err(tauri::Error::InvalidUrl)?;
    window.navigate(page)
}

fn start_page(app: &AppHandle) -> tauri::Result<WebviewUrl> {
    match app.state::<Config>().frontend.mode {
        // The backend is not ready yet, `follow_backend` opens its page later.
        FrontendMode::Backend => Ok(WebviewUrl::App("index.html".into())),
        FrontendMode::Static => page(app, "index.html"),
    }
}

fn page(app: &AppHandle, path: &str) -> tauri::Result<WebviewUrl> {
    let base = match app.state::<Config>().frontend.mode {
        FrontendMode::Static => app
            .state::<Localhost>()
            .0
            .map(|port| format!("http://localhost:{port}")),
        FrontendMode::Backend => app.state::<Backend>().connection().map(|at| at.url),
    };
    let Some(base) = base.filter(|_| !tauri::is_dev() || app.config().build.dev_url.is_none())
    else {
        return Ok(WebviewUrl::App(path.into()));
    };
    let url = Url::parse(&base).and_then(|base| base.join(path));
    Ok(WebviewUrl::External(url.map_err(tauri::Error::InvalidUrl)?))
}

fn built_in_origin() -> &'static str {
    if cfg!(windows) {
        "http://tauri.localhost"
    } else {
        "tauri://localhost"
    }
}

fn is_built_in(url: &Url) -> bool {
    url.as_str().starts_with(built_in_origin())
        && url.host_str() == Url::parse(built_in_origin()).unwrap().host_str()
}

/// Addresses that the pages of the app have in a request to the backend.
pub fn page_origins(app: &AppHandle) -> Vec<String> {
    let mut origins = vec![built_in_origin().to_owned()];
    if let Some(port) = app.state::<Localhost>().0 {
        origins.push(format!("http://localhost:{port}"));
    }
    if tauri::is_dev()
        && let Some(url) = &app.config().build.dev_url
    {
        origins.push(url.origin().ascii_serialization());
    }
    origins
}

fn is_own_page(app: &AppHandle, url: &Url) -> bool {
    if is_built_in(url) || url.as_str() == "about:blank" {
        return true;
    }
    let origin = url.origin().ascii_serialization();
    let backend = app.state::<Backend>().connection();
    page_origins(app).contains(&origin)
        || (app.state::<Config>().frontend.mode == FrontendMode::Backend
            && backend.is_some_and(|at| same_origin(&at.url, url)))
}

fn same_origin(base: &str, url: &Url) -> bool {
    Url::parse(base).is_ok_and(|base| base.origin() == url.origin())
}

/// Opens links in the browser of the user. Other schemes could start programs.
pub fn open_external(app: &AppHandle, url: &Url) {
    if !matches!(url.scheme(), "http" | "https" | "mailto" | "tel") {
        log::warn!("a link with the scheme {} is not opened", url.scheme());
        return;
    }
    if let Err(error) = app.opener().open_url(url.as_str(), None::<&str>) {
        log::warn!("the link did not open: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    #[test]
    fn only_the_exact_host_is_built_in() {
        assert!(is_built_in(&url(&format!(
            "{}/index.html",
            built_in_origin()
        ))));
        assert!(!is_built_in(&url(&format!(
            "{}.example.com/",
            built_in_origin()
        ))));
        assert!(!is_built_in(&url("https://example.com/")));
    }

    #[test]
    fn another_port_is_another_site() {
        assert!(same_origin(
            "http://127.0.0.1:5000",
            &url("http://127.0.0.1:5000/a?b")
        ));
        assert!(!same_origin(
            "http://127.0.0.1:5000",
            &url("http://127.0.0.1:5001/")
        ));
        assert!(!same_origin(
            "http://127.0.0.1:5000",
            &url("http://127.0.0.1:5000@example.com/")
        ));
    }
}
