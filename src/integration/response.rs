use ::laravel::http::{IntoResponse, Response};

use crate::avatar::Avatar;
use crate::error::Result;

impl Avatar {
    /// Renders the SVG and wraps it in an `image/svg+xml` response, for a handler to return.
    ///
    /// ```ignore
    /// async fn avatar(factory: Inject<AvatarFactory>) -> laravel::Result<Response> {
    ///     Ok(factory.make("Joko Widodo").svg_response())
    /// }
    /// ```
    pub fn svg_response(&self) -> Response {
        self.to_svg()
            .with_header("content-type", "image/svg+xml")
            .with_header("cache-control", self.cache_control())
    }

    /// Renders a PNG and wraps it in an `image/png` response.
    ///
    /// # Errors
    ///
    /// The errors of [`Avatar::png`].
    pub fn png_response(&self) -> Result<Response> {
        Ok(self
            .png()?
            .with_header("content-type", "image/png")
            .with_header("cache-control", self.cache_control()))
    }

    fn cache_control(&self) -> String {
        match self.config().cache.duration {
            Some(duration) if self.config().cache.enabled => format!("public, max-age={}", duration.as_secs()),
            None if self.config().cache.enabled => "public, max-age=31536000, immutable".to_owned(),
            _ => "no-cache".to_owned(),
        }
    }
}
