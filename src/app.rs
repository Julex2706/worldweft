//! Application configuration and execution.
//!
//! Provides [`App`], the main entry point for configuring and running an ECS
//! application. An application owns a [`World`] and manages its resources,
//! startup routines, systems, plugins, and execution loop.
//!
//! The application can be run with [`App::run`] to process terminal input
//! continuously, or advanced manually with [`App::update`] and
//! [`App::run_frames`].
//!
//! # Frame execution
//!
//! Each application update performs the following operations in order:
//!
//! 1. Runs registered startup routines on the first update only.
//! 2. Updates the [`Time`] resource.
//! 3. Processes pending keyboard input and updates the [`Input`] resource.
//! 4. Executes registered systems in registration order.
//! 5. Applies deferred commands issued by systems.
//! 6. Advances event queues, making newly sent events available to systems
//!    during the next update.
//!
//! This ordering determines when changes made by systems become visible and
//! when events can be read.
//!
//! # Example
//!
//! ```
//! use worldweft::prelude::*;
//!
//! let mut app = App::new();
//! app.add_startup(|world| {
//!     // Initialize the world.
//! });
//!
//! # app.add_system(|mut exit: ResMut<Exit>| exit.request());
//! app.add_system(|time: Res<Time>| {
//!     // Update application logic.
//! });
//! app.run();
//! ```

use crate::plugin::Plugin;
use crate::resource::Resource;
use crate::resource::input::{Input, Key, KeyEvent, KeyEventKind, KeyModifiers};
use crate::resource::time::Time;
use crate::system::{IntoSystem, System};
use crate::world::World;
use crossterm::event::{
    self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use crossterm::terminal::{disable_raw_mode, enable_raw_mode, supports_keyboard_enhancement};
use std::collections::VecDeque;
use std::io::Write;
use std::rc::Rc;
use std::time::{Duration, Instant};
use std::{io, thread};

/// The main entry point for configuring and running an ECS application.
///
/// An application owns a [`World`] and manages its resources, startup
/// routines, systems, plugins, and execution loop.
///
/// Create an application with [`App::new`], configure it by registering
/// resources, startup routines, systems, and plugins, and then run it with
/// [`App::run`] or advance it manually with [`App::update`] and
/// [`App::run_frames`].
///
/// Systems execute in the order in which they are registered. Each update
/// also handles time and input updates, applies deferred commands, and
/// advances event queues.
///
/// The application provides both terminal-based execution and methods for
/// manually controlling updates, which can be useful for testing or other
/// forms of execution.
pub struct App {
    /// The world owned and managed by this application.
    world: Rc<World>,

    /// Functions executed once during the first application update.
    startup: Vec<fn(&mut World)>,

    /// Systems executed in registration order during each update.
    systems: Vec<System>,

    /// Whether the startup routines have already been executed.
    started: bool,

    /// Target duration of each frame in the terminal execution loop.
    frame_duration: Duration,

    /// Optional fixed time delta used instead of measuring elapsed time.
    fixed_delta: Option<Duration>,

    /// Terminal keyboard events waiting to be processed.
    terminal_events: Vec<KeyEvent>,

    /// Queued batches of scripted keyboard events.
    ///
    /// Scripted input takes precedence over terminal input.
    scripted_input: VecDeque<Vec<KeyEvent>>,

    /// Determines wheather Ctrl+C exits the loop
    ctrl_c_exits: bool,
}

/// Obtains mutable access to the world when its reference count is one.
///
/// # Panics
///
/// Panics if another strong reference to the world is still alive.
fn unique(world: &mut Rc<World>) -> &mut World {
    Rc::get_mut(world).expect("a system parameter was kept alive after its system returned")
}

impl App {
    // --- Construction and setup ---

    /// Creates a new application with default settings.
    ///
    /// The application starts with a new [`World`], no registered startup
    /// routines or systems, and no queued input.
    ///
    /// The default frame duration is 50 milliseconds. Time updates use the
    /// actual elapsed time unless a fixed delta is configured with
    /// [`App::set_fixed_delta`].
    ///
    /// The world's built-in resources are initialized when the world is created.
    ///
    /// Returns the newly created application.
    pub fn new() -> Self {
        Self {
            world: Rc::new(World::new()),
            startup: Vec::new(),
            systems: Vec::new(),
            started: false,
            frame_duration: Duration::from_millis(50),
            fixed_delta: None,
            terminal_events: Vec::new(),
            scripted_input: VecDeque::new(),
            ctrl_c_exits: true,
        }
    }

    /// Inserts a resource into the application's [`World`].
    ///
    /// If a resource of the same type already exists, it is replaced.
    ///
    /// This is a convenience method for inserting resources before or during
    /// application execution without accessing the world directly.
    ///
    /// Returns the application for method chaining.
    pub fn insert_resource<T: Resource>(&mut self, value: T) -> &mut Self {
        self.world_mut().insert_resource(value);
        self
    }

    /// Registers a function to run during application startup.
    ///
    /// Startup routines are executed in registration order, once, during the
    /// first call to [`App::update`]. They receive mutable access to the
    /// application's [`World`] and can use it to initialize entities,
    /// components, and resources.
    ///
    /// Register startup routines before the first update. Routines registered
    /// after startup has already occurred are not executed.
    ///
    /// Returns the application for method chaining.
    pub fn add_startup(&mut self, f: fn(&mut World)) -> &mut Self {
        self.startup.push(f);
        self
    }

    /// Registers a system to be executed during application updates.
    ///
    /// The supplied function or closure is converted into a system through
    /// [`IntoSystem`]. Systems are executed in registration order during each
    /// call to [`App::update`].
    ///
    /// A system can declare parameters to access resources, query entities,
    /// access individual matching entities, or issue deferred world commands.
    ///
    /// System parameter access conflicts are checked when the system is
    /// converted. Registering a system with conflicting access can therefore
    /// cause a panic.
    ///
    /// Returns the application for method chaining.
    pub fn add_system<M>(&mut self, system: impl IntoSystem<M>) -> &mut Self {
        self.systems.push(system.into_system());
        self
    }

    /// Registers a plugin with the application.
    ///
    /// The plugin's [`Plugin::build`] method is called immediately, allowing
    /// it to configure the application by registering resources, startup
    /// routines, systems, or other plugins.
    ///
    /// Plugins are built in the order in which they are added. Their registered
    /// systems and startup routines follow the normal execution ordering.
    ///
    /// Returns the application for method chaining.
    pub fn add_plugin(&mut self, plugin: impl Plugin) -> &mut Self {
        plugin.build(self);
        self
    }

    /// Sets the target duration of each frame when running the application.
    ///
    /// During [`App::run`], the application sleeps for the remaining duration
    /// after processing a frame, if any. If processing takes longer than the
    /// configured duration, the application does not sleep.
    ///
    /// This setting controls the pacing of the terminal execution loop. It does
    /// not affect manually executed updates through [`App::update`] or
    /// [`App::run_frames`], nor does it determine the value of the [`Time`]
    /// resource's delta.
    ///
    /// Returns the application for method chaining.
    pub fn set_frame_duration(&mut self, duration: Duration) -> &mut Self {
        self.frame_duration = duration;
        self
    }

    /// Sets whether Ctrl+C requests application termination.
    ///
    /// When enabled, Ctrl+C requests termination during the terminal execution
    /// loop. The key event is still included in the input processed that frame.
    ///
    /// Returns the application for method chaining.
    pub fn set_ctrl_c_exits(&mut self, enabled: bool) -> &mut Self {
        self.ctrl_c_exits = enabled;
        self
    }

    // --- World access ---

    /// Returns an immutable reference to the application's [`World`].
    ///
    /// This allows inspecting entities, components, and resources without
    /// obtaining mutable access to the world.
    pub fn world(&self) -> &World {
        &self.world
    }

    /// Returns a mutable reference to the application's [`World`].
    ///
    /// Mutable access is only available when no system parameter or other
    /// internal world handle is still alive. The application requires unique
    /// ownership of the world to provide mutable access.
    ///
    /// # Panics
    ///
    /// Panics if a system parameter was kept alive after its system returned,
    /// or if another shared reference to the world's internal ownership is
    /// still held.
    pub fn world_mut(&mut self) -> &mut World {
        unique(&mut self.world)
    }

    /// Returns whether application termination has been requested.
    ///
    /// This delegates to [`World::exit_requested`]. The request can be made
    /// through the world's [`Exit`](crate::resource::exit::Exit) resource
    /// or by calling [`World::request_exit`].
    ///
    /// This method only reports the request; it does not stop the application
    /// by itself. The terminal execution loop checks the request between
    /// frames.
    pub fn exit_requested(&self) -> bool {
        self.world.exit_requested()
    }

    // --- Running ---

    /// Runs the application until an exit is requested.
    ///
    /// Enters terminal raw mode and enables keyboard enhancement when the
    /// terminal supports it. The application then repeatedly reads keyboard
    /// events, executes an update, flushes terminal output, and waits for the
    /// remainder of the configured frame duration.
    ///
    /// A Ctrl+C key event requests application termination. The event is still
    /// included in the input processed during that frame.
    ///
    /// Terminal settings are restored when the method returns, including when
    /// an error occurs after terminal initialization.
    ///
    /// # Errors
    ///
    /// Returns an error if terminal raw mode cannot be enabled, keyboard event
    /// polling or reading fails, or flushing terminal output fails.
    ///
    /// Failure to enable keyboard enhancement is handled silently; the
    /// application continues without enhanced keyboard events.
    pub fn run(&mut self) -> io::Result<()> {
        let guard = TerminalGuard::enter()?;
        if let Some(input) = self.world_mut().get_resource_mut::<Input>() {
            input.set_release_events(guard.enhanced);
        }
        let result = self.run_loop();
        drop(guard);
        result
    }

    /// Runs the terminal execution loop until an exit is requested.
    ///
    /// Reads terminal events, executes application updates, flushes standard
    /// output, and waits for the remaining frame duration.
    ///
    /// # Errors
    ///
    /// Returns an error if reading terminal input or flushing standard output
    /// fails.
    fn run_loop(&mut self) -> io::Result<()> {
        while !self.world.exit_requested() {
            let frame_start = Instant::now();
            let events = read_key_events()?;
            if self.ctrl_c_exits && events.iter().any(is_ctrl_c) {
                self.world_mut().request_exit();
            }
            self.terminal_events.extend(events);
            self.update();
            io::stdout().flush()?;
            if let Some(rest) = self.frame_duration.checked_sub(frame_start.elapsed()) {
                thread::sleep(rest);
            }
        }
        Ok(())
    }

    /// Runs the application for a specified number of frames.
    ///
    /// Calls [`App::update`] exactly `frames` times. Does not enter terminal
    /// raw mode, read terminal input, or wait for the configured frame duration.
    ///
    /// This is useful for running the application for a predetermined number
    /// of updates, such as during tests or other manually controlled execution.
    ///
    /// The method does not stop early if an exit has been requested.
    pub fn run_frames(&mut self, frames: usize) {
        for _ in 0..frames {
            self.update();
        }
    }

    /// Executes one application frame.
    ///
    /// On the first call, executes all registered startup routines in
    /// registration order. Subsequent calls do not execute them again.
    ///
    /// Each update then performs the following operations:
    ///
    /// 1. Updates the [`Time`] resource using the configured fixed delta, if
    ///    present, or the actual elapsed time otherwise.
    /// 2. Processes one queued batch of scripted input, if available.
    ///    Otherwise, processes accumulated terminal input.
    /// 3. Updates the [`Input`] resource with the processed keyboard events.
    /// 4. Executes all registered systems in registration order.
    /// 5. Applies deferred commands issued by systems.
    /// 6. Advances event queues, making events sent during this frame readable
    ///    during the next frame's system execution.
    ///
    /// Scripted input takes precedence over accumulated terminal input. When a
    /// scripted batch is processed, terminal events remain queued until a
    /// subsequent update has no scripted batch to process.
    ///
    /// This method does not read terminal input or wait between frames.
    pub fn update(&mut self) {
        if !self.started {
            self.started = true;
            let world = unique(&mut self.world);
            for startup in &self.startup {
                startup(world);
            }
        }

        let fixed = self.fixed_delta;
        if let Some(delta) = fixed {
            if let Some(time) = self.world_mut().get_resource_mut::<Time>() {
                time.advance(delta);
            }
        } else {
            self.world_mut().update_time();
        }

        let events = self.poll_input();
        if let Some(input) = self.world_mut().get_resource_mut::<Input>() {
            input.update(events);
        }

        for system in &mut self.systems {
            system(&self.world);
        }

        let world = self.world_mut();
        world.apply_commands();
        world.advance_events();
    }

    /// Retrieves the next batch of keyboard events to process.
    ///
    /// Returns the oldest scripted input batch if one is queued. Otherwise,
    /// returns all accumulated terminal events and clears the terminal event
    /// queue.
    fn poll_input(&mut self) -> Vec<KeyEvent> {
        match self.scripted_input.pop_front() {
            Some(events) => events,
            None => std::mem::take(&mut self.terminal_events),
        }
    }

    // --- Testing: deterministic time and scripted input ---

    /// Sets an optional fixed time delta for application updates.
    ///
    /// When a fixed delta is configured, each update advances the [`Time`]
    /// resource by that duration instead of measuring the actual time elapsed
    /// since the previous update.
    ///
    /// Passing `None` restores real-time updates, in which the elapsed time is
    /// measured automatically.
    ///
    /// This is useful for deterministic execution, such as tests or simulations
    /// that require a consistent time step. It affects time tracking only; it
    /// does not change the pacing of [`App::run`].
    ///
    /// Returns the application for method chaining.
    pub fn set_fixed_delta(&mut self, delta: Option<Duration>) -> &mut Self {
        self.fixed_delta = delta;
        self
    }

    /// Queues keyboard keys to be processed during future application updates.
    ///
    /// Each call adds a separate batch to the scripted input queue. At most one
    /// batch is processed per update, in the order in which batches were queued.
    ///
    /// Each key is converted into a [`KeyEvent`] with no modifier keys set.
    /// For input that requires explicit modifiers or event kinds, use
    /// [`App::feed_events`] instead.
    ///
    /// Scripted input takes precedence over terminal input while queued batches
    /// remain available.
    ///
    /// Returns the application for method chaining.
    pub fn feed_keys(&mut self, keys: impl IntoIterator<Item = Key>) -> &mut Self {
        let events = keys
            .into_iter()
            .map(|key| KeyEvent::new(key, KeyModifiers::NONE))
            .collect();
        self.scripted_input.push_back(events);
        self
    }

    /// Queues text to be processed as keyboard input during future updates.
    ///
    /// Each character is converted into a character key event. Uppercase
    /// characters are assigned the Shift modifier; all other characters are
    /// assigned no modifiers.
    ///
    /// The resulting events are queued as a single batch. Each call adds a
    /// separate batch, and at most one batch is processed per update.
    ///
    /// This method provides a convenient way to simulate typed text. For
    /// more control over individual keyboard events, use
    /// [`App::feed_events`].
    ///
    /// Returns the application for method chaining.
    pub fn feed_input(&mut self, text: impl AsRef<str>) -> &mut Self {
        let events = text
            .as_ref()
            .chars()
            .map(|c| {
                let modifiers = if c.is_uppercase() {
                    KeyModifiers::SHIFT
                } else {
                    KeyModifiers::NONE
                };
                KeyEvent::new(Key::Char(c), modifiers)
            })
            .collect();
        self.scripted_input.push_back(events);
        self
    }

    /// Queues keyboard events to be processed during future application updates.
    ///
    /// Each call adds a separate batch to the scripted input queue. At most one
    /// batch is processed per update, in the order in which batches were queued.
    ///
    /// Unlike [`App::feed_keys`] and [`App::feed_input`], this method preserves
    /// the supplied [`KeyEvent`] values, including their key codes, modifiers,
    /// and event kinds.
    ///
    /// Scripted input takes precedence over terminal input while queued batches
    /// remain available.
    ///
    /// Returns the application for method chaining.
    pub fn feed_events(&mut self, events: impl IntoIterator<Item = KeyEvent>) -> &mut Self {
        self.scripted_input.push_back(events.into_iter().collect());
        self
    }
}

/// Creates an application with the default settings.
///
/// Equivalent to calling [`App::new`].
impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

// --- Terminal handling ---

/// Manages terminal settings that must be restored after application execution.
struct TerminalGuard {
    /// Whether keyboard enhancement was successfully enabled.
    enhanced: bool,
}

impl TerminalGuard {
    /// Enables terminal raw mode and attempts to enable keyboard enhancement.
    ///
    /// Keyboard enhancement is optional. If the terminal does not support it
    /// or enabling it fails, raw mode is still enabled and the guard is created
    /// without keyboard enhancement.
    ///
    /// # Errors
    ///
    /// Returns an error if terminal raw mode cannot be enabled.
    fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let enhanced = supports_keyboard_enhancement().unwrap_or(false)
            && crossterm::execute!(
                io::stdout(),
                PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
            )
            .is_ok();
        Ok(Self { enhanced })
    }
}

/// Restores terminal settings when the guard is dropped.
///
/// Disables keyboard enhancement if it was enabled, then disables raw mode.
/// Restoration errors are ignored.
impl Drop for TerminalGuard {
    fn drop(&mut self) {
        if self.enhanced {
            let _ = crossterm::execute!(io::stdout(), PopKeyboardEnhancementFlags);
        }
        let _ = disable_raw_mode();
    }
}

/// Reads all currently available terminal keyboard events.
///
/// Polls without waiting and collects key events until no more events are
/// immediately available. Other terminal event types are ignored.
///
/// # Errors
///
/// Returns an error if polling or reading terminal events fails.
fn read_key_events() -> io::Result<Vec<KeyEvent>> {
    let mut keys = Vec::new();
    while event::poll(Duration::ZERO)? {
        if let Event::Key(key) = event::read()? {
            keys.push(key);
        }
    }
    Ok(keys)
}

/// Returns whether a keyboard event represents Ctrl+C.
///
/// Both lowercase and uppercase character codes are accepted. Key release
/// events are excluded.
fn is_ctrl_c(event: &KeyEvent) -> bool {
    event.kind != KeyEventKind::Release
        && matches!(event.code, Key::Char('c' | 'C'))
        && event.modifiers.contains(KeyModifiers::CONTROL)
}
