#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("failed to read font file: {0}")]
    IoError(#[from] std::io::Error),
    #[error("failed to parse font: {path}")]
    FontParseError { path: String },
    #[error("no font matched for family={family} weight={weight}")]
    NoFontMatch { family: String, weight: u16 },
    #[error("invalid font id: {0:?}")]
    InvalidFontId(FontId),
}

use crate::FontId;
