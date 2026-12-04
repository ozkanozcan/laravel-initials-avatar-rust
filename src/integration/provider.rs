use ::laravel::config::{Config, Env};
use ::laravel::container::Registrar;
use ::laravel::foundation::ServiceProvider;

use crate::integration::config::AvatarSettings;
use crate::integration::factory::AvatarFactory;

/// Registers the `avatar` config section, the [`AvatarFactory`] singleton and, with the `minijinja` feature, the
/// `avatar(..)`, `avatar_uri(..)`, `avatar_base64(..)` and `avatar_gravatar(..)` view functions.
///
/// ```ignore
/// Application::configure().with_providers(|providers| {
///     providers.add(laravel_initials_avatar::AvatarServiceProvider);
/// })
/// ```
#[derive(Debug, Clone, Copy, Default)]
pub struct AvatarServiceProvider;

impl ServiceProvider for AvatarServiceProvider {
    fn config(&self, config: &mut Config, env: &Env) {
        config.discover(env!("CARGO_CRATE_NAME"), env);
    }

    fn register(&self, app: &mut Registrar) {
        #[cfg(feature = "minijinja")]
        {
            let template = crate::avatar::Avatar::new(app.config().section::<AvatarSettings>().avatar_config());

            app.views()
                .minijinja(move |environment| crate::integration::view::install(environment, &template));
        }

        app.singleton(async |app| {
            let settings = app.config().section::<AvatarSettings>();

            Ok(AvatarFactory::new(settings.avatar_config()))
        });
    }
}
