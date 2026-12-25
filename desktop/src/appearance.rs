//! How the system looks: its interface style and accent color.

use serde::Serialize;

use crate::config::Style;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgb(u8, u8, u8);

/// A fill for buttons and a readable text color on it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Fill {
    fill: String,
    text: &'static str,
}

/// Dark interfaces need a lighter variant of the accent than light ones.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Accent {
    light: Fill,
    dark: Fill,
}

impl Rgb {
    fn fill(self) -> Fill {
        Fill {
            fill: format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2),
            // White needs a contrast of 3:1 here, as on the buttons of the system.
            text: if 1.05 / (self.luminance() + 0.05) >= 3.0 {
                "#ffffff"
            } else {
                "#000000"
            },
        }
    }

    /// https://www.w3.org/TR/WCAG22/#dfn-relative-luminance
    fn luminance(self) -> f64 {
        let part = |value: u8| {
            let value = f64::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(self.0) + 0.7152 * part(self.1) + 0.0722 * part(self.2)
    }
}

/// The style for `auto`.
pub fn system_style() -> Style {
    if cfg!(windows) {
        return Style::Fluent;
    }
    style_of(&std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default())
}

/// The variable may hold several names, such as `ubuntu:GNOME`.
fn style_of(desktop: &str) -> Style {
    let kde = desktop
        .split(':')
        .any(|name| ["kde", "lxqt"].contains(&name.to_lowercase().as_str()));
    if kde { Style::Breeze } else { Style::Adwaita }
}

/// `None` leaves the accent of the style sheet.
pub fn accent() -> Option<Accent> {
    system::accent()
}

/// Mica and Acrylic behind the page need Windows 11 22H2.
pub fn has_backdrop() -> bool {
    system::has_backdrop()
}

#[cfg(windows)]
mod system {
    use windows_sys::Wdk::System::SystemServices::RtlGetVersion;
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, RRF_RT_REG_BINARY, RegGetValueW,
    };
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    use windows_sys::w;

    use super::{Accent, Rgb};

    /// Eight RGBA colors: three light variants, the accent, three dark ones,
    /// and one more. Fluent uses the second light and the first dark variant.
    const PALETTE_SIZE: usize = 32;
    const LIGHT_2: usize = 1;
    const DARK_1: usize = 4;

    pub fn accent() -> Option<Accent> {
        let mut palette = [0u8; PALETTE_SIZE];
        let mut size = PALETTE_SIZE as u32;
        // SAFETY: the buffer and its size belong together, the names end with zero.
        let result = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\Accent"),
                w!("AccentPalette"),
                RRF_RT_REG_BINARY,
                std::ptr::null_mut(),
                palette.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if result != 0 || size as usize != PALETTE_SIZE {
            return None;
        }
        let color = |index: usize| {
            let start = index * 4;
            Rgb(palette[start], palette[start + 1], palette[start + 2])
        };
        Some(Accent {
            light: color(DARK_1).fill(),
            dark: color(LIGHT_2).fill(),
        })
    }

    pub fn has_backdrop() -> bool {
        const WINDOWS_11_22H2: u32 = 22621;
        let mut version = OSVERSIONINFOW {
            dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
            ..OSVERSIONINFOW::default()
        };
        // SAFETY: the structure states its own size, as the call requires.
        unsafe { RtlGetVersion(&mut version) };
        version.dwBuildNumber >= WINDOWS_11_22H2
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::time::Duration;

    use zbus::blocking::connection::Builder;
    use zbus::zvariant::OwnedValue;

    use super::{Accent, Rgb};

    const TIMEOUT: Duration = Duration::from_millis(500);

    pub fn accent() -> Option<Accent> {
        let color = from_portal().or_else(from_kde)?;
        Some(Accent {
            light: color.fill(),
            dark: color.fill(),
        })
    }

    pub fn has_backdrop() -> bool {
        false
    }

    /// GNOME 47, Plasma 6, and others answer through the desktop portal.
    fn from_portal() -> Option<Rgb> {
        let bus = Builder::session()
            .ok()?
            .method_timeout(TIMEOUT)
            .build()
            .ok()?;
        let answer = bus
            .call_method(
                Some("org.freedesktop.portal.Desktop"),
                "/org/freedesktop/portal/desktop",
                Some("org.freedesktop.portal.Settings"),
                "ReadOne",
                &("org.freedesktop.appearance", "accent-color"),
            )
            .ok()?;
        let value: OwnedValue = answer.body().deserialize().ok()?;
        let (red, green, blue): (f64, f64, f64) = value.try_into().ok()?;
        // Values outside of the range mean that no accent is set.
        let part = |value: f64| {
            (0.0..=1.0)
                .contains(&value)
                .then(|| (value * 255.0).round() as u8)
        };
        Some(Rgb(part(red)?, part(green)?, part(blue)?))
    }

    /// Plasma 5 keeps the color in a file.
    fn from_kde() -> Option<Rgb> {
        let folder = std::env::var_os("XDG_CONFIG_HOME").map_or_else(
            || std::env::home_dir().map(|home| home.join(".config")),
            |folder| Some(folder.into()),
        )?;
        super::kde_accent(&std::fs::read_to_string(folder.join("kdeglobals")).ok()?)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub fn accent() -> Option<super::Accent> {
        None
    }

    pub fn has_backdrop() -> bool {
        false
    }
}

#[cfg(any(target_os = "linux", test))]
fn kde_accent(file: &str) -> Option<Rgb> {
    let mut general = false;
    for line in file.lines().map(str::trim) {
        if line.starts_with('[') {
            general = line == "[General]";
        } else if general && let Some(value) = line.strip_prefix("AccentColor=") {
            let mut parts = value.split(',').map(|part| part.trim().parse().ok());
            return Some(Rgb(parts.next()??, parts.next()??, parts.next()??));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_desktop_decides_the_style() {
        assert_eq!(style_of("KDE"), Style::Breeze);
        assert_eq!(style_of("ubuntu:GNOME"), Style::Adwaita);
        assert_eq!(style_of(""), Style::Adwaita);
    }

    #[test]
    fn the_text_on_the_accent_is_readable() {
        assert_eq!(Rgb(0, 95, 184).fill().text, "#ffffff");
        assert_eq!(Rgb(96, 205, 255).fill().text, "#000000");
        assert_eq!(Rgb(96, 205, 255).fill().fill, "#60cdff");
    }

    #[test]
    fn the_accent_of_plasma_is_read_from_its_section() {
        let file = "[Other]\nAccentColor=1,2,3\n[General]\nName=x\nAccentColor=61,174,233\n";
        assert_eq!(kde_accent(file), Some(Rgb(61, 174, 233)));
        assert_eq!(kde_accent("[General]\nAccentColor=oops\n"), None);
        assert_eq!(kde_accent(""), None);
    }
}
