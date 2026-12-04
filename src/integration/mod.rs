//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::Avatar`], [`crate::AvatarConfig`]) never depends on it.

mod config;
mod factory;
mod provider;
#[cfg(feature = "png")]
mod response;
#[cfg(feature = "minijinja")]
mod view;

pub use config::AvatarSettings;
pub use factory::AvatarFactory;
pub use provider::AvatarServiceProvider;
