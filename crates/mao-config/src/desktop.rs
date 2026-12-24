//! The look given by the desktop: `desktop.toml`, beside `config.toml`,
//! written by a desktop shell (mao-shell) and never by Mao-Term. What it sets
//! wins over `config.toml` unless `follow_desktop = false`; without the file
//! nothing changes, so the user's own choices are always kept.

use std::path::Path;

use serde::Deserialize;

use crate::ColorOverrides;

/// File name of the desktop's look inside the config folder.
pub const DESKTOP_FILE_NAME: &str = "desktop.toml";

/// `follow_desktop` in `config.toml`: on unless turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct FollowDesktop(pub bool);

impl Default for FollowDesktop {
    fn default() -> Self {
        Self(true)
    }
}

/// Everything is optional; unknown keys are ignored, so that a newer desktop
/// works with an older Mao-Term.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DesktopLook {
    /// Who wrote it, for the settings screen ("mao-shell").
    pub name: Option<String>,
    pub colors: Option<ColorOverrides>,
    pub font: DesktopFont,
    pub window: DesktopWindow,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DesktopFont {
    pub family: Option<String>,
    /// In points.
    pub size: Option<f32>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DesktopWindow {
    pub opacity: Option<f32>,
}

impl DesktopLook {
    /// Parses the file's text; numbers are kept inside what Mao-Term accepts.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        let mut look: Self = toml::from_str(text)?;
        look.font.size = look
            .font
            .size
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(6.0, 72.0));
        look.font.family = look.font.family.filter(|f| !f.trim().is_empty());
        look.window.opacity = look
            .window
            .opacity
            .filter(|o| o.is_finite())
            .map(|o| o.clamp(0.0, 1.0));
        Ok(look)
    }
}

/// Reads `path`; `None` without a file or with an invalid one (logged).
pub fn load(path: &Path) -> Option<DesktopLook> {
    let text = std::fs::read_to_string(path).ok()?;
    DesktopLook::from_toml(&text)
        .map_err(|e| tracing::warn!("ignoring {}: {e}", path.display()))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Config, Rgb};

    const LOOK: &str = "name = \"mao-shell\"\nfuture = 1\n[colors]\nbackground = \"#102030\"\n\
                        [font]\nfamily = \"Hack\"\nsize = 300\n[window]\nopacity = 0.8\n";

    fn load_with(config: Option<&str>, look: Option<&str>) -> Config {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("mao-desktop-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.toml");
        if let Some(text) = config {
            std::fs::write(&path, text).unwrap();
        }
        if let Some(text) = look {
            std::fs::write(dir.join(DESKTOP_FILE_NAME), text).unwrap();
        }
        let config = Config::load_from(&path).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        config
    }

    #[test]
    fn wins_over_the_config_and_only_where_set() {
        let c = load_with(
            Some("theme = \"Nord\"\n[font]\nfamily = \"Mine\""),
            Some(LOOK),
        );
        let nord = crate::themes::find("Nord").unwrap().colors;
        assert_eq!(c.palette.background, Rgb::new(0x10, 0x20, 0x30));
        assert_eq!(c.palette.foreground, nord.foreground);
        assert_eq!(c.theme_name(), Some("Nord"));
        assert_eq!(
            (c.font.family.as_str(), c.font.size, c.window.opacity),
            ("Hack", 72.0, 0.8)
        );
    }

    #[test]
    fn also_without_a_config_file() {
        assert_eq!(load_with(None, Some(LOOK)).font.family, "Hack");
    }

    #[test]
    fn can_be_turned_off() {
        let c = load_with(Some("follow_desktop = false"), Some(LOOK));
        assert_eq!(c.palette, Config::default().palette);
        assert_eq!(c.font, Config::default().font);
        assert!(c.desktop.is_some() && c.desktop_look().is_none());
    }

    #[test]
    fn missing_or_invalid_changes_nothing() {
        assert_eq!(load_with(None, None), Config::default());
        assert_eq!(
            load_with(None, Some("[colors]\nbackground = \"red\"")),
            Config::default()
        );
    }
}
