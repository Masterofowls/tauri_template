//! The part of `app.toml` that the running program needs. `scripts/config.mjs`
//! checks the whole file and reports mistakes before the build.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::locale::Language;

const SOURCE: &str = include_str!(concat!(env!("APP_ROOT"), "/app.toml"));

#[derive(Clone, Debug, Deserialize)]
pub struct Config {
    pub app: AppConfig,
    pub window: WindowConfig,
    pub frontend: FrontendConfig,
    pub backend: BackendConfig,
    pub integration: IntegrationConfig,
    pub updates: UpdatesConfig,
    #[serde(default)]
    pub actions: Vec<ActionConfig>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct AppConfig {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct WindowConfig {
    pub size: [f64; 2],
    pub min_size: [f64; 2],
    #[serde(default)]
    pub style: Style,
    pub material: Material,
    pub shortcut: String,
    pub close_to_tray: bool,
    pub in_tray: InTray,
    #[serde(default)]
    pub drop: Drop,
    #[serde(default)]
    pub extra: BTreeMap<String, ExtraWindow>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ExtraWindow {
    pub path: String,
    pub size: [f64; 2],
}

#[derive(Clone, Copy, Debug, Default, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Style {
    #[default]
    Auto,
    Fluent,
    Breeze,
    Adwaita,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Material {
    Mica,
    Acrylic,
    Tabbed,
    None,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum InTray {
    Keep,
    Suspend,
    Unload,
}

/// Who handles something dragged over the window.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Drop {
    #[default]
    Files,
    Page,
}

// Without a tray, Linux reads the titles only while the package is built.
#[derive(Clone, Debug, Deserialize)]
#[cfg_attr(not(any(windows, feature = "tray")), allow(dead_code))]
pub struct ActionConfig {
    pub id: String,
    pub title: BTreeMap<String, String>,
    #[serde(rename = "in")]
    pub places: Vec<Place>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Place {
    Tray,
    Icon,
}

#[derive(Clone, Debug, Deserialize)]
pub struct UpdatesConfig {
    #[serde(default)]
    pub beta_endpoint: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FrontendConfig {
    pub mode: FrontendMode,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum FrontendMode {
    Static,
    Backend,
}

#[derive(Clone, Copy, Debug, Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum BackendMode {
    Process,
    Remote,
    None,
}

#[derive(Clone, Debug, Deserialize)]
pub struct BackendConfig {
    pub mode: BackendMode,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub health: String,
    #[serde(default)]
    pub events: String,
    #[serde(default)]
    pub shutdown: String,
    /// Takes buttons and replies from notifications.
    #[serde(default)]
    pub actions: String,
    #[serde(default = "default_timeout")]
    pub start_timeout_seconds: u64,
    pub dev: Option<LaunchConfig>,
    pub release: Option<LaunchConfig>,
    #[serde(default)]
    pub workers: BTreeMap<String, WorkerConfig>,
}

/// A process beside the main one.
#[derive(Clone, Debug, Deserialize)]
pub struct WorkerConfig {
    pub dev: Option<LaunchConfig>,
    pub release: Option<LaunchConfig>,
}

fn default_timeout() -> u64 {
    60
}

#[derive(Clone, Debug, Default, Deserialize)]
pub struct LaunchConfig {
    #[serde(default)]
    pub dir: PathBuf,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// The folder in the installer, only for `release`.
    pub bundle: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct IntegrationConfig {
    #[serde(default)]
    pub url_schemes: Vec<String>,
}

impl Config {
    pub fn load() -> Result<Self> {
        let mut config: Self = toml::from_str(SOURCE).context("app.toml is not valid")?;
        // A backend that already runs, for example under a debugger.
        if cfg!(debug_assertions)
            && let Ok(url) = std::env::var("APP_BACKEND_URL")
        {
            config.backend.mode = BackendMode::Remote;
            config.backend.url = url;
        }
        Ok(config)
    }
}

impl Config {
    #[cfg_attr(not(any(windows, feature = "tray")), allow(dead_code))]
    pub fn actions_in(&self, place: Place) -> impl Iterator<Item = &ActionConfig> {
        self.actions
            .iter()
            .filter(move |action| action.places.contains(&place))
    }
}

impl ActionConfig {
    #[cfg_attr(not(any(windows, feature = "tray")), allow(dead_code))]
    pub fn title(&self, language: Language) -> &str {
        self.title
            .get(language.code())
            .or_else(|| self.title.get("en"))
            .unwrap_or(&self.id)
    }
}

impl BackendConfig {
    /// The command of this build and the folder its paths start from.
    pub fn launch(&self, resources: &Path) -> Result<(LaunchConfig, PathBuf)> {
        let folder = resources.join("backend");
        choose(self.dev.as_ref(), self.release.as_ref(), folder).context("[backend]")
    }

    /// The same for each of `[backend.workers]`.
    pub fn launch_workers(&self, resources: &Path) -> Result<Vec<(String, LaunchConfig, PathBuf)>> {
        let start = |(name, worker): (&String, &WorkerConfig)| {
            let release = worker.release.as_ref();
            // scripts/config.mjs puts the folders of the workers here.
            let folder = match release.and_then(|release| release.bundle.as_ref()) {
                Some(_) => resources.join("workers").join(name),
                None => resources.join("backend"),
            };
            let (launch, base) = choose(worker.dev.as_ref(), release, folder)
                .with_context(|| format!("[backend.workers.{name}]"))?;
            Ok((name.clone(), launch, base))
        };
        self.workers.iter().map(start).collect()
    }
}

fn choose(
    dev: Option<&LaunchConfig>,
    release: Option<&LaunchConfig>,
    folder: PathBuf,
) -> Result<(LaunchConfig, PathBuf)> {
    if tauri::is_dev() {
        let launch = dev.cloned().context("no command for development")?;
        return Ok((launch, env!("APP_ROOT").into()));
    }
    let mut launch = release.cloned().context("no command for the release")?;
    // The program lies in the folder that the installer has copied.
    launch.program = format!("./{}{}", launch.program, std::env::consts::EXE_SUFFIX);
    Ok((launch, folder))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_file_is_valid() {
        Config::load().unwrap();
    }

    #[test]
    fn a_development_build_starts_the_development_command() {
        let backend = BackendConfig {
            mode: BackendMode::Process,
            url: String::new(),
            health: "/health".into(),
            events: String::new(),
            shutdown: String::new(),
            actions: String::new(),
            start_timeout_seconds: 1,
            dev: Some(LaunchConfig {
                program: "uv".into(),
                ..LaunchConfig::default()
            }),
            release: None,
            workers: BTreeMap::from([(
                "jobs".into(),
                WorkerConfig {
                    dev: Some(LaunchConfig {
                        program: "python".into(),
                        ..LaunchConfig::default()
                    }),
                    release: None,
                },
            )]),
        };
        // Tests are compiled as a development build.
        let (launch, base) = backend.launch(Path::new("resources")).unwrap();
        assert_eq!(launch.program, "uv");
        assert_eq!(base, Path::new(env!("APP_ROOT")));
        let workers = backend.launch_workers(Path::new("resources")).unwrap();
        assert_eq!((&*workers[0].0, &*workers[0].1.program), ("jobs", "python"));
        let missing = BackendConfig {
            dev: None,
            ..backend
        };
        assert!(missing.launch(Path::new("resources")).is_err());
    }
    #[test]
    fn an_action_without_a_translation_is_shown_in_english() {
        let action = ActionConfig {
            id: "new".into(),
            title: BTreeMap::from([("en".into(), "New".into())]),
            places: vec![Place::Tray],
        };
        assert_eq!(action.title(Language::Ru), "New");
    }
}
