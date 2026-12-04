//! Avatar settings: the keys of `config/laravolt/avatar.php` as typed values.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use crate::error::Error;
use crate::font::FontSource;

/// The avatar shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Shape {
    /// A circle (the default).
    #[default]
    Circle,
    /// A square, with optional rounded corners.
    Square,
}

impl fmt::Display for Shape {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Circle => "circle",
            Self::Square => "square",
        })
    }
}

impl FromStr for Shape {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "circle" => Ok(Self::Circle),
            "square" => Ok(Self::Square),
            _ => Err(Error::UnsupportedShape(value.to_owned())),
        }
    }
}

/// The border color: the foreground, the background, or a fixed color.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum BorderColor {
    /// The same as the text color.
    Foreground,
    /// The same as the fill color (an invisible border).
    #[default]
    Background,
    /// Any color string, for example `#aabbcc`.
    Color(String),
}

impl fmt::Display for BorderColor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Foreground => f.write_str("foreground"),
            Self::Background => f.write_str("background"),
            Self::Color(color) => f.write_str(color),
        }
    }
}

impl FromStr for BorderColor {
    type Err = std::convert::Infallible;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Ok(match value.trim() {
            "foreground" => Self::Foreground,
            "background" => Self::Background,
            other => Self::Color(other.to_owned()),
        })
    }
}

/// The border of an avatar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Border {
    /// Border width in pixels. Drawn inside the avatar's box.
    pub size: u32,
    /// Border color.
    pub color: BorderColor,
    /// Corner radius of a square avatar.
    pub radius: u32,
}

impl Default for Border {
    fn default() -> Self {
        Self {
            size: 1,
            color: BorderColor::Background,
            radius: 0,
        }
    }
}

/// The settings a theme may override. Everything left `None` is inherited from the base settings.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ThemeConfig {
    /// Shape.
    pub shape: Option<Shape>,
    /// Number of initials.
    pub chars: Option<usize>,
    /// Fill colors, one is picked from the name.
    pub backgrounds: Option<Vec<String>>,
    /// Text colors, one is picked from the name.
    pub foregrounds: Option<Vec<String>>,
    /// Fonts, one is picked from the name.
    pub fonts: Option<Vec<FontSource>>,
    /// Font size in pixels.
    pub font_size: Option<f32>,
    /// Width in pixels.
    pub width: Option<u32>,
    /// Height in pixels.
    pub height: Option<u32>,
    /// Leave `width` and `height` off the SVG so it scales with its container.
    pub responsive: Option<bool>,
    /// Transliterate the name to ASCII first.
    pub ascii: Option<bool>,
    /// Uppercase the initials.
    pub uppercase: Option<bool>,
    /// Reverse the initials for right-to-left scripts.
    pub rtl: Option<bool>,
    /// Border width.
    pub border_size: Option<u32>,
    /// Border color.
    pub border_color: Option<BorderColor>,
    /// Border radius.
    pub border_radius: Option<u32>,
}

impl ThemeConfig {
    /// A theme with only a fill palette and a text palette.
    #[must_use]
    pub fn palette<B, F>(backgrounds: B, foregrounds: F) -> Self
    where
        B: IntoIterator,
        B::Item: Into<String>,
        F: IntoIterator,
        F::Item: Into<String>,
    {
        Self {
            backgrounds: Some(backgrounds.into_iter().map(Into::into).collect()),
            foregrounds: Some(foregrounds.into_iter().map(Into::into).collect()),
            ..Self::default()
        }
    }
}

/// How `to_base64` results are cached.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CacheConfig {
    /// Cache base64 output.
    pub enabled: bool,
    /// Prefix for cache keys.
    pub key_prefix: String,
    /// Time to live. `None` caches forever.
    pub duration: Option<Duration>,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            key_prefix: "avatar_".to_owned(),
            duration: Some(Duration::from_secs(86400)),
        }
    }
}

/// The colors of the default `colorful` theme and of the base settings (Material 500).
pub const COLORFUL: [&str; 15] = [
    "#f44336", "#E91E63", "#9C27B0", "#673AB7", "#3F51B5", "#2196F3", "#03A9F4", "#00BCD4", "#009688", "#4CAF50",
    "#8BC34A", "#CDDC39", "#FFC107", "#FF9800", "#FF5722",
];

/// The colors of the `pastel` theme (Material 200).
pub const PASTEL: [&str; 14] = [
    "#ef9a9a", "#F48FB1", "#CE93D8", "#B39DDB", "#9FA8DA", "#90CAF9", "#81D4FA", "#80DEEA", "#80CBC4", "#A5D6A7",
    "#E6EE9C", "#FFAB91", "#FFCCBC", "#D7CCC8",
];

/// The themes of the PHP package's config file: `grayscale-light`, `grayscale-dark`, `colorful` and `pastel`.
#[must_use]
pub fn builtin_themes() -> Vec<(String, ThemeConfig)> {
    vec![
        (
            "grayscale-light".to_owned(),
            ThemeConfig::palette(["#edf2f7", "#e2e8f0", "#cbd5e0"], ["#a0aec0"]),
        ),
        (
            "grayscale-dark".to_owned(),
            ThemeConfig::palette(["#2d3748", "#4a5568", "#718096"], ["#e2e8f0"]),
        ),
        ("colorful".to_owned(), ThemeConfig::palette(COLORFUL, ["#FFFFFF"])),
        ("pastel".to_owned(), ThemeConfig::palette(PASTEL, ["#FFF"])),
    ]
}

/// All avatar settings: the base values, the themes and the cache.
///
/// `AvatarConfig::default()` is the PHP package's `config.php`. [`AvatarConfig::minimal`] is the fallback the PHP
/// class uses when it gets no config at all (one grey fill, no themes).
#[derive(Debug, Clone, PartialEq)]
pub struct AvatarConfig {
    /// Shape.
    pub shape: Shape,
    /// Number of initials. A one word name uses its first N characters.
    pub chars: usize,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Leave `width` and `height` off the SVG.
    pub responsive: bool,
    /// Font size in pixels.
    pub font_size: f32,
    /// Transliterate to ASCII first.
    pub ascii: bool,
    /// Uppercase the initials.
    pub uppercase: bool,
    /// Reverse the initials for right-to-left scripts.
    pub rtl: bool,
    /// Fonts, one is picked from the name.
    pub fonts: Vec<FontSource>,
    /// Text colors, one is picked from the name.
    pub foregrounds: Vec<String>,
    /// Fill colors, one is picked from the name.
    pub backgrounds: Vec<String>,
    /// Border.
    pub border: Border,
    /// Theme names to pick from, or `*` for all defined themes. Empty means no theme.
    pub theme: Vec<String>,
    /// Named themes, in definition order (the order matters for the pick).
    pub themes: Vec<(String, ThemeConfig)>,
    /// Caching of `to_base64`.
    pub cache: CacheConfig,
}

impl Default for AvatarConfig {
    fn default() -> Self {
        Self {
            backgrounds: COLORFUL.iter().map(|color| (*color).to_owned()).collect(),
            foregrounds: vec!["#FFFFFF".to_owned()],
            theme: vec!["colorful".to_owned()],
            themes: builtin_themes(),
            ..Self::minimal()
        }
    }
}

impl AvatarConfig {
    /// The built-in fallback: one grey fill (`#CCCCCC`), white text, no themes.
    #[must_use]
    pub fn minimal() -> Self {
        Self {
            shape: Shape::Circle,
            chars: 2,
            width: 100,
            height: 100,
            responsive: false,
            font_size: 48.0,
            ascii: false,
            uppercase: false,
            rtl: false,
            fonts: vec![FontSource::Embedded],
            foregrounds: vec!["#FFFFFF".to_owned()],
            backgrounds: vec!["#CCCCCC".to_owned()],
            border: Border::default(),
            theme: Vec::new(),
            themes: Vec::new(),
            cache: CacheConfig::default(),
        }
    }

    /// Add or replace a named theme.
    #[must_use]
    pub fn with_theme(mut self, name: impl Into<String>, theme: ThemeConfig) -> Self {
        let name = name.into();

        match self.themes.iter_mut().find(|(existing, _)| *existing == name) {
            Some(slot) => slot.1 = theme,
            None => self.themes.push((name, theme)),
        }

        self
    }

    /// Choose which themes avatars pick from (`"*"` for all).
    #[must_use]
    pub fn use_themes<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.theme = names.into_iter().map(Into::into).collect();
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shape_parses_case_insensitively() {
        assert_eq!("Circle".parse::<Shape>().unwrap(), Shape::Circle);
        assert_eq!("square".parse::<Shape>().unwrap(), Shape::Square);
        assert!("hexagon".parse::<Shape>().is_err());
    }

    #[test]
    fn defaults_follow_the_php_config() {
        let config = AvatarConfig::default();

        assert_eq!(config.backgrounds.len(), 15);
        assert_eq!(config.themes.len(), 4);
        assert_eq!(config.theme, ["colorful"]);
        assert_eq!(config.border.color, BorderColor::Background);
        assert_eq!(AvatarConfig::minimal().backgrounds, ["#CCCCCC"]);
    }

    #[test]
    fn with_theme_replaces_by_name() {
        let config = AvatarConfig::default().with_theme("pastel", ThemeConfig::palette(["#fff"], ["#000"]));

        assert_eq!(config.themes.len(), 4);
        assert_eq!(
            config
                .themes
                .iter()
                .find(|(name, _)| name == "pastel")
                .unwrap()
                .1
                .backgrounds,
            Some(vec!["#fff".to_owned()])
        );
    }
}
