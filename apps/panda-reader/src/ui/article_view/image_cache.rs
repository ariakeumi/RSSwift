use gpui_kit::{App, Image, Window};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Own both the PNGs and the corresponding GPUI assets. Dropping an `Arc<Image>`
/// alone leaves its decoded pixels in App's asset cache and its GPU texture alive.
#[derive(Default)]
pub(crate) struct ArticleImageCache {
    // Layout visits every image in the open article, even off-screen ones.
    // Evicting any of them here would make the next redraw download it again.
    entries: HashMap<String, Arc<Image>>,
    retired: Vec<Arc<Image>>,
    loading: HashSet<String>,
    article_id: Option<i64>,
    generation: u64,
}

impl ArticleImageCache {
    pub(crate) fn set_article(&mut self, article_id: Option<i64>) {
        if self.article_id == article_id {
            return;
        }
        self.article_id = article_id;
        self.generation = self.generation.wrapping_add(1);
        self.retired
            .extend(self.entries.drain().map(|(_, image)| image));
        self.loading.clear();
    }

    pub(crate) fn get(&self, url: &str) -> Option<Arc<Image>> {
        self.entries.get(url).cloned()
    }

    pub(crate) fn start_load(&mut self, url: &str) -> Option<u64> {
        self.loading
            .insert(url.to_owned())
            .then_some(self.generation)
    }

    /// Ignore late downloads from a previous article, including a previous visit
    /// to the same URL. They must not repopulate the cache after navigation.
    pub(crate) fn finish_load(
        &mut self,
        url: String,
        generation: u64,
        image: Option<Arc<Image>>,
    ) -> bool {
        if generation != self.generation {
            return false;
        }
        self.loading.remove(&url);
        let Some(image) = image else {
            return false;
        };
        self.entries.insert(url, image);
        true
    }

    /// Run with the current window available so its sprite atlas is purged too.
    pub(crate) fn release_retired(&mut self, window: &mut Window, cx: &mut App) {
        for image in self.retired.drain(..) {
            let rendered = image.clone().get_render_image(window, cx);
            image.remove_asset(cx);
            if let Some(rendered) = rendered {
                cx.drop_image(rendered, Some(window));
            }
        }
    }

    /// The owning window destroys its sprite atlas when it closes, but App's
    /// decoded asset cache outlives the window and needs explicit cleanup.
    pub(crate) fn release_on_close(&mut self, cx: &mut App) {
        for image in self
            .entries
            .drain()
            .map(|(_, image)| image)
            .chain(self.retired.drain(..))
        {
            image.remove_asset(cx);
        }
    }
}
