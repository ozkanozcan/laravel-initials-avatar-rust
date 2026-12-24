# Changelog

All notable changes to this project are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project follows
[Semantic Versioning](https://semver.org/) (0.x releases may change the API between minor versions).

## [0.1.4] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.1 to 0.4 (`laravel-rust = ">=0.1, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.1.3] - 2026-12-18

### Changed

- The `laravel` feature now accepts Laravel Rust 0.4 as well as 0.1 to 0.3 (`laravel-rust = ">=0.1, <0.5"`). No
  code changes; the package builds and its tests pass on 0.4.

## [0.1.2] - 2026-12-09

### Changed

- The `laravel` feature now accepts Laravel Rust 0.3 as well as 0.1 and 0.2 (`laravel-rust = ">=0.1, <0.4"`). No
  code changes; the package builds and its tests pass on 0.3.

## [0.1.1] - 2026-12-05

### Changed

- The `laravel` feature now accepts Laravel Rust 0.2 as well as 0.1 (`laravel-rust = ">=0.1, <0.3"`). No code
  changes; the package builds and its tests pass on both lines.

## [0.1.0] - 2026-12-03

### Added

- `Avatar` and `AvatarConfig`: the config keys of `laravolt/avatar` (`shape`, `chars`, `width`, `height`, `responsive`,
  `fontSize`, `ascii`, `uppercase`, `rtl`, `fonts`, `foregrounds`, `backgrounds`, `border`, `theme`, `themes`, `cache`)
  as typed values, with the four built-in themes.
- `create`, the `set_*` setters, themes (`set_theme`, `set_themes`, `add_theme`) and colors and fonts picked from the
  name with the same byte-sum rule as the PHP package.
- `to_svg`, `to_svg_data_uri`, `to_gravatar`, `to_gravatar_with` (SHA-256 URL), `to_base64` (PNG data URI with a
  cache), `render`, `png`, `to_placeholder`.
- A PNG renderer without a graphics library: anti-aliased circle and square, border, rounded corners, centered
  initials, an embedded Open Sans Bold subset (OFL) and custom fonts from a path or bytes.
- Export: `save`, `save_with_quality`, `export_image` (PNG, JPEG, lossless WebP), `export_responsive_sizes`,
  `bulk_export`, `export_sprite_sheet`.
- `InitialsGenerator` and `DefaultGenerator` (emails, one or many words, ASCII transliteration, uppercase, RTL).
- `AvatarCache` and `MemoryCache`.
- The `laravel` feature: `AvatarSettings` config section (`AVATAR_*`), `AvatarServiceProvider`, `AvatarFactory` with a
  framework-cache `base64`, `svg_response` and `png_response`, and the `avatar`, `avatar_uri`, `avatar_base64` and
  `avatar_gravatar` view functions.
- NOTICE with the `laravolt/avatar` copyright and license text and the Open Sans font license.
