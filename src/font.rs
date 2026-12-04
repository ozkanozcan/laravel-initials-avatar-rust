//! Font sources for the raster renderer.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

/// The Open Sans Bold subset bundled with the crate (SIL Open Font License 1.1, see `fonts/OFL.txt`). It covers
/// Latin, Latin Extended, Greek and Cyrillic.
pub const EMBEDDED_FONT: &[u8] = include_bytes!("../fonts/OpenSans-Bold.ttf");

/// Where the glyphs of a PNG avatar come from. The SVG output never loads fonts.
#[derive(Clone, PartialEq, Eq, Default)]
pub enum FontSource {
    /// The bundled Open Sans Bold subset.
    #[default]
    Embedded,
    /// A TrueType or OpenType file, read when an image is rendered.
    Path(PathBuf),
    /// Font bytes you already hold.
    Data(Arc<[u8]>),
}

impl FontSource {
    /// A font file on disk.
    #[must_use]
    pub fn path(path: impl Into<PathBuf>) -> Self {
        Self::Path(path.into())
    }

    /// Font bytes, for example `include_bytes!("Scheherazade-Regular.ttf")` for Arabic.
    #[must_use]
    pub fn data(bytes: impl Into<Arc<[u8]>>) -> Self {
        Self::Data(bytes.into())
    }

    /// A label for error messages.
    #[cfg(feature = "png")]
    pub(crate) fn label(&self) -> String {
        match self {
            Self::Embedded => "embedded Open Sans Bold".to_owned(),
            Self::Path(path) => path.display().to_string(),
            Self::Data(_) => "in-memory font".to_owned(),
        }
    }
}

impl fmt::Debug for FontSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Embedded => f.write_str("Embedded"),
            Self::Path(path) => f.debug_tuple("Path").field(path).finish(),
            Self::Data(bytes) => write!(f, "Data({} bytes)", bytes.len()),
        }
    }
}
