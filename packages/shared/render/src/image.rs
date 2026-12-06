//! The output of every visual API: one image, inline.
//!
//! An image is at most a few hundred KB, so it is returned in the response and
//! not as a link. PNG is base64; SVG is the text itself.

use crate::raster::{self, RenderError};
use base64::Engine as _;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Png,
    Svg,
}

/// How the caller wants the image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Opts {
    pub format: Format,
    pub scale: u32,
}

impl Opts {
    /// `scale` is 1 or 2 pixels per unit and defaults to 1.
    pub fn new(format: Format, scale: Option<u32>) -> Result<Opts, RenderError> {
        let scale = scale.unwrap_or(1);
        if !(1..=2).contains(&scale) {
            return Err(RenderError::BadScale);
        }
        Ok(Opts { format, scale })
    }
}

/// An image, inline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ImageOut {
    /// `png` or `svg`.
    pub format: Format,
    /// `image/png` or `image/svg+xml`.
    pub content_type: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// `base64` for PNG, `utf8` for SVG.
    pub encoding: String,
    /// Size of the image in bytes.
    pub bytes: u32,
    /// SHA-256 of the image bytes, hex.
    pub sha256: String,
    /// What the image shows, in one sentence, for agents and screen readers.
    pub alt: String,
    /// The use this image is for. The same text is printed on the image.
    pub disclaimer: String,
    /// The image: base64 of the PNG, or the SVG text.
    pub data: String,
}

/// Turn a finished SVG into the requested format.
pub fn finish(
    svg: String,
    width: u32,
    height: u32,
    o: Opts,
    alt: String,
) -> Result<ImageOut, RenderError> {
    match o.format {
        Format::Svg => Ok(ImageOut {
            format: Format::Svg,
            content_type: "image/svg+xml".into(),
            width,
            height,
            encoding: "utf8".into(),
            bytes: svg.len() as u32,
            sha256: hex::encode(Sha256::digest(svg.as_bytes())),
            alt,
            disclaimer: crate::brand::DISCLAIMER.to_string(),
            data: svg,
        }),
        Format::Png => {
            let (png, w, h) = raster::png(&svg, o.scale)?;
            Ok(ImageOut {
                format: Format::Png,
                content_type: "image/png".into(),
                width: w,
                height: h,
                encoding: "base64".into(),
                bytes: png.len() as u32,
                sha256: hex::encode(Sha256::digest(&png)),
                alt,
                disclaimer: crate::brand::DISCLAIMER.to_string(),
                data: base64::engine::general_purpose::STANDARD.encode(&png),
            })
        }
    }
}
