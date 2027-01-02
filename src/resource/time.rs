//! Time tracking for ECS applications.
//!
//! Provides [`Time`], a resource that tracks the duration of the most recent
//! application update and the total duration accumulated across updates.
//!
//! The [`App`](crate::app::App) updates this resource automatically before
//! executing systems. By default, the delta is measured using a monotonic
//! clock. When a fixed delta is configured with
//! [`App::set_fixed_delta`](crate::app::App::set_fixed_delta), the resource
//! advances by that fixed duration instead.
//!
//! Systems can access the resource through [`Res`](crate::system::param::res::Res) or
//! [`ResMut`](crate::system::param::res::ResMut).

use std::time::{Duration, Instant};
use worldweft_macros::Resource;

/// Tracks elapsed time in an ECS application.
///
/// Stores the duration of the most recent application update and the total
/// duration accumulated across updates.
///
/// The application updates this resource automatically before running its
/// systems. Its delta is measured using elapsed wall-clock time unless a
/// fixed delta has been configured with [`App::set_fixed_delta`](crate::app::App::set_fixed_delta).
///
/// The resource is available to systems through [`Res`](crate::system::param::res::Res)
/// and [`ResMut`](crate::system::param::res::ResMut).
#[derive(Debug, Resource)]
pub struct Time {
    /// Duration of the most recent application update.
    delta: Duration,

    /// Total duration accumulated across application updates.
    elapsed: Duration,

    /// Instant at which the previous real-time update was measured.
    ///
    /// Used to calculate the next update's delta.
    last_update: Instant,
}

impl Time {
    /// Creates a time resource with zero durations.
    ///
    /// Initializes the clock used to measure the next update.
    pub fn new() -> Self {
        Self {
            delta: Duration::ZERO,
            elapsed: Duration::ZERO,
            last_update: Instant::now(),
        }
    }

    /// Returns the duration of the most recent application update.
    ///
    /// This is the duration by which [`elapsed`](Self::elapsed) increased during
    /// the most recent update. It is measured using a monotonic clock unless the
    /// application is configured to use a fixed delta.
    ///
    /// Returns [`Duration::ZERO`](Duration::ZERO) before the first update.
    pub fn delta(&self) -> Duration {
        self.delta
    }

    /// Returns the duration of the most recent application update in seconds.
    ///
    /// This is equivalent to [`delta`](Self::delta) converted to `f32` seconds.
    pub fn delta_seconds(&self) -> f32 {
        self.delta.as_secs_f32()
    }

    /// Returns the total duration accumulated across application updates.
    ///
    /// This value increases by the delta of each update and starts at zero when
    /// the resource is created.
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    /// Returns the total elapsed duration in seconds.
    ///
    /// This is equivalent to [`elapsed`](Self::elapsed) converted to `f32`
    /// seconds.
    pub fn elapsed_seconds(&self) -> f32 {
        self.elapsed.as_secs_f32()
    }

    /// Returns the approximate number of updates per second.
    ///
    /// Returns `0.0` if the delta is zero.
    pub fn fps(&self) -> f32 {
        if self.delta.is_zero() {
            0.0
        } else {
            1.0 / self.delta.as_secs_f32()
        }
    }

    /// Updates the time resource using the elapsed time since the previous update.
    ///
    /// Advances the accumulated duration and resets the clock for the next update.
    pub(crate) fn update(&mut self) {
        let now = Instant::now();
        let delta = now.duration_since(self.last_update);
        self.last_update = now;
        self.advance(delta);
    }

    /// Advances the time resource by the specified duration.
    ///
    /// Sets the delta to `delta` and adds it to the accumulated elapsed duration.
    pub(crate) fn advance(&mut self, delta: Duration) {
        self.delta = delta;
        self.elapsed += delta;
    }
}

impl Default for Time {
    fn default() -> Self {
        Self::new()
    }
}