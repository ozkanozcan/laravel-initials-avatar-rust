//! Initials avatars for [Laravel Rust](https://laravel.com/rust): turn a name or an email address into an avatar as
//! PNG, SVG or a Gravatar URL.
//!
//! The crate has two layers:
//!
//! - The **core** ([`Avatar`], [`AvatarConfig`], [`DefaultGenerator`], [`Error`]) does not depend on any framework
//!   and compiles with `--no-default-features`. SVG, initials and Gravatar work without any image library; the
//!   `png` feature adds PNG rendering and `jpeg` adds JPEG export.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: a config section, the
//!   [`AvatarServiceProvider`], the [`AvatarFactory`], response helpers and MiniJinja view functions.
//!
//! ```
//! use laravel_initials_avatar::{Avatar, AvatarConfig, Shape};
//!
//! let avatar = Avatar::new(AvatarConfig::default()).create("Bayu Hendra").set_shape(Shape::Square);
//!
//! assert_eq!(avatar.initials(), "BH");
//! assert!(avatar.to_svg().contains("<rect"));
//! ```
//!
//! This is the Rust counterpart of `laravolt/avatar`.

mod avatar;
mod cache;
mod color;
mod config;
mod error;
mod font;
mod generator;

#[cfg(feature = "png")]
mod export;
#[cfg(feature = "png")]
mod render;

#[cfg(feature = "laravel")]
pub mod integration;

pub use avatar::Avatar;
pub use cache::{AvatarCache, MemoryCache};
pub use color::Color;
pub use config::{
    AvatarConfig, Border, BorderColor, COLORFUL, CacheConfig, PASTEL, Shape, ThemeConfig, builtin_themes,
};
pub use error::{Error, Result};
pub use font::{EMBEDDED_FONT, FontSource};
pub use generator::{DefaultGenerator, InitialsGenerator};

#[cfg(feature = "png")]
pub use export::{ExportFormat, ExportOptions, ResponsiveSize, SpriteVariation, sanitize_filename};
#[cfg(feature = "png")]
pub use render::{Image, MAX_SIDE};

#[cfg(feature = "laravel")]
pub use integration::{AvatarFactory, AvatarServiceProvider, AvatarSettings};
