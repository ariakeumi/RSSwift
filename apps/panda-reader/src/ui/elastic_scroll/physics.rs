//! Rubber-band displacement is separate from the virtual list's real scroll offset.

#[derive(Default)]
pub(super) struct ElasticScroll {
    pull: f32,
    pub offset: f32,
    velocity: f32,
}

impl ElasticScroll {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn begin_drag(&mut self, viewport: f32) {
        // A fresh gesture can catch a returning spring without jumping back to its old pull.
        let limit = (viewport * 0.25).clamp(1., 96.);
        self.offset = self.offset.clamp(-limit + 0.001, limit - 0.001);
        self.pull = self.offset / (0.55 * (1. - self.offset.abs() / limit));
        self.velocity = 0.;
    }

    /// Consume a drag against either edge, returning any distance left for normal scrolling.
    pub fn drag(&mut self, delta: f32, viewport: f32) -> f32 {
        let next = self.pull + delta;
        if self.pull != 0. && next.signum() != self.pull.signum() {
            self.reset();
            return next;
        }
        self.pull = next;
        let limit = (viewport * 0.25).clamp(1., 96.);
        self.offset =
            self.pull.signum() * limit * (1. - 1. / (1. + self.pull.abs() * 0.55 / limit));
        self.velocity = 0.;
        0.
    }

    /// Analytic damped spring: the same settling speed at 60 Hz and 120 Hz.
    pub fn settle(&mut self, seconds: f32) {
        let damping = 16.;
        let frequency = 12.;
        let decay = (-damping * seconds).exp();
        let (sin, cos) = (frequency * seconds).sin_cos();
        let coefficient = (self.velocity + damping * self.offset) / frequency;
        let position = self.offset * cos + coefficient * sin;
        self.velocity = decay
            * (-damping * position - self.offset * frequency * sin + coefficient * frequency * cos);
        self.offset = decay * position;
        if self.offset.abs() < 0.1 && self.velocity.abs() < 1. {
            self.reset();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resistance_increases_and_displacement_is_bounded() {
        let mut scroll = ElasticScroll::default();
        scroll.drag(50., 400.);
        let first = scroll.offset;
        scroll.drag(50., 400.);
        assert!(scroll.offset - first < first);
        scroll.drag(10_000., 400.);
        assert!(scroll.offset < 96.);
        assert!(scroll.offset > first);
    }

    #[test]
    fn reverse_drag_consumes_stretch_before_scrolling() {
        for direction in [-1., 1.] {
            let mut scroll = ElasticScroll::default();
            scroll.drag(80. * direction, 400.);
            assert_eq!(scroll.drag(-30. * direction, 400.), 0.);
            assert_eq!(scroll.drag(-70. * direction, 400.), -20. * direction);
            assert_eq!(scroll.offset, 0.);
        }
    }

    #[test]
    fn spring_settles_at_different_frame_rates() {
        let mut offsets = Vec::new();
        for hz in [60, 120] {
            let mut scroll = ElasticScroll::default();
            scroll.drag(-200., 600.);
            for _ in 0..hz / 4 {
                scroll.settle(1. / hz as f32);
            }
            offsets.push(scroll.offset);
            for _ in 0..hz {
                scroll.settle(1. / hz as f32);
            }
            assert_eq!(scroll.offset, 0.);
        }
        assert!((offsets[0] - offsets[1]).abs() < 0.001);
    }

    #[test]
    fn new_gesture_catches_spring_without_a_jump() {
        let mut scroll = ElasticScroll::default();
        scroll.drag(200., 400.);
        scroll.settle(0.1);
        let before = scroll.offset;
        scroll.begin_drag(400.);
        scroll.drag(0., 400.);
        assert!((scroll.offset - before).abs() < 0.001);
    }
}

/// A deliberate bottom-edge touch pull, latched until the next gesture.
#[derive(Default)]
pub(crate) struct NextArticleGesture {
    active: bool,
    fired: bool,
}

impl NextArticleGesture {
    pub fn begin(&mut self) {
        self.active = true;
        self.fired = false;
    }

    pub fn end(&mut self) {
        self.active = false;
    }

    pub fn update(&mut self, offset: f32, viewport: f32) -> bool {
        let threshold = 65_f32.min(viewport * 0.175);
        if self.active && !self.fired && threshold > 0. && offset <= -threshold {
            self.fired = true;
            return true;
        }
        false
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;

    #[test]
    fn only_deliberate_bottom_pull_triggers_once_per_touch() {
        let mut gesture = NextArticleGesture::default();
        assert!(!gesture.update(-80., 600.)); // momentum without a touch
        gesture.begin();
        assert!(!gesture.update(80., 600.)); // top edge
        assert!(!gesture.update(-60., 600.));
        assert!(!gesture.update(-64., 600.));
        assert!(gesture.update(-65., 600.));
        assert!(!gesture.update(-80., 600.));
        gesture.end();
        assert!(!gesture.update(-80., 600.));
        gesture.begin();
        assert!(gesture.update(-65., 600.));
    }

    #[test]
    fn release_and_cancel_prevent_momentum_navigation() {
        let mut gesture = NextArticleGesture::default();
        gesture.begin();
        assert!(!gesture.update(-50., 600.));
        gesture.end();
        assert!(!gesture.update(-80., 600.));
    }

    #[test]
    fn threshold_is_reachable_in_a_short_viewport() {
        let mut spring = ElasticScroll::default();
        let mut gesture = NextArticleGesture::default();
        gesture.begin();
        spring.drag(-300., 180.);
        assert!(gesture.update(spring.offset, 180.));
    }
}
