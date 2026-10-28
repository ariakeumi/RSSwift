//! Decode article images into PNG bytes understood by both GPUI and the clipboard.

use image::{DynamicImage, ImageBuffer, ImageFormat};
use std::io::Cursor;

pub(crate) fn decode_article_image(bytes: &[u8]) -> Result<Vec<u8>, String> {
    // image's default `avif` feature supplies an encoder only. Use a Rust
    // decoder so desktop packages do not require an installed libdav1d.
    let decoded = if image::guess_format(bytes).ok() == Some(ImageFormat::Avif) {
        decode_avif(bytes)?
    } else {
        image::load_from_memory(bytes).map_err(|error| error.to_string())?
    };
    let mut png = Cursor::new(Vec::new());
    decoded
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(png.into_inner())
}

fn decode_avif(bytes: &[u8]) -> Result<DynamicImage, String> {
    let decoded = avif_decode::Decoder::from_avif(bytes)
        .and_then(|decoder| decoder.to_image())
        .map_err(|error| error.to_string())?;

    // Flatten contiguous pixels without assuming the layout of the decoder's
    // RGB types. Preserve alpha and 16-bit channels through PNG conversion.
    macro_rules! convert {
        ($image:ident, $variant:ident, $channels:expr) => {{
            let (pixels, width, height) = $image.into_contiguous_buf();
            let width = u32::try_from(width).map_err(|_| "AVIF width is too large")?;
            let height = u32::try_from(height).map_err(|_| "AVIF height is too large")?;
            ImageBuffer::from_raw(
                width,
                height,
                pixels.into_iter().flat_map($channels).collect(),
            )
            .map(DynamicImage::$variant)
            .ok_or_else(|| "Invalid AVIF image dimensions".to_owned())
        }};
    }
    use avif_decode::Image;
    match decoded {
        Image::Rgb8(image) => convert!(image, ImageRgb8, |p| [p.r, p.g, p.b]),
        Image::Rgb16(image) => convert!(image, ImageRgb16, |p| [p.r, p.g, p.b]),
        Image::Rgba8(image) => convert!(image, ImageRgba8, |p| [p.r, p.g, p.b, p.a]),
        Image::Rgba16(image) => convert!(image, ImageRgba16, |p| [p.r, p.g, p.b, p.a]),
        Image::Gray8(image) => convert!(image, ImageLuma8, |p| [p.value()]),
        Image::Gray16(image) => convert!(image, ImageLuma16, |p| [p.value()]),
    }
}
