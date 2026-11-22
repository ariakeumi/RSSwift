//! Row positions are interpolated independently of the virtual list's fixed
//! item heights. Retarget from the current frame when shortcuts repeat quickly.
use panda_core::ArticleSummary;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

pub(super) const DURATION: Duration = Duration::from_millis(220);

fn remaining(started: Instant, now: Instant) -> f32 {
    let progress = (now.duration_since(started).as_secs_f32() / DURATION.as_secs_f32()).min(1.);
    (1. - progress).powi(3)
}

#[derive(Clone, Default)]
pub(super) struct ListMotion {
    started: Option<Instant>,
    rows: HashMap<i64, (f32, f32)>,
}

impl ListMotion {
    pub fn retarget(&mut self, before: &[ArticleSummary], after: &[ArticleSummary], now: Instant) {
        if before
            .iter()
            .map(|row| row.id)
            .eq(after.iter().map(|row| row.id))
        {
            return;
        }
        let positions: HashMap<_, _> = before
            .iter()
            .enumerate()
            .map(|(index, row)| {
                let (offset, opacity) = self.sample(row.id, now);
                (row.id, (index as f32 + offset, opacity))
            })
            .collect();
        self.rows = after
            .iter()
            .enumerate()
            .filter_map(|(index, row)| {
                let (offset, opacity) = positions
                    .get(&row.id)
                    .map(|(position, opacity)| (position - index as f32, *opacity))
                    .unwrap_or((-0.12, 0.));
                (offset.abs() > 0.001 || opacity < 1.).then_some((row.id, (offset, opacity)))
            })
            .collect();
        self.started = (!self.rows.is_empty()).then_some(now);
    }

    /// Vertical displacement in row heights, and opacity.
    pub fn sample(&self, id: i64, now: Instant) -> (f32, f32) {
        match (self.started, self.rows.get(&id)) {
            (Some(started), Some((offset, opacity))) => {
                let remaining = remaining(started, now);
                (offset * remaining, 1. - (1. - opacity) * remaining)
            }
            _ => (0., 1.),
        }
    }

    pub fn finish(&mut self, now: Instant, reduce_motion: bool) -> bool {
        if reduce_motion
            || self
                .started
                .is_some_and(|start| now.duration_since(start) >= DURATION)
        {
            self.started = None;
            self.rows.clear();
        }
        self.started.is_some()
    }
}

pub(super) struct ScrollMotion {
    from: f32,
    to: f32,
    last_offset: f32,
    started: Instant,
}

impl ScrollMotion {
    pub fn new(from: f32, to: f32, now: Instant) -> Self {
        Self {
            from,
            to,
            last_offset: from,
            started: now,
        }
    }

    pub fn tracks_offset(&self, actual: f32) -> bool {
        (actual - self.last_offset).abs() <= 1.
    }

    /// User input cancels automatic scrolling immediately.
    pub fn advance(
        &mut self,
        actual: f32,
        now: Instant,
        reduce_motion: bool,
    ) -> Option<(f32, bool)> {
        if !self.tracks_offset(actual) {
            return None;
        }
        let remaining = if reduce_motion {
            0.
        } else {
            remaining(self.started, now)
        };
        let value = self.to + (self.from - self.to) * remaining;
        self.last_offset = value;
        Some((value, remaining > 0.))
    }
}
