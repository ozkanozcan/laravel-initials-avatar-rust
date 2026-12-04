//! The PNG renderer: anti-aliased shapes, a border and centered initials, drawn without a graphics library.

use std::io::Cursor;

use ab_glyph::{Font, FontArc, FontVec, Glyph, GlyphId, PxScale, ScaleFont, point};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

use crate::avatar::Avatar;
use crate::color::Color;
use crate::config::Shape;
use crate::error::{Error, Result};
use crate::font::{EMBEDDED_FONT, FontSource};

/// The largest side of a rendered image, in pixels (a 4096 square is 64 MiB of RGBA).
pub const MAX_SIDE: u32 = 4096;

/// A rendered avatar: 8-bit RGBA pixels, row by row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Image {
    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// The raw RGBA bytes.
    #[must_use]
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// One pixel as `[r, g, b, a]`, or `None` outside the image.
    #[must_use]
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let start = (y as usize * self.width as usize + x as usize) * 4;

        self.rgba.get(start..start + 4)?.try_into().ok()
    }

    /// Encode as PNG.
    ///
    /// # Errors
    ///
    /// [`Error::Encode`] when the encoder fails.
    pub fn to_png(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut encoder = png::Encoder::new(Cursor::new(&mut out), self.width, self.height);

        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);

        let mut writer = encoder
            .write_header()
            .map_err(|error| Error::Encode(error.to_string()))?;

        writer
            .write_image_data(&self.rgba)
            .map_err(|error| Error::Encode(error.to_string()))?;
        writer.finish().map_err(|error| Error::Encode(error.to_string()))?;

        Ok(out)
    }

    /// Encode as PNG and wrap in a `data:image/png;base64,...` URI.
    ///
    /// # Errors
    ///
    /// [`Error::Encode`] when the encoder fails.
    pub fn to_data_uri(&self) -> Result<String> {
        Ok(format!("data:image/png;base64,{}", STANDARD.encode(self.to_png()?)))
    }

    /// Encode as JPEG. JPEG has no alpha channel, so transparent areas are flattened onto white.
    ///
    /// # Errors
    ///
    /// [`Error::Encode`] when the encoder fails.
    #[cfg(feature = "jpeg")]
    pub fn to_jpeg(&self, quality: u8, progressive: bool) -> Result<Vec<u8>> {
        let mut rgb = Vec::with_capacity(self.rgba.len() / 4 * 3);

        for pixel in self.rgba.as_chunks::<4>().0 {
            let alpha = u32::from(pixel[3]);

            for channel in &pixel[..3] {
                let blended = (u32::from(*channel) * alpha + 255 * (255 - alpha) + 127) / 255;

                rgb.push(u8::try_from(blended.min(255)).unwrap_or(255));
            }
        }

        let width = u16::try_from(self.width).map_err(|error| Error::Encode(error.to_string()))?;
        let height = u16::try_from(self.height).map_err(|error| Error::Encode(error.to_string()))?;
        let mut out = Vec::new();
        let mut encoder = jpeg_encoder::Encoder::new(&mut out, quality.clamp(1, 100));

        encoder.set_progressive(progressive);
        encoder
            .encode(&rgb, width, height, jpeg_encoder::ColorType::Rgb)
            .map_err(|error| Error::Encode(error.to_string()))?;

        Ok(out)
    }
}

impl Image {
    /// Encode as lossless WebP.
    ///
    /// # Errors
    ///
    /// [`Error::Encode`] when the encoder fails.
    #[cfg(feature = "webp")]
    pub fn to_webp(&self) -> Result<Vec<u8>> {
        let mut out = Vec::new();

        image_webp::WebPEncoder::new(&mut out)
            .encode(&self.rgba, self.width, self.height, image_webp::ColorType::Rgba8)
            .map_err(|error| Error::Encode(error.to_string()))?;

        Ok(out)
    }

    /// Place images side by side, top aligned, on a transparent canvas as high as the tallest one.
    #[must_use]
    pub fn sprite_sheet(images: &[Self]) -> Self {
        let width: u32 = images.iter().map(|image| image.width).sum();
        let height = images.iter().map(|image| image.height).max().unwrap_or(0);
        let mut rgba = vec![0_u8; width as usize * height as usize * 4];
        let mut left = 0_usize;

        for image in images {
            let row = image.width as usize * 4;

            for y in 0..image.height as usize {
                let from = y * row;
                let to = (y * width as usize + left) * 4;

                if let (Some(source), Some(target)) = (image.rgba.get(from..from + row), rgba.get_mut(to..to + row)) {
                    target.copy_from_slice(source);
                }
            }

            left += image.width as usize;
        }

        Self { width, height, rgba }
    }

    /// A box blur with the given radius in pixels, applied three times (close to a Gaussian). Used for placeholders.
    #[must_use]
    pub fn blurred(&self, radius: u32) -> Self {
        if radius == 0 || self.width == 0 || self.height == 0 {
            return self.clone();
        }

        let (width, height) = (self.width as usize, self.height as usize);
        let radius = radius as usize;
        // Premultiplied floats, so transparent pixels do not bleed their color.
        let mut data: Vec<f32> = self
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| {
                let alpha = f32::from(pixel[3]) / 255.0;

                [
                    f32::from(pixel[0]) * alpha,
                    f32::from(pixel[1]) * alpha,
                    f32::from(pixel[2]) * alpha,
                    alpha,
                ]
            })
            .collect();

        for _ in 0..3 {
            data = box_blur(&data, width, height, radius, true);
            data = box_blur(&data, width, height, radius, false);
        }

        let rgba = data
            .as_chunks::<4>()
            .0
            .iter()
            .flat_map(|pixel| {
                let alpha = pixel[3];
                let channel = |value: f32| {
                    if alpha > 0.0 {
                        (value / alpha).round().clamp(0.0, 255.0) as u8
                    } else {
                        0
                    }
                };

                [
                    channel(pixel[0]),
                    channel(pixel[1]),
                    channel(pixel[2]),
                    (alpha * 255.0).round().clamp(0.0, 255.0) as u8,
                ]
            })
            .collect();

        Self {
            width: self.width,
            height: self.height,
            rgba,
        }
    }
}

/// One pass of a box blur along rows (`horizontal`) or columns. Pixels outside the image count as transparent.
fn box_blur(data: &[f32], width: usize, height: usize, radius: usize, horizontal: bool) -> Vec<f32> {
    let mut out = vec![0.0_f32; data.len()];
    let (lines, length) = if horizontal { (height, width) } else { (width, height) };
    let window = (radius * 2 + 1) as f32;

    for line in 0..lines {
        let index = |position: usize| {
            if horizontal {
                (line * width + position) * 4
            } else {
                (position * width + line) * 4
            }
        };

        for channel in 0..4 {
            let mut sum = 0.0_f32;

            for position in 0..=radius.min(length.saturating_sub(1)) {
                sum += data.get(index(position) + channel).copied().unwrap_or(0.0);
            }

            for position in 0..length {
                if let Some(slot) = out.get_mut(index(position) + channel) {
                    *slot = sum / window;
                }

                let entering = position + radius + 1;

                if entering < length {
                    sum += data.get(index(entering) + channel).copied().unwrap_or(0.0);
                }

                if position >= radius {
                    sum -= data.get(index(position - radius) + channel).copied().unwrap_or(0.0);
                }
            }
        }
    }

    out
}

impl Avatar {
    /// Draw the avatar into RGBA pixels (the `getImageObject` of the PHP package).
    ///
    /// # Errors
    ///
    /// [`Error::InvalidDimension`] for a side of zero or above [`MAX_SIDE`], [`Error::InvalidColor`] for a color
    /// the renderer cannot read, [`Error::Font`] when the font cannot be loaded.
    pub fn render(&self) -> Result<Image> {
        let (width, height) = (self.width(), self.height());

        if width == 0 || height == 0 || width > MAX_SIDE || height > MAX_SIDE {
            return Err(Error::InvalidDimension {
                width,
                height,
                max: MAX_SIDE,
            });
        }

        let background: Color = self.background().parse()?;
        let foreground: Color = self.foreground().parse()?;
        let border: Color = self.border_color().parse()?;
        let mut rgba = vec![0_u8; width as usize * height as usize * 4];

        draw_shape(&mut rgba, self, background, border);

        let initials = self.initials();

        if !initials.trim().is_empty() {
            let font = load_font(self.font())?;

            draw_text(
                &mut rgba,
                (width, height),
                &initials,
                &font,
                self.font_size(),
                foreground,
            );
        }

        Ok(Image { width, height, rgba })
    }

    /// A small blurred PNG data URI for lazy loading (`toPlaceholder` of the PHP package): the avatar at
    /// `width` x `height` with a quarter of the width as font size.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::render`] and [`Image::to_data_uri`].
    pub fn to_placeholder(&self, width: u32, height: u32) -> Result<String> {
        self.clone()
            .set_dimension(width, height)
            .set_font_size(width as f32 / 4.0)
            .render()?
            .blurred((width.min(height) / 12).max(1))
            .to_data_uri()
    }

    /// The avatar as PNG bytes.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::render`] and [`Image::to_png`].
    pub fn png(&self) -> Result<Vec<u8>> {
        self.render()?.to_png()
    }

    /// The avatar as a `data:image/png;base64,...` URI for an `<img src>`. The result is cached in the avatar's
    /// cache (a process-local [`MemoryCache`](crate::MemoryCache) unless you replaced it) when the config enables
    /// caching.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::png`].
    pub fn to_base64(&self) -> Result<String> {
        let cache = &self.config().cache;

        if !cache.enabled || cache.duration.is_some_and(|duration| duration.is_zero()) {
            return self.render()?.to_data_uri();
        }

        let key = self.cache_key();

        // Only trust values that look like a PNG data URI.
        if let Some(hit) = self
            .cache()
            .get(&key)
            .filter(|value| value.starts_with("data:image/png;base64,"))
        {
            return Ok(hit);
        }

        let uri = self.render()?.to_data_uri()?;

        self.cache().put(&key, uri.clone(), cache.duration);

        Ok(uri)
    }
}

fn load_font(source: &FontSource) -> Result<FontArc> {
    let font_error = |reason: String| Error::Font {
        source_name: source.label(),
        reason,
    };

    match source {
        FontSource::Embedded => FontArc::try_from_slice(EMBEDDED_FONT).map_err(|error| font_error(error.to_string())),
        FontSource::Path(path) => {
            let bytes = std::fs::read(path).map_err(|error| font_error(error.to_string()))?;

            FontVec::try_from_vec(bytes)
                .map(FontArc::new)
                .map_err(|error| font_error(error.to_string()))
        }
        FontSource::Data(bytes) => FontVec::try_from_vec(bytes.to_vec())
            .map(FontArc::new)
            .map_err(|error| font_error(error.to_string())),
    }
}

/// Source-over compositing of `src` (straight alpha, `coverage` scales it) onto the pixel at `index`.
fn blend(rgba: &mut [u8], index: usize, src: Color, coverage: f32) {
    let Some(pixel) = rgba.get_mut(index..index + 4) else {
        return;
    };

    let src_alpha = f32::from(src.a) / 255.0 * coverage.clamp(0.0, 1.0);

    if src_alpha <= 0.0 {
        return;
    }

    let dst_alpha = f32::from(pixel[3]) / 255.0;
    let out_alpha = src_alpha + dst_alpha * (1.0 - src_alpha);
    let channels = [src.r, src.g, src.b];

    for (slot, source) in pixel.iter_mut().zip(channels) {
        let blended = (f32::from(source) * src_alpha + f32::from(*slot) * dst_alpha * (1.0 - src_alpha)) / out_alpha;

        *slot = blended.round().clamp(0.0, 255.0) as u8;
    }

    pixel[3] = (out_alpha * 255.0).round().clamp(0.0, 255.0) as u8;
}

/// Signed distance from `(px, py)` to the edge of a rounded box centered at the origin. Negative inside.
fn rounded_box_distance(px: f32, py: f32, half_width: f32, half_height: f32, radius: f32) -> f32 {
    let qx = px.abs() - (half_width - radius);
    let qy = py.abs() - (half_height - radius);

    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}

/// Coverage of a pixel by a shape given its signed distance: 1 well inside, 0 well outside, a ramp at the edge.
fn coverage(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn draw_shape(rgba: &mut [u8], avatar: &Avatar, background: Color, border_color: Color) {
    let (width, height) = (avatar.width() as f32, avatar.height() as f32);
    let border = avatar.border().size as f32;
    let half = border / 2.0;
    let (cx, cy) = (width / 2.0, height / 2.0);
    // The fill box: the avatar minus the border, which is drawn centered on its edge (like an SVG stroke).
    let (half_width, half_height) = (((width - border) / 2.0).max(0.0), ((height - border) / 2.0).max(0.0));
    let circle = avatar.shape() == Shape::Circle;
    let radius = if circle {
        half_width
    } else {
        (avatar.border().radius as f32).min(half_width).min(half_height)
    };

    // Signed distance to the box grown by `grow` (negative shrinks). A circle is a box with the full radius.
    let distance = |dx: f32, dy: f32, grow: f32| -> f32 {
        let (hw, hh) = (half_width + grow, half_height + grow);

        if circle {
            dx.hypot(dy) - (radius + grow)
        } else if radius > 0.0 {
            rounded_box_distance(dx, dy, hw, hh, (radius + grow).max(0.0).min(hw).min(hh))
        } else {
            rounded_box_distance(dx, dy, hw, hh, 0.0)
        }
    };

    for y in 0..avatar.height() {
        for x in 0..avatar.width() {
            let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
            let index = (y as usize * avatar.width() as usize + x as usize) * 4;

            blend(rgba, index, background, coverage(distance(dx, dy, 0.0)));

            if border > 0.0 {
                let outer = coverage(distance(dx, dy, half));
                let inner = if half_width - half > 0.0 && half_height - half > 0.0 {
                    coverage(distance(dx, dy, -half))
                } else {
                    0.0
                };

                blend(rgba, index, border_color, outer * (1.0 - inner));
            }
        }
    }
}

fn draw_text(rgba: &mut [u8], (width, height): (u32, u32), text: &str, font: &FontArc, size: f32, color: Color) {
    if size <= 0.0 {
        return;
    }

    let scale = PxScale::from(size);
    let scaled = font.as_scaled(scale);
    let mut caret = 0.0_f32;
    let mut previous: Option<GlyphId> = None;
    let mut placed: Vec<(GlyphId, f32)> = Vec::new();

    for character in text.chars() {
        let id = font.glyph_id(character);

        if let Some(before) = previous {
            caret += scaled.kern(before, id);
        }

        placed.push((id, caret));
        caret += scaled.h_advance(id);
        previous = Some(id);
    }

    let (mut min_x, mut min_y, mut max_x, mut max_y) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);

    for (id, x) in &placed {
        let glyph = Glyph {
            id: *id,
            scale,
            position: point(*x, 0.0),
        };

        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();

            min_x = min_x.min(bounds.min.x);
            min_y = min_y.min(bounds.min.y);
            max_x = max_x.max(bounds.max.x);
            max_y = max_y.max(bounds.max.y);
        }
    }

    if min_x > max_x || min_y > max_y {
        return;
    }

    // Center the ink box on the image center.
    let shift_x = width as f32 / 2.0 - (min_x + max_x) / 2.0;
    let shift_y = height as f32 / 2.0 - (min_y + max_y) / 2.0;

    for (id, x) in placed {
        let glyph = Glyph {
            id,
            scale,
            position: point(x + shift_x, shift_y),
        };

        let Some(outlined) = font.outline_glyph(glyph) else {
            continue;
        };
        let bounds = outlined.px_bounds();
        let (origin_x, origin_y) = (bounds.min.x as i64, bounds.min.y as i64);

        outlined.draw(|gx, gy, coverage| {
            let (px, py) = (origin_x + i64::from(gx), origin_y + i64::from(gy));

            if px < 0 || py < 0 || px >= i64::from(width) || py >= i64::from(height) {
                return;
            }

            blend(rgba, (py as usize * width as usize + px as usize) * 4, color, coverage);
        });
    }
}
