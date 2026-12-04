use ::laravel::view::minijinja::value::Kwargs;
use ::laravel::view::minijinja::{Environment, Error as ViewError, ErrorKind, Value};

use crate::avatar::Avatar;
use crate::config::{BorderColor, Shape};
use crate::error::Error;

/// Adds the avatar functions to a view environment. All take the name first and accept the keyword arguments
/// `size`, `width`, `height`, `shape`, `chars`, `font_size`, `theme`, `background`, `foreground`, `border_size`,
/// `border_color`, `border_radius`, `uppercase`, `ascii`, `rtl`, `responsive` and `font_family`:
///
/// ```text
/// {{ avatar(user.name, size=48, shape="square") }}
/// <img src="{{ avatar_uri(user.name, theme="pastel") }}" alt="">
/// <img src="{{ avatar_base64(user.name, size=64) }}" alt="">
/// <img src="{{ avatar_gravatar(user.email, size=80, d="identicon") }}" alt="">
/// ```
pub(crate) fn install(environment: &mut Environment<'static>, template: &Avatar) {
    let inline = template.clone();
    environment.add_function("avatar", move |name: String, kwargs: Kwargs| {
        let avatar = configure(&inline, &name, &kwargs)?;

        kwargs.assert_all_used()?;

        Ok(Value::from_safe_string(avatar.to_svg()))
    });

    let uri = template.clone();
    environment.add_function("avatar_uri", move |name: String, kwargs: Kwargs| {
        let avatar = configure(&uri, &name, &kwargs)?;

        kwargs.assert_all_used()?;

        Ok(Value::from(avatar.to_svg_data_uri()))
    });

    #[cfg(feature = "png")]
    {
        let base64 = template.clone();
        environment.add_function("avatar_base64", move |name: String, kwargs: Kwargs| {
            let avatar = configure(&base64, &name, &kwargs)?;

            kwargs.assert_all_used()?;

            avatar.to_base64().map(Value::from).map_err(failed)
        });
    }

    let gravatar = template.clone();
    environment.add_function("avatar_gravatar", move |name: String, kwargs: Kwargs| {
        let mut avatar = gravatar.create(&name);
        let mut params: Vec<(String, String)> = Vec::new();

        for key in kwargs.args().map(str::to_owned).collect::<Vec<_>>() {
            let value: Value = kwargs.get(&key)?;

            match key.as_str() {
                "size" | "width" => {
                    let side: u32 = u32::try_from(value.as_i64().unwrap_or_default()).unwrap_or_default();

                    avatar = avatar.set_dimension(side, side);
                }
                _ => params.push((key, value.to_string())),
            }
        }

        Ok(avatar.to_gravatar_with(params))
    });
}

fn configure(template: &Avatar, name: &str, kwargs: &Kwargs) -> Result<Avatar, ViewError> {
    let mut avatar = template.create(name);

    if let Some(theme) = kwargs.get::<Option<String>>("theme")? {
        avatar = avatar.set_theme(&theme);
    }

    if let Some(shape) = kwargs.get::<Option<String>>("shape")? {
        avatar = avatar.set_shape(shape.parse::<Shape>().map_err(failed)?);
    }

    if let Some(chars) = kwargs.get::<Option<usize>>("chars")? {
        avatar = avatar.set_chars(chars);
    }

    let size = kwargs.get::<Option<u32>>("size")?;
    let width = kwargs.get::<Option<u32>>("width")?.or(size).unwrap_or(avatar.width());
    let height = kwargs.get::<Option<u32>>("height")?.or(size).unwrap_or(avatar.height());

    avatar = avatar.set_dimension(width, height);

    if let Some(font_size) = kwargs.get::<Option<f32>>("font_size")? {
        avatar = avatar.set_font_size(font_size);
    } else if size.is_some() {
        // Keep the text in proportion when only the size changes.
        avatar = avatar.set_font_size((width as f32 * 0.48).floor());
    }

    if let Some(color) = kwargs.get::<Option<String>>("background")? {
        avatar = avatar.set_background(color);
    }

    if let Some(color) = kwargs.get::<Option<String>>("foreground")? {
        avatar = avatar.set_foreground(color);
    }

    let border = avatar.border().clone();
    let border_size = kwargs.get::<Option<u32>>("border_size")?.unwrap_or(border.size);
    let border_radius = kwargs.get::<Option<u32>>("border_radius")?.unwrap_or(border.radius);
    let border_color = match kwargs.get::<Option<String>>("border_color")? {
        Some(color) => color.parse::<BorderColor>().unwrap_or_default(),
        None => border.color,
    };

    avatar = avatar.set_border(border_size, border_color, border_radius);

    if let Some(value) = kwargs.get::<Option<bool>>("uppercase")? {
        avatar = avatar.set_uppercase(value);
    }

    if let Some(value) = kwargs.get::<Option<bool>>("ascii")? {
        avatar = avatar.set_ascii(value);
    }

    if let Some(value) = kwargs.get::<Option<bool>>("rtl")? {
        avatar = avatar.set_rtl(value);
    }

    if let Some(value) = kwargs.get::<Option<bool>>("responsive")? {
        avatar = avatar.set_responsive(value);
    }

    if let Some(family) = kwargs.get::<Option<String>>("font_family")? {
        avatar = avatar.set_font_family(family);
    }

    Ok(avatar)
}

fn failed(error: Error) -> ViewError {
    ViewError::new(ErrorKind::InvalidOperation, error.to_string())
}
