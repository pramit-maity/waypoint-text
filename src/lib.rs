//! Standalone horizontal text shaping, layout and RGBA rasterization.
//! All input ranges are half-open UTF-8 byte ranges. Distances are in pixels.
#![forbid(unsafe_code)]
mod fonts;
mod layout;
mod render;
mod style;
pub use fonts::{FontBook, FontInfo};
pub use layout::{Glyph, Layout, Line, Run};
pub use render::{Canvas, Renderer};
pub use style::{Align, Direction, Style, color};
pub type Result<T> = std::result::Result<T, String>;
