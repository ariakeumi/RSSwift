//! Article-list scrolling and navigation animations.
use super::ArticleList;
use gpui_kit::*;
use panda_core::ArticleSummary;
use std::time::Instant;

impl ArticleList {
    pub(super) fn row_height(&self) -> f32 {
        let base = if cfg!(target_os = "macos") { 144. } else { 80. };
        // Match layout's pixel rounding so fractional font scales do not
        // accumulate a different scroll position over many rows.
        (base * self.font_size.clamp(12., 24.) / 15.).round()
    }

    pub(in crate::ui) fn retarget_rows(&mut self, before: &[ArticleSummary]) {
        if before
            .iter()
            .map(|row| row.id)
            .eq(self.articles.iter().map(|row| row.id))
        {
            return;
        }
        self.row_motion
            .retarget(before, &self.articles, Instant::now());
        let Some(id) = self.selected_article else {
            return;
        };
        let previous_index = before.iter().position(|row| row.id == id);
        let index = self.articles.iter().position(|row| row.id == id);
        let scroll = self.scroll.0.borrow();
        let offset = scroll.base_handle.offset().y.as_f32();
        let viewport = scroll.base_handle.bounds().size.height.as_f32();
        let height = self.row_height();
        let was_visible = previous_index.is_some_and(|index| {
            let top = index as f32 * height + offset;
            top < viewport && top + height > 0.
        });
        let scrolling = scroll.deferred_scroll_to_item.is_some()
            || self
                .scroll_motion
                .as_ref()
                .is_some_and(|motion| motion.tracks_offset(offset));
        drop(scroll);
        // Read marks and snapshots can move a row after the shortcut starts its
        // scroll. Recompute from the article ID instead of keeping the old index.
        if index.is_some() && (scrolling || (previous_index != index && was_visible)) {
            self.reveal_article(id);
        }
    }

    pub(in crate::ui) fn reveal_article(&mut self, id: i64) {
        let Some(index) = self.articles.iter().position(|row| row.id == id) else {
            return;
        };
        let mut scroll = self.scroll.0.borrow_mut();
        // GPUI's last_item_size.item is the viewport, not an individual row.
        // Use the same row height as rendering, even before a changed list lays out.
        let height = self.row_height();
        let viewport = scroll.base_handle.bounds().size.height.as_f32();
        if height <= 0. || viewport <= 0. {
            self.scroll_motion = None;
            drop(scroll);
            self.scroll.scroll_to_item(index, ScrollStrategy::Nearest);
            return;
        }
        scroll.deferred_scroll_to_item = None;
        let max = (self.articles.len() as f32 * height - viewport).max(0.);
        let from = scroll.base_handle.offset().y.as_f32().clamp(-max, 0.);
        scroll
            .base_handle
            .set_offset(point(scroll.base_handle.offset().x, px(from)));
        let top = index as f32 * height;
        let bottom = top + height;
        let to = if top + from < 0. {
            -top
        } else if bottom + from > viewport {
            viewport - bottom
        } else {
            from
        }
        .clamp(-max, 0.);
        self.scroll_motion = ((from - to).abs() > 0.5)
            .then(|| super::motion::ScrollMotion::new(from, to, Instant::now()));
    }

    pub(super) fn animate_navigation(&mut self, window: &Window, cx: &mut Context<Self>) {
        let now = Instant::now();
        let mut active = self.row_motion.finish(now, cx.reduce_motion());
        if let Some(mut motion) = self.scroll_motion.take() {
            let scroll = self.scroll.0.borrow().base_handle.clone();
            if let Some((offset, running)) =
                motion.advance(scroll.offset().y.as_f32(), now, cx.reduce_motion())
            {
                scroll.set_offset(point(scroll.offset().x, px(offset)));
                if running {
                    self.scroll_motion = Some(motion);
                    active = true;
                }
            }
        }
        if active {
            let entity = cx.entity().downgrade();
            window.on_next_frame(move |_, cx| {
                let _ = entity.update(cx, |_, cx| cx.notify());
            });
        }
    }

    pub(in crate::ui) fn reset_navigation_motion(&mut self) {
        self.row_motion = Default::default();
        self.scroll_motion = None;
    }
}
