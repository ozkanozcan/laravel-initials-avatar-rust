# laravel-initials-avatar

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Initials avatars for [Laravel Rust](https://laravel.com/rust): turn a name or an email address into a PNG, an SVG or a
Gravatar URL. The Laravel Rust counterpart of [laravolt/avatar](https://github.com/laravolt/avatar) (created by Bayu
Hendra Winata and the Laravolt contributors, MIT licensed), with the same config keys, themes and color picking. The
core works without the framework.

A community package, not an official Laravel package.

> **Beta notice.** Laravel Rust (`laravel-rust` 0.1.x and 0.2.x) is in beta and its API may change before 1.0. All framework
> code in this crate lives in the `integration` module behind the `laravel` feature, so a framework change only
> touches that layer. The avatar builder and the renderer do not depend on the framework.

## Installation

```shell
cargo add laravel-initials-avatar
```

Without Laravel Rust (SVG, initials and Gravatar only, the smallest build):

```shell
cargo add laravel-initials-avatar --no-default-features
```

Add `--features png` for PNG rendering, `jpeg` and `webp` for those export formats.

## Register the provider

Laravel Rust has no package auto-discovery. Add the provider in `src/app.rs`:

```rust
use laravel::Application;
use laravel_initials_avatar::AvatarServiceProvider;

Application::configure().with_providers(|providers| {
    providers.add(AvatarServiceProvider);
})
```

The provider registers the `avatar` config section, an `AvatarFactory` singleton and the view functions.

## Configuration

Defaults come from the environment. The PHP package keeps them in `config/laravolt/avatar.php`; here they are
`AVATAR_*` variables, and the nested themes are code.

| Variable | Default | Meaning |
| --- | --- | --- |
| `AVATAR_SHAPE` | `circle` | `circle` or `square`. |
| `AVATAR_WIDTH` / `AVATAR_HEIGHT` | `100` | Pixels. |
| `AVATAR_RESPONSIVE` | `false` | Leave `width` and `height` off the SVG. |
| `AVATAR_CHARS` | `2` | Number of initials. A one word name uses its first N characters. |
| `AVATAR_FONT_SIZE` | `48` | Pixels. |
| `AVATAR_UPPERCASE` | `false` | Uppercase the initials. |
| `AVATAR_ASCII` | `false` | Transliterate the name to ASCII first. |
| `AVATAR_RTL` | `false` | Reverse the initials for right-to-left scripts. |
| `AVATAR_FONTS` | bundled font | Comma-separated font files for PNG. One is picked from the name. |
| `AVATAR_FOREGROUNDS` | `#FFFFFF` | Comma-separated text colors. |
| `AVATAR_BACKGROUNDS` | 15 Material colors | Comma-separated fill colors. |
| `AVATAR_BORDER_SIZE` | `1` | Pixels. |
| `AVATAR_BORDER_COLOR` | `background` | `foreground`, `background` or a color. |
| `AVATAR_BORDER_RADIUS` | `0` | Corner radius of square avatars. |
| `AVATAR_THEME` | `colorful` | Comma-separated theme names, or `*` for all. |
| `AVATAR_CACHE_ENABLED` | `true` | Cache `to_base64` output. |
| `AVATAR_CACHE_PREFIX` | `avatar_` | Cache key prefix. |
| `AVATAR_CACHE_DURATION` | `86400` | Seconds. `0` disables caching. |
| `AVATAR_CACHE_FOREVER` | `false` | Cache without expiry. |

Themes (`grayscale-light`, `grayscale-dark`, `colorful`, `pastel` by default) live in the section's `themes` list.
Add your own in `src/app.rs`:

```rust
use laravel_initials_avatar::{AvatarSettings, ThemeConfig};

config.section_mut::<AvatarSettings>().themes.push((
    "brand".to_owned(),
    ThemeConfig::palette(["#0f766e", "#1d4ed8"], ["#ffffff"]),
));
```

## Usage in Laravel Rust

`AvatarFactory::make` is the `Avatar::create` of the PHP facade:

```rust
use laravel::container::Inject;
use laravel::http::Response;
use laravel_initials_avatar::AvatarFactory;

async fn avatar(factory: Inject<AvatarFactory>) -> laravel::Result<Response> {
    Ok(factory.make("Joko Widodo").png_response()?)
}

async fn avatar_svg(factory: Inject<AvatarFactory>) -> Response {
    factory.make("Joko Widodo").set_size(64).svg_response()
}
```

`png_response` sends `image/png`, `svg_response` sends `image/svg+xml`, both with a `cache-control` header from the
cache duration. `factory.base64(&avatar).await?` returns the PNG data URI through the framework cache (Redis, the
database, ...) instead of the in-memory cache of `Avatar::to_base64`.

In a MiniJinja view (the `minijinja` feature, on by default):

```html
{{ avatar(user.name, size=48, shape="square") }}
<img src="{{ avatar_uri(user.name, theme="pastel") }}" alt="">
<img src="{{ avatar_base64(user.name, size=64) }}" alt="">
<img src="{{ avatar_gravatar(user.email, size=80, d="identicon") }}" alt="">
```

`avatar` inlines the `<svg>` unescaped, `avatar_uri` returns an SVG `data:` URI, `avatar_base64` a PNG `data:` URI,
`avatar_gravatar` a Gravatar URL (other keyword arguments such as `d` and `r` become query parameters). Keyword
arguments for the first three: `size`, `width`, `height`, `shape`, `chars`, `font_size`, `theme`, `background`,
`foreground`, `border_size`, `border_color`, `border_radius`, `uppercase`, `ascii`, `rtl`, `responsive`,
`font_family`. A bad value fails the render.

## Usage in plain Rust

```rust
use laravel_initials_avatar::{Avatar, AvatarConfig, BorderColor, Shape};

let avatar = Avatar::new(AvatarConfig::default()).create("Joko Widodo");

avatar.initials();            // "JW"
avatar.to_svg();              // <svg ...>
avatar.to_base64()?;          // data:image/png;base64,...
avatar.to_gravatar();         // https://www.gravatar.com/avatar/<sha256>?s=100
avatar.save("joko.png")?;     // .jpg and .webp work too

let square = avatar
    .set_shape(Shape::Square)
    .set_border(2, BorderColor::Foreground, 12)
    .set_uppercase(true);
```

`Avatar::create` picks the theme, colors and font from the name (the sum of its bytes modulo the number of choices,
the rule of the PHP package), so a user always gets the same avatar. Call the `set_*` methods after `create`.

### PHP to Rust

| PHP | Rust |
| --- | --- |
| `Avatar::create($name)` | `factory.make(name)` or `avatar.create(name)` |
| `->toBase64()` | `.to_base64()?` |
| `->toSvg()` | `.to_svg()` |
| `->toGravatar($params)` | `.to_gravatar()` or `.to_gravatar_with([("d", "identicon")])` |
| `->save($path, $quality)` | `.save(path)?` or `.save_with_quality(path, quality)?` |
| `->getInitial()` | `.initials()` |
| `->getImageObject()` | `.render()?` (an `Image` with RGBA pixels, `to_png`, `to_jpeg`, `to_webp`) |
| `->setTheme('pastel')` | `.set_theme("pastel")` |
| `->setDimension(w, h)` | `.set_dimension(w, h)` |
| `->setFontFamily('X')` | `.set_font_family("X")` |
| `->setResponsive()` | `.set_responsive(true)` |
| `->setBorder(size, color, radius)` | `.set_border(size, BorderColor::..., radius)` |
| `->exportImage(...)`, `exportResponsiveSizes`, `bulkExport`, `exportSpriteSheet` | `export_image`, `export_responsive_sizes`, `bulk_export`, `export_sprite_sheet` |
| `->setGenerator($generator)` | `.set_generator(Arc::new(MyGenerator))` with `InitialsGenerator` |

### Fonts and scripts

The PNG renderer bundles Open Sans Bold (Latin, Latin Extended, Greek, Cyrillic; SIL OFL 1.1). For other scripts such
as Arabic, Hebrew or CJK, give it a font that has the glyphs: `FontSource::path("fonts/Scheherazade-Regular.ttf")` or
`FontSource::data(bytes)` with `set_font`, or `AVATAR_FONTS`. Glyphs are placed one by one without shaping, as the PHP
package does with GD; combine `rtl` with a font for right-to-left names. SVG output draws text in the viewer's font.

## Coverage of the PHP package

Estimated coverage of `laravolt/avatar` 7.x: **about 80%** (24 of 29 counted features, see below). Not applicable
items are left out of the count.

| Feature | Status |
| --- | --- |
| `create`, `toBase64` with cache, `toSvg`, `toGravatar`, `save`, `getInitial` | done |
| Shapes `circle` and `square`, width, height, responsive SVG | done |
| Chars, font size, uppercase, ascii, rtl, border size, color and radius | done |
| Backgrounds and foregrounds picked from the name | done |
| Fonts list, `setFont`, `setFontFamily` | done (one bundled font instead of two, see below) |
| Themes: named, `*`, `addTheme`, `setTheme` | done |
| Custom initials generator | done (`InitialsGenerator`) |
| Cache `enabled`, `key_prefix`, `duration` | done |
| Config file | done as `AVATAR_*` variables; themes in code |
| Service provider and facade | done (`AvatarServiceProvider`, `AvatarFactory`) |
| HTTP response of an image | done (`png_response`, `svg_response`) |
| `getImageObject` | partial: returns this crate's `Image`, not an Intervention object |
| `exportImage` png and jpg and webp, `exportResponsiveSizes`, `bulkExport` | done (WebP is lossless only) |
| `exportSpriteSheet`, `toPlaceholder` | done |
| Config `generator` class name | partial: set the generator in code |
| `exportWithWatermark` | not done |
| Export stats and options getters | not done |
| HD config (`hd`, `export`, `performance` sections) | not done |
| Storage optimization (`storeOptimized`, cleanup, quotas, metrics) | not done |
| `HDAvatar` API payloads and health check | not done |
| `driver` (`gd` or `imagick`), Lumen provider | not applicable |
| View functions, `AvatarSettings`, `ThemeConfig` | extra (not in the PHP package) |

Differences on purpose: the bundled font is Open Sans Bold (OFL) and the PHP package's second font (`rockwell.ttf`)
is not bundled, so the default `fonts` list has one entry. Initials ignore extra whitespace (`"A  B"` is `AB`,
`"Ann "` is `An`). `uppercase` uses Unicode rules, not ASCII only. A circle on a non-square canvas is centered in the
height too.

## Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `png` | yes | PNG rendering, `to_base64`, `save`, exports, through [`ab_glyph`](https://crates.io/crates/ab_glyph) and [`png`](https://crates.io/crates/png). |
| `jpeg` | yes | JPEG export through [`jpeg-encoder`](https://crates.io/crates/jpeg-encoder). |
| `webp` | yes | Lossless WebP export through [`image-webp`](https://crates.io/crates/image-webp). |
| `laravel` | yes | Config section, provider, factory, response helpers. |
| `minijinja` | yes | The view functions (needs `laravel`). |

## Testing

```shell
cargo test
cargo test --no-default-features
```

Tests decode the generated PNGs and check shapes, borders, text placement and caching. The integration tests boot a
testing `Application` with the provider. No external service is used.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-initials-avatar-rust): I reply within one working day.

## License

MIT. See [LICENSE](LICENSE). The API mirrors `laravolt/avatar` (MIT, Copyright (c) 2016 Laravolt); its notice is in
[NOTICE](NOTICE). The bundled font is Open Sans, SIL Open Font License 1.1 ([fonts/OFL.txt](fonts/OFL.txt)).
