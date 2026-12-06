//! Image rendering for the visual APIs (ADR-027): build an SVG string, then
//! rasterize it with `resvg` and embedded Geist fonts. Everything here is
//! deterministic: no clock, no randomness, no system fonts, no network, and the
//! SVG text uses only basic float arithmetic so native and wasm agree.

pub mod brand;
pub mod fmt;
pub mod image;
pub mod pdf;
pub mod raster;
pub mod svg;
pub mod time;

pub use image::{Format, ImageOut, Opts};
pub use raster::RenderError;
pub use svg::Svg;
