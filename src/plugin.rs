//! Plugin support for extending application setup.
//!
//! Provides the [`Plugin`] trait, which allows reusable extensions to
//! configure an application.
//!
//! Plugins encapsulate application configuration so that related resources,
//! startup routines, and systems can be registered together and reused across
//! applications.
//!
//! A plugin is registered through [`App::add_plugin`], which immediately
//! invokes its [`Plugin::build`] method.

use crate::app::App;

/// A reusable extension that configures an application.
///
/// Plugins provide a way to group related application setup into reusable
/// units. They can register resources, startup routines, systems, and other
/// plugins through the application passed to [`Plugin::build`].
///
/// A plugin is built when it is added to an application with
/// [`App::add_plugin`].
pub trait Plugin {
    /// Configures the application when the plugin is registered.
    ///
    /// Called by [`App::add_plugin`] immediately when the plugin is added.
    /// The plugin can use the mutable application reference to register
    /// resources, startup routines, systems, or additional plugins.
    ///
    /// The method is called once for each registration; the application
    /// does not automatically rebuild plugins during subsequent updates.
    fn build(&self, app: &mut App);
}