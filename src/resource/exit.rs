//! Application exit handling.
//!
//! Provides [`Exit`], a resource used to request and inspect application
//! termination.
//!
//! The application checks this resource after each update when running its
//! main loop. Requesting termination sets a flag that remains set for the
//! lifetime of the resource.
//!
//! The resource is created automatically when a
//! [`World`](crate::world::World) is initialized and can be accessed by
//! systems through [`Res`](crate::system::param::res::Res) or
//! [`ResMut`](crate::system::param::res::ResMut).

use worldweft_macros::Resource;

/// Tracks whether application termination has been requested.
///
/// The resource stores a flag that can be set through [`request`](Self::request)
/// and inspected through [`requested`](Self::requested).
///
/// Once requested, termination remains requested; the flag cannot be reset
/// through the public API.
///
/// The application checks this resource when deciding whether to continue
/// its main execution loop.
#[derive(Debug, Resource)]
pub struct Exit {
    /// Whether application termination has been requested.
    requested: bool,
}

impl Exit {
    /// Creates an exit resource with termination not yet requested.
    pub fn new() -> Self {
        Self { requested: false }
    }

    /// Requests application termination.
    ///
    /// Sets the termination flag to `true`. Repeated calls have no additional
    /// effect.
    pub fn request(&mut self) {
        self.requested = true;
    }

    /// Returns whether application termination has been requested.
    ///
    /// Returns `true` after [`request`](Self::request) has been called.
    pub fn requested(&self) -> bool {
        self.requested
    }
}

impl Default for Exit {
    fn default() -> Self {
        Self::new()
    }
}