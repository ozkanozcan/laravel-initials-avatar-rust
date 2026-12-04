//! The Laravel Rust integration: provider, config section, container, responses, cache and view functions.
#![cfg(feature = "laravel")]

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_initials_avatar::{AvatarFactory, AvatarServiceProvider, AvatarSettings, BorderColor, Shape};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(AvatarServiceProvider);
        })
}

fn create() -> Application {
    configure().create()
}

#[laravel::test]
async fn the_config_section_has_the_documented_defaults() {
    let app = configure().create();
    let section = app.config().section::<AvatarSettings>().clone();

    assert_eq!(section.shape, Shape::Circle);
    assert_eq!((section.width, section.height), (100, 100));
    assert_eq!(section.chars, 2);
    assert!((section.font_size - 48.0).abs() < f32::EPSILON);
    assert_eq!(section.border_size, 1);
    assert_eq!(section.border_color, BorderColor::Background);
    assert_eq!(section.themes.len(), 4);
    assert_eq!(section.cache_duration, 86400);

    let config = section.avatar_config();

    assert_eq!(config.backgrounds.len(), 15);
    assert_eq!(config.theme, ["colorful"]);
    assert!(config.cache.enabled);
}

#[laravel::test]
async fn the_config_section_reads_the_environment() {
    let app = configure()
        .with_envs([
            ("AVATAR_SHAPE", "square"),
            ("AVATAR_WIDTH", "64"),
            ("AVATAR_HEIGHT", "48"),
            ("AVATAR_CHARS", "3"),
            ("AVATAR_FONT_SIZE", "20.5"),
            ("AVATAR_UPPERCASE", "true"),
            ("AVATAR_BACKGROUNDS", "#111111, #222222"),
            ("AVATAR_FOREGROUNDS", "#eeeeee"),
            ("AVATAR_BORDER_SIZE", "3"),
            ("AVATAR_BORDER_COLOR", "foreground"),
            ("AVATAR_THEME", "pastel,grayscale-dark"),
            ("AVATAR_CACHE_DURATION", "0"),
        ])
        .create();
    let config = app.config().section::<AvatarSettings>().avatar_config();

    assert_eq!(config.shape, Shape::Square);
    assert_eq!((config.width, config.height), (64, 48));
    assert_eq!(config.chars, 3);
    assert!((config.font_size - 20.5).abs() < f32::EPSILON);
    assert!(config.uppercase);
    assert_eq!(config.backgrounds, ["#111111", "#222222"]);
    assert_eq!(config.foregrounds, ["#eeeeee"]);
    assert_eq!(config.border.size, 3);
    assert_eq!(config.border.color, BorderColor::Foreground);
    assert_eq!(config.theme, ["pastel", "grayscale-dark"]);
    assert!(!config.cache.enabled, "a duration of 0 disables the cache");
}

#[laravel::test(app = create)]
async fn the_factory_is_resolved_and_applies_the_config(app: Application) -> laravel::Result<()> {
    let factory = app.resolve::<AvatarFactory>().await;
    let avatar = factory.make("Bayu Hendra Winata");

    assert_eq!(avatar.initials(), "BH");
    assert!(avatar.to_svg().contains("width=\"100\" height=\"100\""));
    assert!(factory.make("x").set_size(32).to_svg().contains("width=\"32\""));

    Ok(())
}

async fn body(response: laravel::http::Response) -> laravel::Result<Vec<u8>> {
    let bytes = axum::body::to_bytes(response.into_http().into_body(), usize::MAX)
        .await
        .map_err(|error| laravel::Error::from(std::io::Error::other(error)))?;

    Ok(bytes.to_vec())
}

#[laravel::test(app = create)]
async fn the_svg_response_has_the_right_headers_and_body(app: Application) -> laravel::Result<()> {
    let factory = app.resolve::<AvatarFactory>().await;
    let response = factory.make("Joko Widodo").svg_response();

    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["content-type"], "image/svg+xml");
    assert_eq!(response.headers()["cache-control"], "public, max-age=86400");
    assert!(body(response).await?.starts_with(b"<svg"));

    Ok(())
}

#[laravel::test(app = create)]
async fn the_png_response_has_the_right_headers_and_body(app: Application) -> laravel::Result<()> {
    let factory = app.resolve::<AvatarFactory>().await;
    let response = factory.make("Joko Widodo").png_response()?;

    assert_eq!(response.headers()["content-type"], "image/png");
    assert_eq!(&body(response).await?[..8], b"\x89PNG\r\n\x1a\n");

    Ok(())
}

#[laravel::test(app = create)]
async fn base64_goes_through_the_framework_cache(app: Application) -> laravel::Result<()> {
    let factory = app.resolve::<AvatarFactory>().await;
    let avatar = factory.make("Citra");
    let first = factory.base64(&avatar).await?;

    assert!(first.starts_with("data:image/png;base64,"));

    let cached: Option<String> = laravel::cache::get(&avatar.cache_key()).await?;

    assert_eq!(cached.as_deref(), Some(first.as_str()));
    assert_eq!(factory.base64(&avatar).await?, first);

    Ok(())
}

fn without_cache() -> Application {
    configure().with_envs([("AVATAR_CACHE_ENABLED", "false")]).create()
}

#[laravel::test(app = without_cache)]
async fn a_disabled_cache_is_not_written(app: Application) -> laravel::Result<()> {
    let factory = app.resolve::<AvatarFactory>().await;
    let avatar = factory.make("Citra");

    factory.base64(&avatar).await?;

    let cached: Option<String> = laravel::cache::get(&avatar.cache_key()).await?;

    assert_eq!(cached, None);

    Ok(())
}

#[cfg(feature = "minijinja")]
mod views {
    use super::*;
    use laravel::view::view;

    fn with_views() -> Application {
        configure()
            .with_views(|views, _| {
                views.namespace("av", concat!(env!("CARGO_MANIFEST_DIR"), "/tests/views"));
            })
            .create()
    }

    #[laravel::test(app = with_views)]
    async fn the_view_functions_render(app: Application) -> laravel::Result<()> {
        let _ = &app;
        let html = view("av::demo", ()).render()?.into_string();

        assert!(
            html.contains("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"48\" height=\"48\""),
            "{html}"
        );
        assert!(html.contains("<rect "), "the square shape applies");
        assert!(html.contains("fill=\"#112233\""));
        assert!(html.contains(">BH</text>"));
        assert!(!html.contains("&lt;svg"), "the inline SVG is not escaped");
        assert!(html.contains("<img src=\"data:image/svg+xml;base64,"));
        assert!(html.contains("<img src=\"data:image/png;base64,"));
        assert!(html.contains(
            "https://www.gravatar.com/avatar/0c5cbf5a8762d91d930795a6107b2ce5814a6ab26e60c7ec6b75bc81c7dfe3ee?d=identicon&amp;s=80"
        ), "{html}");

        Ok(())
    }

    #[laravel::test(app = with_views)]
    async fn a_bad_argument_fails_the_render(app: Application) -> laravel::Result<()> {
        let _ = &app;

        assert!(view("av::broken", ()).render().is_err());

        Ok(())
    }
}
