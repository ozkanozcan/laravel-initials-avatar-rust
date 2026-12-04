//! Typed errors for the core.

use std::path::PathBuf;

/// Result type used across the crate.
pub type Result<T, E = Error> = std::result::Result<T, E>;

/// Everything that can go wrong while building an avatar.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The shape name is not `circle` or `square`.
    #[error("Shape [{0}] currently not supported.")]
    UnsupportedShape(String),
    /// A color string could not be read as `#rgb`, `#rrggbb`, `#rrggbbaa`, `rgb()`, `rgba()` or a basic color name.
    #[error("Invalid color [{0}].")]
    InvalidColor(String),
    /// The width or height is zero or larger than the supported maximum.
    #[error("Invalid dimension {width}x{height}: both sides must be between 1 and {max} pixels.")]
    InvalidDimension {
        /// Requested width.
        width: u32,
        /// Requested height.
        height: u32,
        /// Largest supported side.
        max: u32,
    },
    /// The export format is not one of `png`, `jpg`, `jpeg`.
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
    /// A font file could not be read or parsed.
    #[error("Could not load the font {source_name}: {reason}")]
    Font {
        /// Path or label of the font.
        source_name: String,
        /// Why it failed.
        reason: String,
    },
    /// Encoding the image failed.
    #[error("Could not encode the image: {0}")]
    Encode(String),
    /// Writing a file failed.
    #[error("Could not write {path}: {source}")]
    Io {
        /// The file that could not be written.
        path: PathBuf,
        /// The underlying error.
        #[source]
        source: std::io::Error,
    },
    /// The initials generator rejected the input.
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}
