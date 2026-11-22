use crate::ui::window::ReaderWindow;
use gpui_kit::{Context, PromptButton, PromptLevel, Window};

impl ReaderWindow {
    pub(in crate::ui) fn confirm_remove_feed(
        &mut self,
        id: i64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(feed) = self
            .sidebar
            .read(cx)
            .feeds
            .iter()
            .find(|feed| feed.id == id)
        else {
            return;
        };
        let detail = format!(
            "{}\n\n{}",
            feed.title,
            self.t("Remove this feed and its cached articles from the selected source?")
        );
        let workspace = self.settings.library_source.workspace().to_owned();
        let response = window.prompt(
            PromptLevel::Warning,
            self.t("Remove feed"),
            Some(&detail),
            &[
                PromptButton::cancel(self.t("Cancel")),
                PromptButton::new(self.t("Confirm removal")),
            ],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if response.await != Ok(1) {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                // Feed IDs are scoped to the active subscription source.
                if this.settings.library_source.workspace() == workspace
                    && this.sidebar.read(cx).feeds.iter().any(|feed| feed.id == id)
                {
                    this.remove_feed(id, cx);
                }
            });
        })
        .detach();
    }
}
