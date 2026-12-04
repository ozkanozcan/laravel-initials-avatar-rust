//! Initials avatars without any framework.
//!
//! ```shell
//! cargo run --example plain --no-default-features --features png
//! ```

use laravel_initials_avatar::{Avatar, AvatarConfig, BorderColor, Shape};

fn main() -> laravel_initials_avatar::Result<()> {
    let avatar = Avatar::new(AvatarConfig::default()).create("Joko Widodo");

    println!("initials: {}", avatar.initials());
    println!("{}", avatar.to_svg());
    println!("{}", avatar.to_gravatar_with([("d", "identicon"), ("r", "pg")]));

    let png = avatar.to_base64()?;

    println!("png data uri: {} bytes", png.len());

    let square = Avatar::new(AvatarConfig::default())
        .create("özkan özcan")
        .set_shape(Shape::Square)
        .set_border(2, BorderColor::Foreground, 12)
        .set_uppercase(true)
        .set_ascii(true);
    let path = std::env::temp_dir().join("laravel-initials-avatar-example.png");

    square.save(&path)?;

    println!("saved {} ({})", path.display(), square.initials());

    Ok(())
}
