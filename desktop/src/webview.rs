//! Memory and processes of WebView2. Other systems need nothing here.

#[cfg(windows)]
pub use windows::{Browser, finish, finish_later, remember, resume, suspend};

#[cfg(not(windows))]
pub use other::{Browser, finish, finish_later, remember, resume, suspend};

#[cfg(windows)]
mod windows {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use tauri::{AppHandle, Manager as _, WebviewWindow};
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_3, ICoreWebView2_19, ICoreWebView2Controller,
    };
    use webview2_com::TrySuspendCompletedHandler;
    use windows_core::Interface as _;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_TIMEOUT};
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, TerminateProcess, WaitForSingleObject,
    };

    /// The page stops working and most of its memory goes back to the system.
    pub fn suspend(window: &WebviewWindow) {
        control(window, |controller| unsafe {
            // SAFETY: the controller is alive inside `with_webview`.
            controller.SetIsVisible(false)?;
            let core = controller.CoreWebView2()?;
            core.cast::<ICoreWebView2_19>()?
                .SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW)?;
            let done = TrySuspendCompletedHandler::create(Box::new(|result, suspended| {
                if result.is_err() || !suspended {
                    log::debug!("the page refused to sleep");
                }
                Ok(())
            }));
            core.cast::<ICoreWebView2_3>()?.TrySuspend(&done)
        });
    }

    pub fn resume(window: &WebviewWindow) {
        control(window, |controller| unsafe {
            // SAFETY: as above.
            let core = controller.CoreWebView2()?;
            core.cast::<ICoreWebView2_3>()?.Resume()?;
            core.cast::<ICoreWebView2_19>()?
                .SetMemoryUsageTargetLevel(COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL)?;
            controller.SetIsVisible(true)
        });
    }

    fn control(
        window: &WebviewWindow,
        action: impl FnOnce(&ICoreWebView2Controller) -> windows_core::Result<()> + Send + 'static,
    ) {
        let result = window.with_webview(move |webview| {
            if let Err(error) = action(&webview.controller()) {
                log::warn!("web view: {error}");
            }
        });
        if let Err(error) = result {
            log::warn!("web view: {error}");
        }
    }

    /// Time for the browser to write its storage and to end by itself.
    const GRACE: Duration = Duration::from_millis(700);

    /// The main process of WebView2. Some versions leave it running after the
    /// last page is closed, and even after the program has ended. An open
    /// handle also keeps its id from being given to another process.
    #[derive(Default)]
    pub struct Browser(Mutex<Option<Arc<Handle>>>);

    struct Handle(HANDLE);

    // SAFETY: a process handle may be used from any thread.
    unsafe impl Send for Handle {}
    // SAFETY: the calls below only read the value of the handle.
    unsafe impl Sync for Handle {}

    impl Handle {
        fn open(id: u32) -> Option<Self> {
            // SAFETY: the call takes no pointers and returns null on failure.
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, 0, id) };
            (!handle.is_null()).then_some(Self(handle))
        }

        fn ends_within(&self, time: Duration) -> bool {
            // SAFETY: the handle stays open until `self` is dropped.
            unsafe { WaitForSingleObject(self.0, time.as_millis() as u32) != WAIT_TIMEOUT }
        }

        fn end(&self) {
            // SAFETY: as above.
            unsafe { TerminateProcess(self.0, 0) };
        }
    }

    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle was opened in `open` and is closed only here.
            unsafe { CloseHandle(self.0) };
        }
    }

    pub fn remember(window: &WebviewWindow) {
        let app = window.app_handle().clone();
        let result = window.with_webview(move |webview| {
            let mut id = 0;
            // SAFETY: the controller is alive here, and `id` outlives the call.
            let found = unsafe {
                webview
                    .controller()
                    .CoreWebView2()
                    .and_then(|core| core.BrowserProcessId(&mut id))
            };
            if found.is_ok() {
                *app.state::<Browser>().0.lock().unwrap() = Handle::open(id).map(Arc::new);
            }
        });
        if let Err(error) = result {
            log::warn!("web view: {error}");
        }
    }

    /// Waits until the browser has ended. Call it when the program itself ends.
    pub fn finish(app: &AppHandle) {
        end_browser(app, || true);
    }

    fn end_browser(app: &AppHandle, is_unused: impl Fn() -> bool) {
        let browser = app.state::<Browser>().0.lock().unwrap().clone();
        if let Some(browser) = browser
            && !browser.ends_within(GRACE)
            && is_unused()
        {
            browser.end();
        }
    }

    /// The same for a program that goes on in the tray without a page.
    pub fn finish_later(app: &AppHandle) {
        let app = app.clone();
        // The user may have opened the window again in the meantime.
        std::thread::spawn(move || end_browser(&app, || app.webview_windows().is_empty()));
    }

    #[cfg(test)]
    mod tests {
        use std::process::{Command, Stdio};

        use super::*;

        #[test]
        fn a_process_that_does_not_end_is_stopped() {
            let mut child = Command::new("cmd")
                .args(["/c", "pause"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap();
            let handle = Handle::open(child.id()).unwrap();
            assert!(child.try_wait().unwrap().is_none());
            assert!(!handle.ends_within(Duration::from_millis(50)));
            handle.end();
            assert!(handle.ends_within(Duration::from_secs(5)));
            assert!(child.wait().unwrap().success());
        }
    }
}

#[cfg(not(windows))]
mod other {
    use tauri::{AppHandle, WebviewWindow};

    #[derive(Default)]
    pub struct Browser {}

    pub fn suspend(_window: &WebviewWindow) {}
    pub fn resume(_window: &WebviewWindow) {}
    pub fn remember(_window: &WebviewWindow) {}
    pub fn finish(_app: &AppHandle) {}
    pub fn finish_later(_app: &AppHandle) {}
}
