pub mod datetime;
pub mod dice_pips;
pub mod layout;
pub mod rarity_color;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use datetime::parse_localized_datetime;
pub use dice_pips::detect_dice_pips;
pub use layout::{ARC_LAYOUT, CropBox, MONOPOLY_LAYOUT, TableLayout};
pub use rarity_color::{RgbImageView, detect_rarity_from_rgb};

#[derive(Debug, Error)]
pub enum OcrError {
    #[error("OCR backend is not initialized: {0}")]
    BackendUnavailable(String),
    #[error("invalid crop geometry: {0}")]
    InvalidCrop(String),
    #[error("OCR inference failed: {0}")]
    Inference(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextBox {
    pub text: String,
    pub confidence: f32,
    /// Normalized box inside the cropped input image: `[x0, y0, x1, y1]`.
    pub bbox: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrEngineKind {
    OarPpOcrV6Tiny,
    OarPpOcrV6Small,
    WindowsWinRt,
    AppleVision,
}

/// Pluggable offline OCR backend trait.
///
/// Phase 2 binds `oar-ocr` (ONNX Runtime PP-OCRv6 / PP-OCRv5) as well as optional
/// Windows WinRT (`Windows.Media.Ocr`) and macOS Apple Vision (`VNRecognizeTextRequest`).
pub trait OcrBackend: Send + Sync {
    fn kind(&self) -> OcrEngineKind;
    fn recognize_rgb(
        &self,
        rgb: &[u8],
        width: u32,
        height: u32,
        locale: &str,
    ) -> Result<Vec<TextBox>, OcrError>;
}
