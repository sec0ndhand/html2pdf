pub mod geometry;
pub mod node;
pub mod style;

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
