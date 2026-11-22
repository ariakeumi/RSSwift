#![allow(dead_code)]

use gpui_kit::{
    Context, FocusHandle, IntoElement, KeyBinding, Render, TestAppContext, Window, actions, div,
    prelude::*,
};

actions!(navigation_focus_test, [NextArticle, PreviousArticle]);

mod ui {
    mod navigation {
        include!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/src/ui/commands/navigation.rs"
        ));
    }

    pub mod window {
        use super::super::*;

        pub struct ReaderWindow {
            pub(in crate::ui) focus_handle: FocusHandle,
            pub body_focus: Option<FocusHandle>,
            pub position: isize,
        }

        impl ReaderWindow {
            pub fn new(cx: &mut Context<Self>) -> Self {
                Self {
                    focus_handle: cx.focus_handle(),
                    body_focus: Some(cx.focus_handle()),
                    position: 0,
                }
            }

            pub(in crate::ui) fn move_article(
                &mut self,
                delta: isize,
                _: bool,
                cx: &mut Context<Self>,
            ) {
                self.position += delta;
                // Match open_article: remove the old focused body while the
                // service loads the next article asynchronously.
                self.body_focus = None;
                cx.notify();
            }
        }

        impl Render for ReaderWindow {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div()
                    .size_full()
                    .track_focus(&self.focus_handle)
                    .key_context("Reader")
                    .on_action(cx.listener(|this, _: &NextArticle, window, cx| {
                        this.navigate_article(1, false, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &PreviousArticle, window, cx| {
                        this.navigate_article(-1, false, window, cx);
                    }))
                    .when_some(self.body_focus.as_ref(), |view, focus| {
                        view.child(div().size_full().track_focus(focus).key_context("TextView"))
                    })
            }
        }
    }
}

#[gpui::test]
fn article_shortcuts_survive_removing_the_focused_body(cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.bind_keys([
            KeyBinding::new("s", NextArticle, None),
            KeyBinding::new("w", PreviousArticle, None),
        ]);
    });
    let (reader, cx) = cx.add_window_view(|_, cx| ui::window::ReaderWindow::new(cx));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.update(|window, cx| {
        let focus = reader.read(cx).body_focus.clone().unwrap();
        focus.focus(window, cx);
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));

    for (key, expected) in [("s", 1), ("s", 2), ("w", 1), ("w", 0)] {
        cx.simulate_keystrokes(key);
        cx.update(|window, cx| window.draw(cx).clear(cx));
        cx.update(|_, cx| {
            assert_eq!(reader.read(cx).position, expected);
            assert!(reader.read(cx).body_focus.is_none());
        });
    }
}
