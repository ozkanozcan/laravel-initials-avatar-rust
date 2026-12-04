use ::laravel::config::Section;

use crate::config::{AvatarConfig, Border, BorderColor, CacheConfig, Shape, ThemeConfig, builtin_themes};
use crate::font::FontSource;

use std::time::Duration;

/// The `avatar` configuration section, read from the environment (the PHP package keeps these in
/// `config/laravolt/avatar.php`).
///
/// Lists are comma separated. An empty list keeps the built-in value (the 15 `colorful` colors, white text, the
/// bundled font, the `colorful` theme). Themes are code, not environment: change them in `src/app.rs` with
/// `config.section_mut::<AvatarSettings>().themes.push(("brand".into(), ThemeConfig::palette(..)))`.
#[derive(Debug, Clone, Section)]
pub struct AvatarSettings {
    /// `circle` or `square`.
    #[env("AVATAR_SHAPE", default = Shape::Circle)]
    pub shape: Shape,
    /// Image width in pixels.
    #[env("AVATAR_WIDTH", default = 100)]
    pub width: u32,
    /// Image height in pixels.
    #[env("AVATAR_HEIGHT", default = 100)]
    pub height: u32,
    /// Leave `width` and `height` off the SVG.
    #[env("AVATAR_RESPONSIVE", default = false)]
    pub responsive: bool,
    /// Number of initials. A one word name uses its first N characters.
    #[env("AVATAR_CHARS", default = 2)]
    pub chars: usize,
    /// Font size in pixels.
    #[env("AVATAR_FONT_SIZE", default = 48.0)]
    pub font_size: f32,
    /// Uppercase the initials.
    #[env("AVATAR_UPPERCASE", default = false)]
    pub uppercase: bool,
    /// Transliterate names to ASCII before taking initials.
    #[env("AVATAR_ASCII", default = false)]
    pub ascii: bool,
    /// Reverse the initials for right-to-left scripts.
    #[env("AVATAR_RTL", default = false)]
    pub rtl: bool,
    /// Comma-separated font files for PNG output. Empty uses the bundled Open Sans Bold.
    #[env("AVATAR_FONTS", separator = ",")]
    pub fonts: Vec<String>,
    /// Comma-separated text colors.
    #[env("AVATAR_FOREGROUNDS", separator = ",")]
    pub foregrounds: Vec<String>,
    /// Comma-separated fill colors.
    #[env("AVATAR_BACKGROUNDS", separator = ",")]
    pub backgrounds: Vec<String>,
    /// Border width in pixels.
    #[env("AVATAR_BORDER_SIZE", default = 1)]
    pub border_size: u32,
    /// `foreground`, `background` or a color such as `#aabbcc`.
    #[env("AVATAR_BORDER_COLOR", default = BorderColor::Background)]
    pub border_color: BorderColor,
    /// Corner radius of square avatars.
    #[env("AVATAR_BORDER_RADIUS", default = 0)]
    pub border_radius: u32,
    /// Comma-separated theme names, or `*` for all. Empty means `colorful`; an unknown name means no theme.
    #[env("AVATAR_THEME", separator = ",")]
    pub theme: Vec<String>,
    /// Named themes. The four themes of the PHP package by default.
    #[section(default = builtin_themes())]
    pub themes: Vec<(String, ThemeConfig)>,
    /// Cache `to_base64` output.
    #[env("AVATAR_CACHE_ENABLED", default = true)]
    pub cache_enabled: bool,
    /// Cache key prefix.
    #[env("AVATAR_CACHE_PREFIX", default = "avatar_")]
    pub cache_prefix: String,
    /// Cache lifetime in seconds. `0` disables caching.
    #[env("AVATAR_CACHE_DURATION", default = 86400)]
    pub cache_duration: u64,
    /// Cache forever (ignores `AVATAR_CACHE_DURATION`).
    #[env("AVATAR_CACHE_FOREVER", default = false)]
    pub cache_forever: bool,
}

impl AvatarSettings {
    /// The framework-independent settings for this section.
    #[must_use]
    pub fn avatar_config(&self) -> AvatarConfig {
        let defaults = AvatarConfig::default();
        let non_empty = |list: &[String], fallback: Vec<String>| {
            let cleaned: Vec<String> = list
                .iter()
                .map(|item| item.trim().to_owned())
                .filter(|item| !item.is_empty())
                .collect();

            if cleaned.is_empty() { fallback } else { cleaned }
        };
        let fonts: Vec<FontSource> = self
            .fonts
            .iter()
            .map(|path| path.trim())
            .filter(|path| !path.is_empty())
            .map(FontSource::path)
            .collect();

        AvatarConfig {
            shape: self.shape,
            chars: self.chars,
            width: self.width,
            height: self.height,
            responsive: self.responsive,
            font_size: self.font_size,
            ascii: self.ascii,
            uppercase: self.uppercase,
            rtl: self.rtl,
            fonts: if fonts.is_empty() { defaults.fonts } else { fonts },
            foregrounds: non_empty(&self.foregrounds, defaults.foregrounds),
            backgrounds: non_empty(&self.backgrounds, defaults.backgrounds),
            border: Border {
                size: self.border_size,
                color: self.border_color.clone(),
                radius: self.border_radius,
            },
            theme: non_empty(&self.theme, defaults.theme),
            themes: self.themes.clone(),
            cache: CacheConfig {
                enabled: self.cache_enabled && (self.cache_forever || self.cache_duration > 0),
                key_prefix: self.cache_prefix.clone(),
                duration: if self.cache_forever {
                    None
                } else {
                    Some(Duration::from_secs(self.cache_duration))
                },
            },
        }
    }
}
