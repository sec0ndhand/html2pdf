pub mod cascade;
pub mod error;
pub mod resolve;
pub mod selector;

pub use cascade::StyleResolver;
pub use error::CssError;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
