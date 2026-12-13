//! Options every visual API shares, and the mapping from render errors to API errors.

use crate::errors::{INVALID_OPTION, RENDER_FAILED};
use fnchain_shared_core::ApiError;
use fnchain_shared_render::{Format, ImageOut, Opts, RenderError, image};

pub fn invalid(field: &str, msg: impl Into<String>) -> ApiError {
    ApiError::new(&INVALID_OPTION, msg).with_field(field)
}

/// Format and scale from the request.
pub fn opts(format: Option<Format>, scale: Option<u32>, default: Format) -> Result<Opts, ApiError> {
    Opts::new(format.unwrap_or(default), scale)
        .map_err(|_| invalid("scale", "scale must be 1 or 2."))
}

fn map(e: RenderError) -> ApiError {
    match e {
        RenderError::BadScale => invalid("scale", "scale must be 1 or 2."),
        RenderError::TooLarge => invalid("width", "The image is larger than 4,096 pixels."),
        other => ApiError::new(&RENDER_FAILED, other.to_string()),
    }
}

/// Finish an SVG into the image the caller asked for.
pub fn finish(svg: String, w: u32, h: u32, o: Opts, alt: String) -> Result<ImageOut, ApiError> {
    image::finish(svg, w, h, o, alt).map_err(map)
}

/// Text that goes on an image: trimmed, at most `max` characters, no control characters.
pub fn text(field: &str, s: &str, max: usize) -> Result<String, ApiError> {
    let t = s.trim();
    if t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(invalid(
            field,
            format!("{field} must be at most {max} characters, without control characters."),
        ));
    }
    Ok(t.to_string())
}
