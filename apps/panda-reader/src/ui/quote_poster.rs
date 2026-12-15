use crate::app::quote_poster::{self, PosterPalette};
#[cfg(not(test))]
use crate::ui::window::ReaderWindow;
#[cfg(not(test))]
use gpui_kit::base::StyledExt as _;
#[cfg(not(test))]
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    scroll::ScrollableElement as _,
    v_flex,
};
#[cfg(not(test))]
use gpui_kit::*;

#[derive(Clone)]
#[cfg(not(test))]
pub(in crate::ui) struct QuotePoster {
    pub image: Image,
    pub png: Vec<u8>,
    pub scale: f32,
}

#[cfg(not(test))]
impl QuotePoster {
    fn generate(
        quote: String,
        title: String,
        source: String,
        url: Option<String>,
        context_html: String,
        feed_icon: Option<Vec<u8>>,
        palette: PosterPalette,
    ) -> Result<Self, String> {
        let png = quote_poster::png(
            &quote,
            &title,
            &source,
            url.as_deref(),
            &context_html,
            feed_icon.as_deref(),
            palette,
        )?;
        let image = Image::from_bytes(ImageFormat::Png, png.clone());
        Ok(Self {
            image,
            png,
            scale: 1.0,
        })
    }
}

#[cfg(not(test))]
impl ReaderWindow {
    pub(in crate::ui) fn begin_quote_poster(
        &mut self,
        quote: String,
        title: String,
        source: String,
        url: Option<String>,
        context_html: String,
        feed_icon: Option<Vec<u8>>,
        cx: &mut Context<Self>,
    ) {
        let theme = crate::ui::theme::preset(&self.preferences.theme);
        let palette = PosterPalette {
            background: theme.content,
            foreground: theme.foreground,
            accent: theme.accent,
            muted: theme.muted,
            border: theme.border,
        };
        match QuotePoster::generate(quote, title, source, url, context_html, feed_icon, palette) {
            Ok(poster) => self.quote_poster = Some(poster),
            Err(error) => self.set_error(error),
        }
        cx.notify();
    }

    pub(in crate::ui) fn render_quote_poster(
        &self,
        cx: &mut Context<ReaderWindow>,
    ) -> impl IntoElement {
        let Some(poster) = &self.quote_poster else {
            return div().into_any_element();
        };
        let scrim = cx.theme().background.opacity(0.62);
        let preview_image = poster.image.clone();
        let preview_width = px(360. * poster.scale);
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(scrim)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.quote_poster = None;
                    cx.notify();
                }),
            )
            .on_scroll_wheel(|_, _, cx| cx.stop_propagation())
            .child(
                v_flex()
                    .w(px(520.))
                    .max_h(px(700.))
                    .gap_3()
                    .p_5()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().popover)
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .child(div().text_lg().font_semibold().child(self.t("Bamboo Leaf")))
                            .child(
                                Button::new("quote-poster-close")
                                    .small()
                                    .ghost()
                                    .label(self.t("Close"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.quote_poster = None;
                                        cx.notify();
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .items_center()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(self.t("Scroll over the image to zoom")),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_center()
                                    .w_full()
                                    .h(px(510.))
                                    .overflow_y_scrollbar()
                                    .child(
                                        div()
                                            .on_scroll_wheel(cx.listener(
                                                |this, event: &ScrollWheelEvent, _, cx| {
                                                    let direction = match event.delta {
                                                        ScrollDelta::Lines(delta) => {
                                                            delta.y.signum()
                                                        }
                                                        ScrollDelta::Pixels(delta) => {
                                                            if delta.y > px(0.) {
                                                                1.
                                                            } else if delta.y < px(0.) {
                                                                -1.
                                                            } else {
                                                                0.
                                                            }
                                                        }
                                                    };
                                                    if direction != 0.
                                                        && let Some(poster) = &mut this.quote_poster
                                                    {
                                                        poster.scale = (poster.scale
                                                            + direction * 0.1)
                                                            .clamp(0.5, 1.3);
                                                        cx.notify();
                                                    }
                                                    cx.stop_propagation();
                                                },
                                            ))
                                            .child(
                                                img(std::sync::Arc::new(preview_image))
                                                    .w(preview_width)
                                                    .rounded(px(6.)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap_2()
                            .pt_1()
                            .child(
                                Button::new("quote-poster-copy")
                                    .small()
                                    .secondary()
                                    .label(self.t("Copy image"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(poster) = &this.quote_poster {
                                            cx.write_to_clipboard(ClipboardItem::new_image(
                                                &poster.image,
                                            ));
                                            this.set_flash(this.t("Poster copied"), cx);
                                        }
                                    })),
                            )
                            .child(
                                Button::new("quote-poster-save")
                                    .small()
                                    .primary()
                                    .label(self.t("Save PNG"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        let Some(poster) = this.quote_poster.clone() else {
                                            return;
                                        };
                                        let weak = cx.entity().downgrade();
                                        cx.spawn(async move |_, cx| {
                                            if let Some(file) = rfd::AsyncFileDialog::new()
                                                .set_file_name("panda-reader-bamboo-leaf.png")
                                                .add_filter("PNG image", &["png"])
                                                .save_file()
                                                .await
                                            {
                                                match file.write(&poster.png).await {
                                                    Ok(()) => {
                                                        let _ = weak.update(cx, |this, cx| {
                                                            this.set_flash(
                                                                this.t("Poster saved"),
                                                                cx,
                                                            )
                                                        });
                                                    }
                                                    Err(error) => {
                                                        let _ = weak.update(cx, |this, _| {
                                                            this.set_error(error.to_string())
                                                        });
                                                    }
                                                }
                                            }
                                        })
                                        .detach();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }
}
