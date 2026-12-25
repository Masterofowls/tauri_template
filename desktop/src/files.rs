//! Files dragged from the page into other programs.

use std::path::PathBuf;

use tauri::WebviewWindow;

/// Works only while the button of the mouse is held.
#[cfg(feature = "drag-out")]
pub fn drag(window: &WebviewWindow, paths: Vec<PathBuf>) -> anyhow::Result<()> {
    use anyhow::Context as _;
    use drag::{DragItem, Image, Options};

    for path in &paths {
        anyhow::ensure!(path.is_absolute(), "{} is not a full path", path.display());
        path.metadata()
            .with_context(|| path.display().to_string())?;
    }
    anyhow::ensure!(!paths.is_empty(), "no files to drag");
    let handle = window.clone();
    window.run_on_main_thread(move || {
        #[cfg(target_os = "linux")]
        let Ok(handle) = handle.gtk_window() else {
            return;
        };
        // Without a picture the system draws its own.
        let (item, picture) = (DragItem::Files(paths), Image::Raw(Vec::new()));
        if let Err(error) = drag::start_drag(&handle, item, picture, |_, _| {}, Options::default())
        {
            log::warn!("drag: {error}");
        }
    })?;
    Ok(())
}

#[cfg(not(feature = "drag-out"))]
pub fn drag(_window: &WebviewWindow, _paths: Vec<PathBuf>) -> anyhow::Result<()> {
    anyhow::bail!("the feature \"drag-out\" is off in app.toml")
}
