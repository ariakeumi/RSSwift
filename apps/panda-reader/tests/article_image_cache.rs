#[path = "../src/ui/article_view/image_cache.rs"]
mod image_cache;

use gpui_kit::{
    Context, Image, ImageFormat, IntoElement, Render, TestAppContext, Window, div, img, prelude::*,
    px,
};
use image_cache::ArticleImageCache;
use std::{io::Cursor, sync::Arc};

#[derive(Default)]
struct ImageRoot {
    cache: ArticleImageCache,
    current: Option<Arc<Image>>,
}

impl Render for ImageRoot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.cache.release_retired(window, cx);
        div().when_some(self.current.clone(), |view, image| {
            view.child(img(image).size(px(16.)))
        })
    }
}

fn png(seed: u8) -> Arc<Image> {
    let pixels = image::RgbaImage::from_pixel(4, 4, image::Rgba([seed, 32, 64, 255]));
    let mut bytes = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(pixels)
        .write_to(&mut bytes, image::ImageFormat::Png)
        .unwrap();
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes.into_inner()))
}

#[gpui::test]
fn image_heavy_article_keeps_its_images_until_navigation(cx: &mut TestAppContext) {
    let (root, cx) = cx.add_window_view(|_, _| ImageRoot::default());
    root.update(cx, |root, _| root.cache.set_article(Some(1)));
    let mut loaded = Vec::new();

    // Render more than 32 distinct images in one article, then revisit them as
    // the body would on a redraw. Cache misses would restart the downloads.
    for seed in 0..96 {
        let image = png(seed);
        root.update(cx, |root, cx| {
            let url = format!("image:{seed}");
            let generation = root.cache.start_load(&url).unwrap();
            assert!(root.cache.finish_load(url, generation, Some(image.clone())));
            root.current = Some(image.clone());
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.run_until_parked();
        let rendered = cx.update(|window, cx| {
            window.draw(cx).clear(cx);
            let rendered = image.clone().get_render_image(window, cx).unwrap();
            assert!(window.has_image_atlas_entry(&rendered));
            rendered
        });
        loaded.push((image, rendered));
    }

    cx.update(|window, cx| {
        for (index, (image, rendered)) in loaded.iter().enumerate() {
            let cached = root
                .read(cx)
                .cache
                .get(&format!("image:{index}"))
                .expect("an image in the open article should survive redraws");
            assert!(Arc::ptr_eq(&cached, image));
            assert!(image.is_asset_cached(cx));
            assert!(window.has_image_atlas_entry(rendered));
        }
    });
    root.update(cx, |root, cx| {
        root.cache.set_article(Some(2));
        root.current = None;
        cx.notify();
    });
    cx.update(|window, cx| {
        window.draw(cx).clear(cx);
        for (image, rendered) in &loaded {
            assert!(!image.is_asset_cached(cx));
            assert!(!window.has_image_atlas_entry(rendered));
        }
    });
}

#[gpui::test]
fn late_download_cannot_repopulate_a_new_article_or_finish_its_request(cx: &mut TestAppContext) {
    let mut cache = ArticleImageCache::default();
    cache.set_article(Some(1));
    let old = cache.start_load("shared-url").unwrap();
    cache.set_article(Some(2));
    let current = cache.start_load("shared-url").unwrap();
    assert!(!cache.finish_load("shared-url".into(), old, Some(png(1))));
    assert!(cache.get("shared-url").is_none());
    assert!(cache.start_load("shared-url").is_none());
    assert!(cache.finish_load("shared-url".into(), current, Some(png(2))));
    assert!(cache.get("shared-url").is_some());
    cx.update(|cx| cache.release_on_close(cx));
}

#[gpui::test]
fn closing_reader_releases_assets_even_without_another_render(cx: &mut TestAppContext) {
    let cx = cx.add_empty_window();
    let mut cache = ArticleImageCache::default();
    cache.set_article(Some(1));
    let image = png(1);
    let generation = cache.start_load("image").unwrap();
    cache.finish_load("image".into(), generation, Some(image.clone()));
    cx.update(|window, cx| {
        image.clone().get_render_image(window, cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(image.is_asset_cached(cx));
        cache.release_on_close(cx);
        assert!(!image.is_asset_cached(cx));
    });
}
