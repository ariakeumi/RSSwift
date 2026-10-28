#[path = "../src/services/article_images.rs"]
mod article_images;

use article_images::decode_article_image;
use image::{DynamicImage, ImageFormat};
use std::io::Cursor;

#[test]
fn avif_article_images_decode_without_native_libraries() {
    let decoded = decode_article_image(include_bytes!("fixtures/rgb.avif")).unwrap();
    assert_eq!(image::guess_format(&decoded).unwrap(), ImageFormat::Png);
    let image = image::load_from_memory(&decoded).unwrap().to_rgb8();
    assert_eq!(image.dimensions(), (8, 6));
    let pixel = image.get_pixel(0, 0);
    assert!(pixel[0] > 180 && pixel[1] < 70 && pixel[2] < 90);
}

#[test]
fn avif_alpha_survives_png_conversion() {
    let decoded = decode_article_image(include_bytes!("fixtures/rgba.avif")).unwrap();
    let image = image::load_from_memory(&decoded).unwrap().to_rgba8();
    assert_eq!(image.dimensions(), (8, 6));
    assert!((120..=136).contains(&image.get_pixel(0, 0)[3]));
}

#[test]
fn existing_article_formats_still_decode() {
    let image =
        DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8, 6, image::Rgb([210, 40, 60])));
    for format in [ImageFormat::Png, ImageFormat::Jpeg, ImageFormat::WebP] {
        let mut encoded = Cursor::new(Vec::new());
        image.write_to(&mut encoded, format).unwrap();
        let decoded = decode_article_image(&encoded.into_inner()).unwrap();
        let image = image::load_from_memory(&decoded).unwrap();
        assert_eq!((image.width(), image.height()), (8, 6));
    }
}

#[test]
fn corrupt_images_return_errors() {
    assert!(decode_article_image(b"not an image").is_err());
    let avif = include_bytes!("fixtures/rgb.avif");
    assert!(decode_article_image(&avif[..32]).is_err());
}
