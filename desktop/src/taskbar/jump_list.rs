//! The menu of the taskbar icon.

use std::thread;

use windows::Win32::Storage::EnhancedStorage::PKEY_Title;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::UI::Shell::Common::{IObjectArray, IObjectCollection};
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DestinationList, EnumerableObjectCollection, ICustomDestinationList, IShellLinkW,
    SetCurrentProcessExplicitAppUserModelID, ShellLink,
};
use windows::core::{HSTRING, Interface as _, Result};

use crate::actions::ARGUMENT;

pub fn name_process(id: &str) {
    // SAFETY: the string outlives the call.
    if let Err(error) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(id)) } {
        log::warn!("the process has no name for the taskbar: {error}");
    }
}

/// Writes the menu on a thread of its own: the shell may take its time.
pub fn set(app: String, actions: Vec<(String, String)>) {
    thread::spawn(move || {
        // SAFETY: this thread belongs to the function, and every COM object is
        // gone when `write` returns.
        let result = unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .and_then(|()| {
                    let result = write(&HSTRING::from(app), &actions);
                    CoUninitialize();
                    result
                })
        };
        if let Err(error) = result {
            log::warn!("menu of the taskbar: {error}");
        }
    });
}

/// SAFETY: COM must be ready on this thread.
unsafe fn write(app: &HSTRING, actions: &[(String, String)]) -> Result<()> {
    unsafe {
        let list: ICustomDestinationList =
            CoCreateInstance(&DestinationList, None, CLSCTX_INPROC_SERVER)?;
        if actions.is_empty() {
            // An older version may have left some.
            return list.DeleteList(app);
        }
        list.SetAppID(app)?;
        let mut places = 0;
        let _removed: IObjectArray = list.BeginList(&mut places)?;
        let tasks: IObjectCollection =
            CoCreateInstance(&EnumerableObjectCollection, None, CLSCTX_INPROC_SERVER)?;
        for (id, title) in actions {
            tasks.AddObject(&link(id, title)?)?;
        }
        list.AddUserTasks(&tasks.cast::<IObjectArray>()?)?;
        list.CommitList()
    }
}

/// SAFETY: as in `write`.
unsafe fn link(id: &str, title: &str) -> Result<IShellLinkW> {
    let program = std::env::current_exe().unwrap_or_default();
    let program = HSTRING::from(program.as_path());
    unsafe {
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&program)?;
        link.SetArguments(&HSTRING::from(format!("{ARGUMENT}{id}")))?;
        link.SetIconLocation(&program, 0)?;
        let properties: IPropertyStore = link.cast()?;
        properties.SetValue(&PKEY_Title, &PROPVARIANT::from(title))?;
        properties.Commit()?;
        Ok(link)
    }
}
