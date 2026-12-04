//! Saving avatars to files: formats, responsive sizes and bulk export.

use std::fs;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use crate::avatar::Avatar;
use crate::config::Shape;
use crate::error::{Error, Result};
use crate::render::Image;

/// An output format. WebP output is lossless (the PHP package can also write lossy WebP).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ExportFormat {
    /// PNG, lossless with alpha (the default).
    #[default]
    Png,
    /// JPEG, needs the `jpeg` feature. Transparent areas become white.
    Jpeg,
    /// Lossless WebP, needs the `webp` feature.
    WebP,
}

impl ExportFormat {
    /// The file extension: `png` or `jpg`.
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::WebP => "webp",
        }
    }

    /// The format a file name asks for, `Png` when the extension is missing or unknown.
    #[must_use]
    pub fn from_path(path: &Path) -> Self {
        match path.extension().and_then(|extension| extension.to_str()) {
            Some(extension) if extension.eq_ignore_ascii_case("jpg") || extension.eq_ignore_ascii_case("jpeg") => {
                Self::Jpeg
            }
            Some(extension) if extension.eq_ignore_ascii_case("webp") => Self::WebP,
            _ => Self::Png,
        }
    }
}

impl FromStr for ExportFormat {
    type Err = Error;

    fn from_str(value: &str) -> Result<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "png" => Ok(Self::Png),
            "jpg" | "jpeg" => Ok(Self::Jpeg),
            "webp" => Ok(Self::WebP),
            other => Err(Error::UnsupportedFormat(other.to_owned())),
        }
    }
}

/// How one avatar of a sprite sheet differs from the avatar the sheet is made from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SpriteVariation {
    /// Fill color.
    pub background: Option<String>,
    /// Text color.
    pub foreground: Option<String>,
    /// Shape.
    pub shape: Option<Shape>,
}

/// Format-specific encoder options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExportOptions {
    /// JPEG quality, 1 to 100.
    pub quality: u8,
    /// Progressive JPEG.
    pub progressive: bool,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            quality: 90,
            progressive: true,
        }
    }
}

/// One entry of [`Avatar::export_responsive_sizes`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ResponsiveSize {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels, the width when `None`.
    pub height: Option<u32>,
    /// Font size, 37.5% of the width when `None`.
    pub font_size: Option<f32>,
}

impl ResponsiveSize {
    /// A square size with the automatic font size.
    #[must_use]
    pub const fn square(side: u32) -> Self {
        Self {
            width: side,
            height: None,
            font_size: None,
        }
    }
}

/// Make a name safe for a file name: unsafe characters become `_`, runs collapse, ends are trimmed and the result
/// is cut to 100 characters.
#[must_use]
pub fn sanitize_filename(name: &str) -> String {
    let replaced: String = name
        .chars()
        .map(|c| {
            if "/\\:*?\"<>|".contains(c) || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    let mut collapsed = String::with_capacity(replaced.len());

    for c in replaced.chars() {
        if c == '_' && collapsed.ends_with('_') {
            continue;
        }

        collapsed.push(c);
    }

    collapsed.trim_matches('_').chars().take(100).collect()
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        fs::create_dir_all(parent).map_err(|source| Error::Io {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    fs::write(path, bytes).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

impl Avatar {
    /// Encode the avatar in `format`.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::render`] and the encoder. [`Error::UnsupportedFormat`] for JPEG without the `jpeg`
    /// feature.
    pub fn encode(&self, format: ExportFormat, options: &ExportOptions) -> Result<Vec<u8>> {
        let image = self.render()?;

        encode_image(&image, format, options)
    }

    /// Save the avatar. `.jpg` and `.jpeg` write a JPEG, `.webp` a WebP, anything else a PNG. Missing directories are created.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::render`], the encoder and [`Error::Io`].
    pub fn save(&self, path: impl AsRef<Path>) -> Result<Image> {
        let path = path.as_ref();

        self.export_image(path, ExportFormat::from_path(path), &ExportOptions::default())
    }

    /// Like [`Avatar::save`] with a JPEG quality (the `quality` argument of the PHP `save`).
    ///
    /// # Errors
    ///
    /// See [`Avatar::save`].
    pub fn save_with_quality(&self, path: impl AsRef<Path>, quality: u8) -> Result<Image> {
        let path = path.as_ref();

        self.export_image(
            path,
            ExportFormat::from_path(path),
            &ExportOptions {
                quality,
                ..ExportOptions::default()
            },
        )
    }

    /// Render and write to `path` in the given format, whatever the extension says.
    ///
    /// # Errors
    ///
    /// See [`Avatar::save`].
    pub fn export_image(&self, path: impl AsRef<Path>, format: ExportFormat, options: &ExportOptions) -> Result<Image> {
        let image = self.render()?;

        write(path.as_ref(), &encode_image(&image, format, options)?)?;

        Ok(image)
    }

    /// Export one file per size, named `<stem>_<size name>.<extension>` next to `base_path`. The avatar itself is
    /// not changed.
    ///
    /// # Errors
    ///
    /// See [`Avatar::save`].
    pub fn export_responsive_sizes(
        &self,
        base_path: impl AsRef<Path>,
        sizes: &[(&str, ResponsiveSize)],
        format: ExportFormat,
    ) -> Result<Vec<(String, PathBuf)>> {
        let base = base_path.as_ref();
        let stem = base.file_stem().and_then(|stem| stem.to_str()).unwrap_or("avatar");
        let mut exported = Vec::with_capacity(sizes.len());

        for (label, size) in sizes {
            let height = size.height.unwrap_or(size.width);
            let font_size = size.font_size.unwrap_or_else(|| (size.width as f32 * 0.375).floor());
            let file = format!("{stem}_{label}.{}", format.extension());
            let path = base.with_file_name(file);

            self.clone()
                .set_dimension(size.width, height)
                .set_font_size(font_size)
                .export_image(&path, format, &ExportOptions::default())?;

            exported.push(((*label).to_owned(), path));
        }

        Ok(exported)
    }

    /// Write the avatar and its variations side by side into one image (`exportSpriteSheet`). The avatar itself is
    /// not changed; every cell is as large as the avatar.
    ///
    /// # Errors
    ///
    /// See [`Avatar::save`].
    pub fn export_sprite_sheet(
        &self,
        variations: &[SpriteVariation],
        path: impl AsRef<Path>,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<Image> {
        let mut cells = Vec::with_capacity(variations.len());

        for variation in variations {
            let mut avatar = self.clone();

            if let Some(color) = &variation.background {
                avatar = avatar.set_background(color.clone());
            }

            if let Some(color) = &variation.foreground {
                avatar = avatar.set_foreground(color.clone());
            }

            if let Some(shape) = variation.shape {
                avatar = avatar.set_shape(shape);
            }

            cells.push(avatar.render()?);
        }

        let sheet = Image::sprite_sheet(&cells);

        write(path.as_ref(), &encode_image(&sheet, format, options)?)?;

        Ok(sheet)
    }

    /// Export an avatar for each name into `directory`, as `<sanitized name>_<content hash>.<extension>`.
    ///
    /// # Errors
    ///
    /// See [`Avatar::save`].
    pub fn bulk_export<I, S>(
        &self,
        names: I,
        directory: impl AsRef<Path>,
        format: ExportFormat,
        options: &ExportOptions,
    ) -> Result<Vec<(String, PathBuf)>>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let directory = directory.as_ref();
        let mut exported = Vec::new();

        fs::create_dir_all(directory).map_err(|source| Error::Io {
            path: directory.to_path_buf(),
            source,
        })?;

        for name in names {
            let name = name.as_ref();
            let avatar = self.create(name);
            let file = format!(
                "{}_{}.{}",
                sanitize_filename(name),
                avatar.content_hash(),
                format.extension()
            );
            let path = directory.join(file);

            avatar.export_image(&path, format, options)?;
            exported.push((name.to_owned(), path));
        }

        Ok(exported)
    }
}

fn encode_image(image: &Image, format: ExportFormat, options: &ExportOptions) -> Result<Vec<u8>> {
    match format {
        ExportFormat::Png => image.to_png(),
        #[cfg(feature = "jpeg")]
        ExportFormat::Jpeg => image.to_jpeg(options.quality, options.progressive),
        #[cfg(not(feature = "jpeg"))]
        ExportFormat::Jpeg => {
            let _ = options;

            Err(Error::UnsupportedFormat("jpeg (enable the `jpeg` feature)".to_owned()))
        }
        #[cfg(feature = "webp")]
        ExportFormat::WebP => image.to_webp(),
        #[cfg(not(feature = "webp"))]
        ExportFormat::WebP => Err(Error::UnsupportedFormat("webp (enable the `webp` feature)".to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_like_the_php_package() {
        assert_eq!(sanitize_filename("a/b\\c:d*e?f\"g<h>i|j"), "a_b_c_d_e_f_g_h_i_j");
        assert_eq!(sanitize_filename("__a___b__"), "a_b");
        assert_eq!(sanitize_filename(&"x".repeat(150)).len(), 100);
        assert_eq!(sanitize_filename("Özkan Özcan"), "Özkan Özcan");
    }

    #[test]
    fn formats_parse() {
        assert_eq!("PNG".parse::<ExportFormat>().unwrap(), ExportFormat::Png);
        assert_eq!("jpeg".parse::<ExportFormat>().unwrap(), ExportFormat::Jpeg);
        assert!("bmp".parse::<ExportFormat>().is_err());
        assert_eq!(ExportFormat::from_path(Path::new("a/b.JPG")), ExportFormat::Jpeg);
        assert_eq!(ExportFormat::from_path(Path::new("a/b")), ExportFormat::Png);
    }
}
