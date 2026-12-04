//! The core: initials, themes, SVG, Gravatar and the PNG renderer, with no framework.
#![cfg(feature = "png")]

use std::path::PathBuf;
use std::sync::Arc;

use base64::Engine as _;
use laravel_initials_avatar::{
    Avatar, AvatarCache, AvatarConfig, BorderColor, EMBEDDED_FONT, Error, ExportFormat, ExportOptions, FontSource,
    MemoryCache, ResponsiveSize, Shape, SpriteVariation,
};

fn decode(uri: &str) -> (png::OutputInfo, Vec<u8>) {
    let payload = uri.strip_prefix("data:image/png;base64,").expect("a PNG data URI");
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(payload)
        .expect("base64");

    decode_png(&bytes)
}

fn decode_png(bytes: &[u8]) -> (png::OutputInfo, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .expect("a PNG");
    let mut buffer = vec![0; reader.output_buffer_size().expect("size")];
    let info = reader.next_frame(&mut buffer).expect("a frame");

    buffer.truncate(info.buffer_size());

    (info, buffer)
}

fn pixel(info: &png::OutputInfo, data: &[u8], x: u32, y: u32) -> [u8; 4] {
    let start = (y as usize * info.width as usize + x as usize) * 4;

    [data[start], data[start + 1], data[start + 2], data[start + 3]]
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("laravel-initials-avatar-{}-{name}", std::process::id()));

    let _ = std::fs::remove_dir_all(&dir);

    dir
}

fn plain() -> Avatar {
    Avatar::new(AvatarConfig::minimal())
}

#[test]
fn base64_is_a_valid_png_of_the_requested_size() {
    let uri = plain().create("Citra").set_dimension(5, 5).to_base64().unwrap();
    let (info, _) = decode(&uri);

    assert_eq!((info.width, info.height), (5, 5));
    assert_eq!(info.color_type, png::ColorType::Rgba);

    let (info, _) = decode(&plain().create("Citra").to_base64().unwrap());

    assert_eq!((info.width, info.height), (100, 100));
}

#[test]
fn a_circle_is_transparent_in_the_corners_and_filled_in_the_middle() {
    let avatar = plain()
        .create("")
        .set_background("#ff0000")
        .set_border(0, BorderColor::Background, 0);
    let (info, data) = decode_png(&avatar.png().unwrap());

    assert_eq!(pixel(&info, &data, 0, 0)[3], 0);
    assert_eq!(pixel(&info, &data, 99, 99)[3], 0);
    assert_eq!(pixel(&info, &data, 50, 50), [255, 0, 0, 255]);
    assert_eq!(pixel(&info, &data, 50, 2), [255, 0, 0, 255]);
}

#[test]
fn a_square_fills_the_corners_and_draws_the_border() {
    let avatar = plain()
        .create("")
        .set_shape(Shape::Square)
        .set_background("#ff0000")
        .set_border(4, BorderColor::Color("#00ff00".to_owned()), 0);
    let (info, data) = decode_png(&avatar.png().unwrap());

    assert_eq!(pixel(&info, &data, 1, 50), [0, 255, 0, 255], "inside the border");
    assert_eq!(pixel(&info, &data, 50, 98), [0, 255, 0, 255]);
    assert_eq!(pixel(&info, &data, 50, 50), [255, 0, 0, 255]);
    assert_eq!(
        pixel(&info, &data, 0, 0),
        [0, 255, 0, 255],
        "no radius keeps the corner"
    );
}

#[test]
fn a_radius_rounds_the_square() {
    let avatar = plain()
        .create("")
        .set_shape(Shape::Square)
        .set_background("#ff0000")
        .set_border(0, BorderColor::Background, 30);
    let (info, data) = decode_png(&avatar.png().unwrap());

    assert_eq!(pixel(&info, &data, 0, 0)[3], 0);
    assert_eq!(pixel(&info, &data, 50, 0)[3], 255);
}

#[test]
fn the_border_color_can_follow_the_foreground() {
    let avatar = plain()
        .create("")
        .set_background("#000000")
        .set_foreground("#0000ff")
        .set_border(6, BorderColor::Foreground, 0);
    let (info, data) = decode_png(&avatar.png().unwrap());

    assert_eq!(pixel(&info, &data, 50, 2), [0, 0, 255, 255]);
    assert_eq!(pixel(&info, &data, 50, 50), [0, 0, 0, 255]);
}

fn bright_pixels(info: &png::OutputInfo, data: &[u8]) -> Vec<(u32, u32)> {
    let mut found = Vec::new();

    for y in 0..info.height {
        for x in 0..info.width {
            let [r, g, b, a] = pixel(info, data, x, y);

            if a == 255 && r > 200 && g > 200 && b > 200 {
                found.push((x, y));
            }
        }
    }

    found
}

#[test]
fn initials_are_drawn_in_the_foreground_and_centered() {
    let avatar = plain()
        .create("Bayu Hendra")
        .set_background("#000000")
        .set_foreground("#ffffff")
        .set_size(200)
        .set_font_size(96.0);
    let (info, data) = decode_png(&avatar.png().unwrap());
    let text = bright_pixels(&info, &data);

    assert!(text.len() > 300, "the glyphs cover pixels, got {}", text.len());

    let (min_x, max_x) = (
        text.iter().map(|p| p.0).min().unwrap(),
        text.iter().map(|p| p.0).max().unwrap(),
    );
    let (min_y, max_y) = (
        text.iter().map(|p| p.1).min().unwrap(),
        text.iter().map(|p| p.1).max().unwrap(),
    );

    assert!(
        (i64::from(min_x) + i64::from(max_x) - 199).abs() <= 3,
        "horizontally centered: {min_x}..{max_x}"
    );
    assert!(
        (i64::from(min_y) + i64::from(max_y) - 199).abs() <= 3,
        "vertically centered: {min_y}..{max_y}"
    );
}

#[test]
fn no_initials_means_no_text() {
    let avatar = plain()
        .create("   ")
        .set_background("#000000")
        .set_foreground("#ffffff");
    let (info, data) = decode_png(&avatar.png().unwrap());

    assert!(bright_pixels(&info, &data).is_empty());
}

#[test]
fn turkish_cyrillic_and_greek_initials_have_glyphs() {
    for name in ["Çağrı Şen", "Иван Петров", "Αλέξης Παπά", "Łukasz Żółć"] {
        let avatar = plain()
            .create(name)
            .set_background("#000000")
            .set_foreground("#ffffff")
            .set_uppercase(false);
        let (info, data) = decode_png(&avatar.png().unwrap());

        assert!(bright_pixels(&info, &data).len() > 100, "{name}");
    }
}

#[test]
fn rtl_text_does_not_break_rendering() {
    let avatar = plain().create("عبدالله عبدالعزيز").set_rtl(true);

    assert_eq!(avatar.initials(), "عع");
    assert!(
        avatar.png().is_ok(),
        "missing glyphs fall back to the font's notdef box"
    );
}

#[test]
fn a_font_from_bytes_matches_the_embedded_one() {
    let embedded = plain().create("Ab").png().unwrap();
    let data = plain()
        .create("Ab")
        .set_font(FontSource::data(EMBEDDED_FONT.to_vec()))
        .png()
        .unwrap();

    assert_eq!(embedded, data);
}

#[test]
fn a_broken_font_is_a_typed_error() {
    let error = plain()
        .create("Ab")
        .set_font(FontSource::data(vec![1, 2, 3]))
        .png()
        .unwrap_err();

    assert!(matches!(error, Error::Font { .. }), "{error}");
}

#[test]
fn bad_colors_and_sizes_are_typed_errors() {
    assert!(matches!(
        plain().create("A").set_background("nope").png(),
        Err(Error::InvalidColor(_))
    ));
    assert!(matches!(
        plain().create("A").set_dimension(0, 10).png(),
        Err(Error::InvalidDimension { .. })
    ));
    assert!(matches!(
        plain().create("A").set_dimension(10, 5000).png(),
        Err(Error::InvalidDimension { .. })
    ));
}

#[test]
fn base64_uses_the_cache() {
    let cache = Arc::new(MemoryCache::new());
    let avatar = Avatar::new(AvatarConfig::default())
        .set_cache(cache.clone())
        .create("Citra");

    let first = avatar.to_base64().unwrap();

    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get(&avatar.cache_key()).as_deref(), Some(first.as_str()));
    assert_eq!(avatar.to_base64().unwrap(), first);

    // A different avatar gets its own entry.
    avatar.create("Dewi").to_base64().unwrap();

    assert_eq!(cache.len(), 2);
}

#[test]
fn a_cached_value_that_is_not_a_png_is_ignored() {
    let cache = Arc::new(MemoryCache::new());
    let avatar = Avatar::new(AvatarConfig::default())
        .set_cache(cache.clone())
        .create("Citra");

    cache.put(&avatar.cache_key(), "O:8:\"DataUri\":0:{}".to_owned(), None);

    assert!(avatar.to_base64().unwrap().starts_with("data:image/png;base64,iVBOR"));
}

#[test]
fn a_disabled_cache_stores_nothing() {
    let cache = Arc::new(MemoryCache::new());
    let mut config = AvatarConfig::default();

    config.cache.enabled = false;

    Avatar::new(config)
        .set_cache(cache.clone())
        .create("Citra")
        .to_base64()
        .unwrap();

    assert!(cache.is_empty());
}

#[test]
fn save_writes_png_and_jpeg_by_extension() {
    let dir = temp_dir("save");
    let avatar = Avatar::new(AvatarConfig::default()).create("Susilo Bambang Yudhoyono");

    avatar.save(dir.join("nested/sample.png")).unwrap();
    avatar.save_with_quality(dir.join("sample.jpg"), 100).unwrap();

    let png = std::fs::read(dir.join("nested/sample.png")).unwrap();
    let jpg = std::fs::read(dir.join("sample.jpg")).unwrap();

    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&jpg[..2], &[0xff, 0xd8]);

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn export_responsive_sizes_names_files_by_size() {
    let dir = temp_dir("responsive");
    let avatar = Avatar::new(AvatarConfig::default()).create("Bayu Hendra");
    let exported = avatar
        .export_responsive_sizes(
            dir.join("bayu.png"),
            &[
                ("small", ResponsiveSize::square(32)),
                (
                    "wide",
                    ResponsiveSize {
                        width: 64,
                        height: Some(48),
                        font_size: Some(20.0),
                    },
                ),
            ],
            ExportFormat::Png,
        )
        .unwrap();

    assert_eq!(exported.len(), 2);
    assert!(exported[0].1.ends_with("bayu_small.png"));

    let (info, _) = decode_png(&std::fs::read(&exported[1].1).unwrap());

    assert_eq!((info.width, info.height), (64, 48));
    assert_eq!(avatar.width(), 100, "the avatar is untouched");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bulk_export_writes_one_file_per_name() {
    let dir = temp_dir("bulk");
    let avatar = Avatar::new(AvatarConfig::default());
    let exported = avatar
        .bulk_export(
            ["Ada Lovelace", "a/b:c"],
            &dir,
            ExportFormat::Png,
            &ExportOptions::default(),
        )
        .unwrap();

    assert_eq!(exported.len(), 2);

    for (_, path) in &exported {
        assert!(path.is_file(), "{}", path.display());
    }

    let file = exported[1].1.file_name().unwrap().to_string_lossy().into_owned();

    assert!(file.starts_with("a_b_c_") && file.ends_with(".png"), "{file}");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn the_same_name_always_gets_the_same_avatar() {
    let first = Avatar::new(AvatarConfig::default()).create("Joko Widodo");
    let second = Avatar::new(AvatarConfig::default()).create("Joko Widodo");

    assert_eq!(first.background(), second.background());
    assert_eq!(first.png().unwrap(), second.png().unwrap());
}

#[test]
fn themes_change_the_palette() {
    let avatar = Avatar::new(AvatarConfig::default()).create("Joko Widodo");
    let gray = avatar.clone().set_theme("grayscale-dark");

    assert!(["#2d3748", "#4a5568", "#718096"].contains(&gray.background()));
    assert_eq!(gray.foreground(), "#e2e8f0");
    assert_eq!(avatar.set_theme("pastel").foreground(), "#FFF");
}

#[test]
fn webp_export_writes_a_riff_file() {
    let dir = temp_dir("webp");
    let avatar = Avatar::new(AvatarConfig::default()).create("Ada Lovelace");

    avatar.save(dir.join("ada.webp")).unwrap();

    let bytes = std::fs::read(dir.join("ada.webp")).unwrap();

    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..12], b"WEBP");

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_sprite_sheet_tiles_the_variations() {
    let dir = temp_dir("sprite");
    let avatar = plain().create("").set_size(20);
    let sheet = avatar
        .export_sprite_sheet(
            &[
                SpriteVariation {
                    background: Some("#ff0000".to_owned()),
                    shape: Some(Shape::Square),
                    ..SpriteVariation::default()
                },
                SpriteVariation {
                    background: Some("#0000ff".to_owned()),
                    shape: Some(Shape::Square),
                    ..SpriteVariation::default()
                },
            ],
            dir.join("sprite.png"),
            ExportFormat::Png,
            &ExportOptions::default(),
        )
        .unwrap();

    assert_eq!((sheet.width(), sheet.height()), (40, 20));
    assert_eq!(sheet.pixel(10, 10), Some([255, 0, 0, 255]));
    assert_eq!(sheet.pixel(30, 10), Some([0, 0, 255, 255]));
    assert!(dir.join("sprite.png").is_file());

    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_placeholder_is_a_small_blurred_png() {
    let avatar = Avatar::new(AvatarConfig::default()).create("Ada Lovelace");
    let uri = avatar.to_placeholder(32, 32).unwrap();
    let (info, data) = decode(&uri);

    assert_eq!((info.width, info.height), (32, 32));
    assert!(
        pixel(&info, &data, 0, 0)[3] < 40,
        "the corner of the circle stays almost transparent"
    );
    assert_eq!(avatar.width(), 100);
}

#[test]
fn blur_keeps_flat_colors_and_softens_edges() {
    let avatar = plain()
        .create("")
        .set_shape(Shape::Square)
        .set_background("#ff0000")
        .set_size(40);
    let image = avatar.render().unwrap().blurred(3);
    let center = image.pixel(20, 20).unwrap();

    assert_eq!(center, [255, 0, 0, 255]);

    let edge = image.pixel(0, 20).unwrap();

    assert!(edge[3] > 0 && edge[3] < 255, "the edge fades: {edge:?}");
    assert_eq!(&edge[..3], &[255, 0, 0], "premultiplied blur keeps the color");
}
