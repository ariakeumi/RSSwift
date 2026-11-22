use crate::ui::window::ReaderWindow;
use gpui_kit::*;

impl ReaderWindow {
    pub(in crate::ui) fn navigate_article(
        &mut self,
        delta: isize,
        unread_only: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A clicked TextView owns focus. Opening another article removes that
        // view, leaving subsequent shortcuts and native menu actions unroutable.
        // Move focus to the persistent reader before replacing the article.
        self.focus_handle.focus(window, cx);
        self.move_article(delta, unread_only, cx);
    }
}
