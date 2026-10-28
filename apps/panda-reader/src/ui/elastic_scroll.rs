//! Shared scroll interaction for the sidebar, article list and reader.

mod physics;

pub(super) use physics::NextArticleGesture;

use gpui_kit::*;
use std::time::Instant;

#[derive(Default)]
pub(super) struct ElasticScroll {
    spring: physics::ElasticScroll,
    touch_active: bool,
    momentum_blocked: bool,
    last_input: Option<Instant>,
    last_frame: Option<Instant>,
}

impl ElasticScroll {
    pub fn is_touch_active(&self) -> bool {
        self.touch_active
    }

    pub fn offset(&self) -> f32 {
        self.spring.offset
    }

    /// Clear the old article's stretch while swallowing the rest of its gesture.
    pub fn reset_for_navigation(&mut self) {
        self.spring.reset();
        self.touch_active = false;
        self.momentum_blocked = true;
        self.last_frame = None;
    }

    fn handle(&mut self, event: &ScrollWheelEvent, scroll: &ScrollHandle) -> bool {
        // Wheel mice keep line-based scrolling; trackpads retain pixel precision.
        let ScrollDelta::Pixels(delta) = event.delta else {
            return false;
        };
        if delta.x.abs() > delta.y.abs() {
            return false;
        }
        let now = Instant::now();
        let viewport = scroll.bounds().size.height.as_f32();
        // Precise mice may provide no phases. An idle gap starts a new stream.
        if self
            .last_input
            .is_some_and(|last| now.duration_since(last).as_millis() > 180)
        {
            self.momentum_blocked = false;
        }
        match event.touch_phase {
            TouchPhase::Started => {
                self.touch_active = true;
                self.momentum_blocked = false;
                self.spring.begin_drag(viewport);
            }
            TouchPhase::Ended | TouchPhase::Cancelled => self.touch_active = false,
            TouchPhase::Moved => {}
        }
        self.last_input = Some(now);
        let mut delta = delta.y.as_f32();
        if self.momentum_blocked && !self.touch_active {
            return true;
        }
        if self.spring.offset != 0. {
            if self.touch_active {
                delta = self.spring.drag(delta, viewport);
            } else {
                delta = 0.;
                self.momentum_blocked = true;
            }
        }
        let offset = scroll.offset();
        let proposed = offset.y.as_f32() + delta;
        let bounded = proposed.clamp(-scroll.max_offset().y.as_f32().max(0.), 0.);
        scroll.set_offset(point(offset.x, px(bounded)));
        let excess = proposed - bounded;
        if excess != 0. {
            self.spring.drag(excess, viewport);
            if !self.touch_active {
                self.momentum_blocked = true;
            }
        }
        true
    }

    pub fn animate<V: 'static>(&mut self, window: &Window, cx: &mut Context<V>, has_content: bool) {
        let now = Instant::now();
        if cx.reduce_motion() || !has_content {
            // Keep blocking the old gesture's momentum while the next article loads.
            self.spring.reset();
            self.touch_active = false;
            self.last_frame = None;
            return;
        }
        // Recover when the gesture ends outside the list without an Ended event.
        if self
            .last_input
            .is_some_and(|last| now.duration_since(last).as_millis() > 180)
        {
            self.touch_active = false;
        }
        if self.spring.offset == 0. {
            self.last_frame = None;
            return;
        }
        let elapsed = self
            .last_frame
            .replace(now)
            .map_or(0., |last| now.duration_since(last).as_secs_f32());
        if !self.touch_active {
            self.spring.settle(elapsed);
        }
        // Render and input callbacks are outside the paint stack: explicitly
        // notify our entity rather than calling request_animation_frame().
        let entity = cx.entity().downgrade();
        window.on_next_frame(move |_, cx| {
            let _ = entity.update(cx, |_, cx| cx.notify());
        });
    }
}

pub(super) fn capture<V: 'static>(
    entity: WeakEntity<V>,
    scroll: ScrollHandle,
    state: fn(&mut V) -> &mut ElasticScroll,
) -> impl IntoElement {
    capture_with(entity, scroll, state, |_, _, _| {})
}

pub(super) fn capture_with<V: 'static>(
    entity: WeakEntity<V>,
    scroll: ScrollHandle,
    state: fn(&mut V) -> &mut ElasticScroll,
    after_scroll: fn(&mut V, &ScrollWheelEvent, &mut Context<V>),
) -> impl IntoElement {
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture
                    && hitbox.should_handle_scroll(window)
                    && !cx.reduce_motion()
                {
                    let _ = entity.update(cx, |view, cx| {
                        if state(view).handle(event, &scroll) {
                            if gpui_kit::base::TextSelection::has_selection(window, cx) {
                                gpui_kit::base::TextSelection::clear(window, cx);
                            }
                            after_scroll(view, event, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    });
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
