//! The Laravel Rust integration: boot an application with the provider and resolve the factory.
//!
//! ```shell
//! cargo run --example laravel
//! ```

use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_initials_avatar::{AvatarFactory, AvatarServiceProvider};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(AvatarServiceProvider);
        })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let app = configure().create();
    let factory = app.resolve::<AvatarFactory>().await;
    let avatar = factory.make("Bayu Hendra Winata").set_size(64);

    println!("{}", avatar.to_svg());
    println!("{}", avatar.png_response()?.status());

    Ok(())
}
