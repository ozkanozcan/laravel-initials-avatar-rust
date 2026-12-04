use std::time::Duration;

use crate::avatar::Avatar;
use crate::config::AvatarConfig;

/// Ten years, the lifetime of "forever" in a cache that needs a ttl.
const FOREVER: Duration = Duration::from_secs(10 * 365 * 24 * 60 * 60);

/// Hands out [`Avatar`]s that start from the `avatar` config section.
///
/// Resolve it with `Inject<AvatarFactory>` or `laravel::resolve::<AvatarFactory>().await?`.
#[derive(Debug, Clone)]
pub struct AvatarFactory {
    template: Avatar,
}

impl AvatarFactory {
    /// A factory for the given settings.
    #[must_use]
    pub fn new(config: AvatarConfig) -> Self {
        Self {
            template: Avatar::new(config),
        }
    }

    /// A factory whose avatars start from `template` (use it to set a generator or a cache).
    #[must_use]
    pub const fn from_template(template: Avatar) -> Self {
        Self { template }
    }

    /// The `Avatar::create` of the PHP facade: an avatar for `name` with the configured defaults.
    #[must_use]
    pub fn make(&self, name: impl AsRef<str>) -> Avatar {
        self.template.create(name)
    }

    /// The PNG data URI of an avatar, cached in the framework's default cache store for the configured duration.
    ///
    /// `Avatar::to_base64` caches in memory; this method shares the result across processes with Redis or the
    /// database cache. Call it inside the application (a handler, a job, a test with an `Application`).
    ///
    /// # Errors
    ///
    /// The render errors, or a cache failure.
    #[cfg(feature = "png")]
    pub async fn base64(&self, avatar: &Avatar) -> ::laravel::Result<String> {
        let cache = &avatar.config().cache;

        if !cache.enabled || cache.duration.is_some_and(|duration| duration.is_zero()) {
            return Ok(avatar.render()?.to_data_uri()?);
        }

        let ttl = cache.duration.unwrap_or(FOREVER);

        ::laravel::cache::remember(&avatar.cache_key(), ttl, || async {
            Ok(avatar.render()?.to_data_uri()?)
        })
        .await
    }
}

#[cfg(not(feature = "png"))]
const _: Duration = FOREVER;
