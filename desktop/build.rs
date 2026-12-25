use std::path::PathBuf;

/// Commands from src/commands.rs. Capabilities allow each of them by name.
const COMMANDS: &[&str] = &[
    "desktop_state",
    "backend_connection",
    "restart_backend",
    "open_log_folder",
    "save_settings",
    "set_autostart",
    "open_window",
    "open_external",
    "show_edit_menu",
    "take_opened",
    "notify",
    "take_actions",
    "set_badge",
    "set_progress",
    "show_menu",
    "drag_files",
    "check_update",
    "install_update",
];

fn main() {
    // scripts/app.mjs passes the folder of app.toml. Plain cargo uses the project root.
    println!("cargo:rerun-if-env-changed=APP_ROOT");
    let root = std::env::var_os("APP_ROOT").map_or_else(
        || PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap()).join(".."),
        PathBuf::from,
    );
    let root = root.canonicalize().expect("APP_ROOT does not exist");
    // Windows adds \\?\ to a canonical path, and many programs do not accept it.
    let root = root.display().to_string();
    let root = root.strip_prefix(r"\\?\").unwrap_or(&root);
    println!("cargo:rerun-if-changed={root}/app.toml");
    println!("cargo:rustc-env=APP_ROOT={root}");

    choose_thread_library();

    let manifest = tauri_build::AppManifest::new().commands(COMMANDS);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("failed to prepare the build");
}

/// The plugin "stronghold" brings `windows` 0.36. Its import library takes the
/// functions that threads wait with from vertdll.dll, and programs built with
/// Rust 1.100 or newer crash at the first wait. The library of the system has to
/// be found first. https://github.com/rust-lang/rust/issues/165915
fn choose_thread_library() {
    let has = |name: &str| std::env::var_os(name).is_some();
    let is_msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if !is_msvc || !has("CARGO_FEATURE_STRONGHOLD") {
        return;
    }
    println!("cargo:rustc-link-lib=synchronization");
    for name in ["WaitOnAddress", "WakeByAddressAll", "WakeByAddressSingle"] {
        println!("cargo:rustc-link-arg=/INCLUDE:__imp_{name}");
    }
}
