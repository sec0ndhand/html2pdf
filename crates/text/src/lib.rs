pub mod error;
pub mod metrics;

pub use error::TextError;
pub use metrics::{FontContext, FontId, LineMetrics, TextMetrics};

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
