//! The avatar builder: themes, initials, SVG, Gravatar and the cache key.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::fmt::{self, Display, Write as _};
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};

use crate::cache::{AvatarCache, MemoryCache};
use crate::config::{AvatarConfig, Border, BorderColor, Shape, ThemeConfig};
use crate::font::FontSource;
use crate::generator::{DefaultGenerator, InitialsGenerator};

/// The settings an avatar renders with: the base config, or a theme laid over it.
#[derive(Debug, Clone)]
struct Resolved {
    shape: Shape,
    chars: usize,
    width: u32,
    height: u32,
    responsive: bool,
    font_size: f32,
    ascii: bool,
    uppercase: bool,
    rtl: bool,
    fonts: Vec<FontSource>,
    foregrounds: Vec<String>,
    backgrounds: Vec<String>,
    border: Border,
}

impl Resolved {
    fn from_config(config: &AvatarConfig) -> Self {
        Self {
            shape: config.shape,
            chars: config.chars,
            width: config.width,
            height: config.height,
            responsive: config.responsive,
            font_size: config.font_size,
            ascii: config.ascii,
            uppercase: config.uppercase,
            rtl: config.rtl,
            fonts: config.fonts.clone(),
            foregrounds: config.foregrounds.clone(),
            backgrounds: config.backgrounds.clone(),
            border: config.border.clone(),
        }
    }

    /// The base settings with the theme's own values on top (the PHP `validateConfig` merge).
    fn overlay(&self, theme: &ThemeConfig) -> Self {
        let mut next = self.clone();

        if let Some(value) = theme.shape {
            next.shape = value;
        }
        if let Some(value) = theme.chars {
            next.chars = value;
        }
        if let Some(value) = &theme.backgrounds {
            next.backgrounds.clone_from(value);
        }
        if let Some(value) = &theme.foregrounds {
            next.foregrounds.clone_from(value);
        }
        if let Some(value) = &theme.fonts {
            next.fonts.clone_from(value);
        }
        if let Some(value) = theme.font_size {
            next.font_size = value;
        }
        if let Some(value) = theme.width {
            next.width = value;
        }
        if let Some(value) = theme.height {
            next.height = value;
        }
        if let Some(value) = theme.responsive {
            next.responsive = value;
        }
        if let Some(value) = theme.ascii {
            next.ascii = value;
        }
        if let Some(value) = theme.uppercase {
            next.uppercase = value;
        }
        if let Some(value) = theme.rtl {
            next.rtl = value;
        }
        if let Some(value) = theme.border_size {
            next.border.size = value;
        }
        if let Some(value) = &theme.border_color {
            next.border.color = value.clone();
        }
        if let Some(value) = theme.border_radius {
            next.border.radius = value;
        }

        next
    }
}

/// An initials avatar: build it from a config, call [`Avatar::create`] with a name, adjust it with the `set_*`
/// methods, then render it.
///
/// ```
/// use laravel_initials_avatar::{Avatar, AvatarConfig};
///
/// let avatar = Avatar::new(AvatarConfig::default()).create("Joko Widodo");
///
/// assert_eq!(avatar.initials(), "JW");
/// assert!(avatar.to_svg().starts_with("<svg"));
/// ```
///
/// The colors and the font are picked from the name, the same way every time (the sum of the name's bytes modulo
/// the number of choices, as in `laravolt/avatar`), so a user keeps their avatar. An empty name picks at random.
#[derive(Debug, Clone)]
pub struct Avatar {
    config: AvatarConfig,
    base: Resolved,
    current: Resolved,
    theme: Vec<String>,
    generator: Arc<dyn InitialsGenerator>,
    cache: Arc<dyn AvatarCache>,
    name: String,
    font_family: Option<String>,
    background: String,
    foreground: String,
    font: FontSource,
}

impl Default for Avatar {
    fn default() -> Self {
        Self::new(AvatarConfig::default())
    }
}

impl Avatar {
    /// A template avatar. Call [`Avatar::create`] to make one for a name.
    #[must_use]
    pub fn new(config: AvatarConfig) -> Self {
        let base = Resolved::from_config(&config);
        let mut avatar = Self {
            theme: config.theme.clone(),
            current: base.clone(),
            base,
            generator: Arc::new(DefaultGenerator),
            cache: Arc::new(MemoryCache::new()),
            name: String::new(),
            font_family: None,
            background: "#CCCCCC".to_owned(),
            foreground: "#FFFFFF".to_owned(),
            font: FontSource::Embedded,
            config,
        };

        avatar.init_theme();

        avatar
    }

    /// Replace the initials generator.
    #[must_use]
    pub fn set_generator(mut self, generator: Arc<dyn InitialsGenerator>) -> Self {
        self.generator = generator;
        self
    }

    /// Replace the cache used by `to_base64`.
    #[must_use]
    pub fn set_cache(mut self, cache: Arc<dyn AvatarCache>) -> Self {
        self.cache = cache;
        self
    }

    /// A copy of this avatar for `name`. Theme, colors and font are picked again from the name, so settings you
    /// made with `set_*` on the template are replaced by the theme's; call the setters after `create`.
    #[must_use]
    pub fn create(&self, name: impl AsRef<str>) -> Self {
        let mut avatar = self.clone();

        name.as_ref().clone_into(&mut avatar.name);
        avatar.init_theme();

        avatar
    }

    /// Add or replace a named theme.
    #[must_use]
    pub fn add_theme(mut self, name: impl Into<String>, theme: ThemeConfig) -> Self {
        self.config = self.config.with_theme(name, theme);
        self
    }

    /// Switch to one named theme. An unknown name changes nothing.
    #[must_use]
    pub fn set_theme(mut self, name: &str) -> Self {
        if self.config.themes.iter().any(|(existing, _)| existing == name) {
            self.theme = vec![name.to_owned()];
            self.init_theme();
        }

        self
    }

    /// Pick from several themes by name (`"*"` for all).
    #[must_use]
    pub fn set_themes<I, S>(mut self, names: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.theme = names.into_iter().map(Into::into).collect();
        self.init_theme();
        self
    }

    /// The fill color (any CSS color string; `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()` and basic names also work for
    /// PNG).
    #[must_use]
    pub fn set_background(mut self, color: impl Into<String>) -> Self {
        self.background = color.into();
        self
    }

    /// The text color.
    #[must_use]
    pub fn set_foreground(mut self, color: impl Into<String>) -> Self {
        self.foreground = color.into();
        self
    }

    /// Width and height in pixels.
    #[must_use]
    pub fn set_dimension(mut self, width: u32, height: u32) -> Self {
        self.current.width = width;
        self.current.height = height;
        self
    }

    /// A square avatar of `side` pixels.
    #[must_use]
    pub fn set_size(self, side: u32) -> Self {
        self.set_dimension(side, side)
    }

    /// Leave `width` and `height` off the SVG so it scales with its container.
    #[must_use]
    pub fn set_responsive(mut self, responsive: bool) -> Self {
        self.current.responsive = responsive;
        self
    }

    /// Font size in pixels.
    #[must_use]
    pub fn set_font_size(mut self, size: f32) -> Self {
        self.current.font_size = size;
        self
    }

    /// The `font-family` of the SVG text (for web fonts).
    #[must_use]
    pub fn set_font_family(mut self, family: impl Into<String>) -> Self {
        self.font_family = Some(family.into());
        self
    }

    /// Border size, color and corner radius.
    #[must_use]
    pub fn set_border(mut self, size: u32, color: BorderColor, radius: u32) -> Self {
        self.current.border = Border { size, color, radius };
        self
    }

    /// Corner radius of a square avatar.
    #[must_use]
    pub fn set_border_radius(mut self, radius: u32) -> Self {
        self.current.border.radius = radius;
        self
    }

    /// The shape.
    #[must_use]
    pub fn set_shape(mut self, shape: Shape) -> Self {
        self.current.shape = shape;
        self
    }

    /// How many initials to draw.
    #[must_use]
    pub fn set_chars(mut self, chars: usize) -> Self {
        self.current.chars = chars;
        self
    }

    /// Uppercase the initials.
    #[must_use]
    pub fn set_uppercase(mut self, uppercase: bool) -> Self {
        self.current.uppercase = uppercase;
        self
    }

    /// Transliterate the name to ASCII before taking initials.
    #[must_use]
    pub fn set_ascii(mut self, ascii: bool) -> Self {
        self.current.ascii = ascii;
        self
    }

    /// Reverse the initials, for right-to-left scripts.
    #[must_use]
    pub fn set_rtl(mut self, rtl: bool) -> Self {
        self.current.rtl = rtl;
        self
    }

    /// Use this font for PNG output. A [`FontSource::Path`] that is not a file is ignored, like the PHP package
    /// ignores an invalid font file.
    #[must_use]
    pub fn set_font(mut self, font: FontSource) -> Self {
        if let FontSource::Path(path) = &font
            && !path.is_file()
        {
            return self;
        }

        self.font = font;
        self
    }

    /// The name the avatar was created for.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The initials that are drawn.
    #[must_use]
    pub fn initials(&self) -> String {
        self.generator.make(
            &self.name,
            self.current.chars,
            self.current.uppercase,
            self.current.ascii,
            self.current.rtl,
        )
    }

    /// The fill color.
    #[must_use]
    pub fn background(&self) -> &str {
        &self.background
    }

    /// The text color.
    #[must_use]
    pub fn foreground(&self) -> &str {
        &self.foreground
    }

    /// The shape.
    #[must_use]
    pub fn shape(&self) -> Shape {
        self.current.shape
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.current.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.current.height
    }

    /// Font size in pixels.
    #[must_use]
    pub fn font_size(&self) -> f32 {
        self.current.font_size
    }

    /// Number of initials.
    #[must_use]
    pub fn chars(&self) -> usize {
        self.current.chars
    }

    /// The border.
    #[must_use]
    pub fn border(&self) -> &Border {
        &self.current.border
    }

    /// The font used for PNG output.
    #[must_use]
    pub fn font(&self) -> &FontSource {
        &self.font
    }

    /// The color the border resolves to.
    #[must_use]
    pub fn border_color(&self) -> &str {
        match &self.current.border.color {
            BorderColor::Foreground => &self.foreground,
            BorderColor::Background => &self.background,
            BorderColor::Color(color) => color,
        }
    }

    /// The configured cache settings.
    #[must_use]
    pub fn config(&self) -> &AvatarConfig {
        &self.config
    }

    #[cfg(feature = "png")]
    pub(crate) fn cache(&self) -> &Arc<dyn AvatarCache> {
        &self.cache
    }

    /// Theme, then foreground, background and font, all picked from the name.
    fn init_theme(&mut self) {
        let themes = self.resolve_themes();

        if let Some(theme) = self.pick(&themes) {
            self.current = self.base.overlay(theme);
        }

        let current = self.current.clone();

        if let Some(color) = self.pick(&current.foregrounds) {
            self.foreground.clone_from(color);
        }
        if let Some(color) = self.pick(&current.backgrounds) {
            self.background.clone_from(color);
        }
        if let Some(font) = self.pick(&current.fonts).cloned() {
            self.font = match font {
                FontSource::Path(ref path) if !path.is_file() => self.font.clone(),
                other => other,
            };
        }
    }

    /// The themes the avatar may pick from, in definition order, keyed by name like the PHP array.
    fn resolve_themes(&self) -> Vec<ThemeConfig> {
        let mut resolved: Vec<(String, ThemeConfig)> = Vec::new();

        let mut put = |name: &str, theme: ThemeConfig| match resolved.iter_mut().find(|(existing, _)| existing == name)
        {
            Some(slot) => slot.1 = theme,
            None => resolved.push((name.to_owned(), theme)),
        };

        for name in &self.theme {
            if name == "*" {
                for (theme_name, theme) in &self.config.themes {
                    put(theme_name, theme.clone());
                }
            } else {
                let theme = self
                    .config
                    .themes
                    .iter()
                    .find(|(existing, _)| existing == name)
                    .map(|(_, theme)| theme.clone())
                    .unwrap_or_default();

                put(name, theme);
            }
        }

        resolved.into_iter().map(|(_, theme)| theme).collect()
    }

    fn pick<'a, T>(&self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            return None;
        }

        let sum: u64 = if self.name.is_empty() {
            random_letter()
        } else {
            self.name.bytes().map(u64::from).sum()
        };

        items.get(usize::try_from(sum % items.len() as u64).ok()?)
    }

    /// The avatar as an SVG document string.
    #[must_use]
    pub fn to_svg(&self) -> String {
        let width = f64::from(self.current.width);
        let height = f64::from(self.current.height);
        let border = f64::from(self.current.border.size);
        let inner = width - border;
        let border_color = escape_xml(self.border_color());
        let fill = escape_xml(&self.background);

        let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\"");

        if !self.current.responsive {
            let _ = write!(svg, " width=\"{width}\" height=\"{height}\"");
        }

        let _ = write!(svg, " viewBox=\"0 0 {width} {height}\">");

        match self.current.shape {
            Shape::Square => {
                let _ = write!(
                    svg,
                    "<rect x=\"{x}\" y=\"{x}\" width=\"{inner}\" height=\"{side}\" stroke=\"{border_color}\" stroke-width=\"{border}\" rx=\"{radius}\" fill=\"{fill}\" />",
                    x = border / 2.0,
                    side = height - border,
                    radius = self.current.border.radius,
                );
            }
            Shape::Circle => {
                let _ = write!(
                    svg,
                    "<circle cx=\"{cx}\" cy=\"{cy}\" r=\"{r}\" stroke=\"{border_color}\" stroke-width=\"{border}\" fill=\"{fill}\" />",
                    cx = width / 2.0,
                    cy = height / 2.0,
                    r = inner / 2.0,
                );
            }
        }

        let _ = write!(svg, "<text font-size=\"{}", self.current.font_size);

        if let Some(family) = self.font_family.as_deref().filter(|family| !family.is_empty()) {
            let _ = write!(svg, "\" font-family=\"{}", escape_xml(family));
        }

        let _ = write!(
            svg,
            "\" fill=\"{}\" x=\"50%\" y=\"50%\" dy=\".1em\" style=\"line-height:1\" alignment-baseline=\"middle\" text-anchor=\"middle\" dominant-baseline=\"central\">{}</text></svg>",
            escape_xml(&self.foreground),
            escape_xml(&self.initials()),
        );

        svg
    }

    /// The SVG as a `data:image/svg+xml;base64,...` URI, for an `<img src>`.
    #[must_use]
    pub fn to_svg_data_uri(&self) -> String {
        format!("data:image/svg+xml;base64,{}", STANDARD.encode(self.to_svg()))
    }

    /// The Gravatar URL for the name (an email address): SHA-256 of the trimmed, lowercased name, with `s` set to
    /// the width. See <https://docs.gravatar.com/api/avatars/images/> for the parameters.
    #[must_use]
    pub fn to_gravatar(&self) -> String {
        self.to_gravatar_with(std::iter::empty::<(&str, &str)>())
    }

    /// Like [`Avatar::to_gravatar`] with query parameters such as `d`, `r` and `s`. They win over the defaults and
    /// are sorted by key.
    #[must_use]
    pub fn to_gravatar_with<I, K, V>(&self, params: I) -> String
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<String>,
        V: Display,
    {
        let hash = Sha256::digest(self.name.trim().to_lowercase().as_bytes());
        let mut attributes: BTreeMap<String, String> = BTreeMap::new();

        if self.current.width > 0 {
            attributes.insert("s".to_owned(), self.current.width.to_string());
        }

        for (key, value) in params {
            attributes.insert(key.into(), value.to_string());
        }

        let mut url = format!("https://www.gravatar.com/avatar/{hash:x}");

        if !attributes.is_empty() {
            let query: Vec<String> = attributes.iter().map(|(key, value)| format!("{key}={value}")).collect();

            url.push('?');
            url.push_str(&query.join("&"));
        }

        url
    }

    /// The key `to_base64` caches under: the prefix plus a hash of everything that changes the picture.
    #[must_use]
    pub fn cache_key(&self) -> String {
        let font = match &self.font {
            FontSource::Embedded => "embedded".to_owned(),
            FontSource::Path(path) => format!("path:{}", path.display()),
            FontSource::Data(bytes) => format!("data:{:x}", Sha256::digest(bytes)),
        };
        let parts = [
            self.name.clone(),
            self.initials(),
            self.current.shape.to_string(),
            self.current.chars.to_string(),
            font,
            self.current.font_size.to_string(),
            self.current.width.to_string(),
            self.current.height.to_string(),
            self.current.border.size.to_string(),
            self.border_color().to_owned(),
            self.current.border.radius.to_string(),
            self.background.clone(),
            self.foreground.clone(),
            self.font_family.clone().unwrap_or_default(),
        ];
        let hex = format!("{:x}", Sha256::digest(parts.join("\u{1f}").as_bytes()));

        format!("{}{}", self.config.cache.key_prefix, &hex[..32])
    }

    /// A short hash of the visible attributes, used in exported file names.
    #[must_use]
    pub fn content_hash(&self) -> String {
        let text = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}|{}",
            self.name,
            self.current.width,
            self.current.height,
            self.current.font_size,
            self.background,
            self.foreground,
            self.current.shape,
            self.current.border.size,
            self.border_color(),
        );

        format!("{:x}", Sha256::digest(text.as_bytes()))[..8].to_owned()
    }
}

impl fmt::Display for Avatar {
    /// The SVG, so an avatar can be interpolated into a template.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_svg())
    }
}

/// Escape text for XML content or a double-quoted attribute.
fn escape_xml(value: &str) -> String {
    let mut out = String::with_capacity(value.len());

    for c in value.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            other => out.push(other),
        }
    }

    out
}

/// A random ASCII uppercase letter code (65 to 90), for avatars without a name.
fn random_letter() -> u64 {
    65 + RandomState::new().build_hasher().finish() % 26
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> AvatarConfig {
        AvatarConfig {
            backgrounds: vec!["#111111".to_owned(), "#000000".to_owned()],
            foregrounds: vec!["#000000".to_owned(), "#111111".to_owned()],
            theme: Vec::new(),
            themes: Vec::new(),
            ..AvatarConfig::minimal()
        }
    }

    #[test]
    fn colors_are_picked_from_the_byte_sum() {
        // 'A' is 65, odd, so the second entry of each list.
        let avatar = Avatar::new(cfg()).create("A");

        assert_eq!(avatar.background(), "#000000");
        assert_eq!(avatar.foreground(), "#111111");

        let two = Avatar::new(cfg()).create("AA");
        let three = Avatar::new(cfg()).create("AAA");

        assert_eq!(two.background(), "#111111", "130 is even");
        assert_eq!(three.background(), "#000000", "195 is odd");
    }

    #[test]
    fn php_theme_vectors() {
        let config = AvatarConfig {
            theme: vec!["*".to_owned()],
            themes: vec![
                (
                    "dark".to_owned(),
                    ThemeConfig::palette(["#000000", "#111111"], ["#EEEEEE", "#FFFFFF"]),
                ),
                (
                    "light".to_owned(),
                    ThemeConfig::palette(["#FFFFFF", "#EEEEEE"], ["#000000", "#111111"]),
                ),
            ],
            ..AvatarConfig::minimal()
        };
        let avatar = Avatar::new(config).create("Bay");

        // "Bay" is 66 + 97 + 121 = 284: even, so the first theme and the first colors.
        assert_eq!(avatar.background(), "#000000");
        assert_eq!(avatar.foreground(), "#EEEEEE");

        let light = avatar.set_theme("light");

        assert_eq!(light.background(), "#FFFFFF");
        assert_eq!(light.foreground(), "#000000");
    }

    #[test]
    fn an_unknown_theme_changes_nothing() {
        let avatar = Avatar::new(cfg()).create("A");
        let same = avatar.clone().set_theme("zombie");

        assert_eq!(same.background(), avatar.background());
        assert_eq!(same.foreground(), avatar.foreground());
        assert_eq!(
            avatar.clone().set_themes(["satu", "dua"]).background(),
            avatar.background()
        );
    }

    #[test]
    fn setters_apply_after_create() {
        let avatar = Avatar::new(AvatarConfig::default()).create("Bayu Hendra Winata");

        assert_eq!(avatar.initials(), "BH");
        assert_eq!(avatar.clone().set_chars(1).initials(), "B");
        assert_eq!(avatar.set_chars(3).initials(), "BHW");
    }

    #[test]
    fn config_overrides_are_visible() {
        let config = AvatarConfig {
            shape: Shape::Circle,
            width: 200,
            height: 200,
            border: Border {
                size: 1,
                color: BorderColor::Color("#999999".to_owned()),
                radius: 15,
            },
            backgrounds: vec!["#000000".to_owned()],
            foregrounds: vec!["#FFFFFF".to_owned()],
            theme: Vec::new(),
            ..AvatarConfig::minimal()
        };
        let avatar = Avatar::new(config).create("x");

        assert_eq!((avatar.width(), avatar.height()), (200, 200));
        assert_eq!(avatar.border_color(), "#999999");
        assert_eq!(avatar.border().radius, 15);
    }

    #[test]
    fn svg_circle_matches_the_php_markup() {
        let avatar = Avatar::new(AvatarConfig::minimal()).create("Bayu Hendra");

        assert_eq!(
            avatar.to_svg(),
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"100\" height=\"100\" viewBox=\"0 0 100 100\">\
             <circle cx=\"50\" cy=\"50\" r=\"49.5\" stroke=\"#CCCCCC\" stroke-width=\"1\" fill=\"#CCCCCC\" />\
             <text font-size=\"48\" fill=\"#FFFFFF\" x=\"50%\" y=\"50%\" dy=\".1em\" style=\"line-height:1\" alignment-baseline=\"middle\" text-anchor=\"middle\" dominant-baseline=\"central\">BH</text></svg>"
        );
    }

    #[test]
    fn svg_square_responsive_and_font_family() {
        let avatar = Avatar::new(AvatarConfig::minimal())
            .create("Susilo Bambang")
            .set_shape(Shape::Square)
            .set_border(2, BorderColor::Foreground, 8)
            .set_responsive(true)
            .set_font_family("Laravolt");
        let svg = avatar.to_svg();

        assert!(svg.starts_with("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 100 100\">"));
        assert!(svg.contains(
            "<rect x=\"1\" y=\"1\" width=\"98\" height=\"98\" stroke=\"#FFFFFF\" stroke-width=\"2\" rx=\"8\" fill=\"#CCCCCC\" />"
        ));
        assert!(svg.contains("font-size=\"48\" font-family=\"Laravolt\" fill=\"#FFFFFF\""));
    }

    #[test]
    fn svg_escapes_attacker_controlled_text() {
        let avatar = Avatar::new(AvatarConfig::minimal())
            .create("<b>")
            .set_chars(3)
            .set_background("\"><script>")
            .set_font_family("a'b");
        let svg = avatar.to_svg();

        assert!(!svg.contains("<script>"));
        assert!(svg.contains("&lt;b&gt;"));
        assert!(svg.contains("fill=\"&quot;&gt;&lt;script&gt;\""));
        assert!(svg.contains("font-family=\"a&apos;b\""));
    }

    #[test]
    fn gravatar_urls() {
        let avatar = Avatar::new(AvatarConfig::minimal())
            .create("uyab@example.net")
            .set_size(80);

        assert_eq!(
            avatar.to_gravatar(),
            "https://www.gravatar.com/avatar/0c5cbf5a8762d91d930795a6107b2ce5814a6ab26e60c7ec6b75bc81c7dfe3ee?s=80"
        );
        assert_eq!(
            avatar.to_gravatar_with([("d", "identicon"), ("r", "pg"), ("s", "100")]),
            "https://www.gravatar.com/avatar/0c5cbf5a8762d91d930795a6107b2ce5814a6ab26e60c7ec6b75bc81c7dfe3ee?d=identicon&r=pg&s=100"
        );
        assert_eq!(
            Avatar::new(AvatarConfig::minimal())
                .create("  UYAB@Example.NET ")
                .to_gravatar(),
            avatar.clone().set_size(100).to_gravatar()
        );
    }

    #[test]
    fn empty_names_pick_something_valid() {
        let avatar = Avatar::new(AvatarConfig::default()).create("");

        assert!(avatar.background().starts_with('#'));
        assert_eq!(avatar.initials(), "");
    }

    #[test]
    fn cache_key_changes_with_the_picture() {
        let a = Avatar::new(AvatarConfig::default()).create("Citra");
        let b = a.clone().set_size(64);

        assert_ne!(a.cache_key(), b.cache_key());
        assert_ne!(a.cache_key(), a.clone().create("Citra Dewi").cache_key());
        assert_eq!(a.cache_key(), a.clone().cache_key());
        assert!(a.cache_key().starts_with("avatar_"));
        assert_eq!(a.cache_key().len(), "avatar_".len() + 32);
    }

    #[test]
    fn missing_font_paths_are_ignored() {
        let avatar = Avatar::new(AvatarConfig::minimal()).set_font(FontSource::path("/does/not/exist.ttf"));

        assert_eq!(avatar.font(), &FontSource::Embedded);
    }
}
