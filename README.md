# Worldweft

A small entity–component–system library for terminal text games, written in Rust.

The crate provides generational entities, typed components and resources, system parameters, filtered queries, deferred world commands, entity hierarchies, typed events, keyboard input, frame timing, and a plugin interface. It includes a terminal-driven application loop, while leaving game rendering and game-specific logic to the application.

## Contents

- [Features](#features)
- [Quick start](#quick-start)
- [Core concepts](#core-concepts)
- [Application lifecycle](#application-lifecycle)
- [Entities and components](#entities-and-components)
- [Resources](#resources)
- [Systems and system parameters](#systems-and-system-parameters)
- [Queries and filters](#queries-and-filters)
- [Single-entity access](#single-entity-access)
- [Deferred commands](#deferred-commands)
- [Entity hierarchies](#entity-hierarchies)
- [Events](#events)
- [Keyboard input](#keyboard-input)
- [Time and shutdown](#time-and-shutdown)
- [Plugins](#plugins)
- [Public API reference](#public-api-reference)

## Features

- **Generational entity identifiers** prevent stale entity handles from referring to a later entity that reuses the same storage slot.
- **Typed components and resources** let you define game data using ordinary Rust types.
- **System parameters** provide typed access to resources and entity data without manually passing the world to every system.
- **Filtered queries** support component reads, writes, entity identifiers, and composable filters. `Or` combines alternative query data or filters, while `Xor` matches entities satisfying exactly one of two alternatives. The optional `or_data` feature enables both `Or` and `Xor` to combine query data.
- **Access conflict checking** detects incompatible parameters within a system when that system is registered.
- **Deferred commands** let systems request structural world changes without applying them while systems are executing.
- **Parent-child hierarchies** keep `ChildOf` and `Children` relationships synchronized when changed through world operations.
- **Typed, double-buffered events** let systems communicate across frames without consuming events as they read them.
- **Keyboard state tracking** exposes pressed keys, key transitions, typed characters, and modifiers.
- **Deterministic frame stepping** supports tests and scripted input without entering terminal raw mode.
- **Plugins** group reusable application setup.

### Cargo features

- **`or_data`** (disabled by default) enables `Or` and `Xor` as query data. Both can yield either a `Left(L)` or `Right(R)` value. Without this feature, both are available only for combining query filters.

## Quick start

The prelude contains the types and macros commonly needed to build an application.

```rust
use worldweft::prelude::*;

struct Player;

struct Position {
    x: i32,
    y: i32,
}

make_component!(Player, Position);

fn setup(world: &mut World) {
    world
        .spawn()
        .insert(Player)
        .insert(Position { x: 4, y: 2 });
}

fn report_player(player: Single<&Position, With<Player>>) {
    println!("Player position: ({}, {})", player.x, player.y);
}

fn main() {
    let mut app = App::new();

    app.add_startup(setup)
        .add_system(report_player);

    // Run one frame without starting the terminal input loop.
    app.run_frames(1);
}
```

`setup` runs once, before the first frame's systems. `report_player` runs during that frame and receives access to the unique entity carrying `Player`. `Single` requires exactly one match; the system will panic if there are none or more than one.

For an interactive application, replace `run_frames` with `run` and arrange for the game to request shutdown when appropriate. `run` enters terminal raw mode and reads keyboard events.

## Core concepts

| Concept     | Purpose                                                                     |
|-------------|-----------------------------------------------------------------------------|
| `App`       | Owns the world, registers startup functions and systems, and drives frames. |
| `World`     | Stores entities, components, and resources.                                 |
| `Entity`    | A lightweight, generational identifier for an entity.                       |
| `Component` | Data attached to individual entities.                                       |
| `Resource`  | Application-wide data stored once per type.                                 |
| `Systems`   | Functions or closures that operate on the world through typed parameters.   |
| `Query`     | Retrieves or iterates over entities matching component requirements.        |
| `Commands`  | Queues structural changes for the end of the frame.                         |
| `Events`    | Stores typed events that systems can read across frame boundaries.          |
| `Plugin`    | Encapsulates reusable application configuration.                            |

Components describe individual entities. Resources describe state shared by the application. Systems contain the logic that operates on both.

## Application lifecycle

Create an application with `App::new`. The application creates its `World` and inserts the built-in `Time`, `Input`, `Events`, and `Exit` resources.

Register startup functions and systems, then choose how to advance the application:

- `App::update` executes one frame.
- `App::run_frames` executes an exact number of frames without terminal setup or frame pacing.
- `App::run` runs the terminal-driven loop until shutdown is requested.

### Frame order

Every call to `App::update` performs these steps in order:

1. **Startup functions** run in registration order, on the first update only.
2. **Time** is updated.
3. **Input** is updated from one queued scripted-input frame, if available; otherwise pending terminal events are used.
4. **Systems** execute in registration order.
5. **Deferred commands** are applied.
6. **Event queues** advance.

This order has a few important consequences:

- Startup functions run before the first frame's systems, and are not run again.
- World changes queued through `Commands`, including resource insertions and removals, are applied after all systems have finished executing.
- Events sent by a system become readable during the following frame.
- Every system in that following frame can read the same events. Reading does not consume them.

### Registering application logic

`App::add_startup` accepts a function with the signature `fn(&mut World)`. It runs once, before the first frame's systems.

`App::add_system` accepts a function or closure whose parameters are supported system parameter types. Systems run in the order in which they are registered.

`App::insert_resource` inserts an application resource, replacing any existing resource of the same type.

`App::add_plugin` builds a plugin immediately. See [Plugins](#plugins).

### Frame pacing and deterministic updates

`App::set_frame_duration` sets the target duration for frames driven by `App::run`. The default is 50 milliseconds. If a frame finishes early, the loop sleeps for the remaining duration. This setting does not affect manual updates or the value reported by `Time`.

`App::set_fixed_delta(Some(duration))` makes each update advance `Time` by exactly that duration. Use `None` to return to real elapsed time. This is useful for deterministic simulation and tests.

### Scripted input

The `feed_*` methods queue input one frame at a time. Each update consumes at most one queued input batch. If a scripted batch is queued, it takes precedence over terminal events for that frame.

- `feed_keys` queues presses for the specified `Key` values.
- `feed_input` queues the characters in a string as key presses. Uppercase characters are given the Shift modifier.
- `feed_events` queues raw `KeyEvent` values, including explicit press and release events.

An empty scripted batch can be used as an idle frame. When the input source does not provide real release events, keys pressed in the previous frame are released on the next update.

## Entities and components

### Entities

An `Entity` is a small, copyable identifier containing an internal slot index and generation. Its fields are private; applications should store and pass the identifier rather than inspect its representation.

When an entity is despawned, its slot may be reused. The new entity receives a different generation, so an old identifier does not become valid again merely because its slot is reused.

Use `World::is_alive` to check whether an identifier currently refers to a living entity. `World::entity_count` returns the number of living entities.

### Components

A component is any `'static` type that implements `Component`. Components are attached to entities, and each entity can have at most one component of a given type.

Use `make_component!` to implement the marker trait for your own types:

```rust
use worldweft::prelude::*;

struct Health(u32);
struct Position { x: i32, y: i32 }

make_component!(Health, Position);
```

No particular fields, derives, or data representation are required by the component trait.

### Spawning and direct world access

`World::spawn` creates an entity immediately and returns an `EntityCommands` handle for configuring it:

```rust
fn setup(world: &mut World) {
    let player = world
        .spawn()
        .insert(Position { x: 0, y: 0 })
        .id();

    // `player` is a live entity identifier and can be stored in other data.
    assert!(world.is_alive(player));
}
```

`EntityCommands::insert` inserts or replaces a component. `EntityCommands::remove` removes a component if present. Both return the handle, allowing calls to be chained.

The world also provides direct component operations:

| Method                            | Behavior                                                 |
|-----------------------------------|----------------------------------------------------------|
| `get_component::<T>(entity)`      | Returns an optional immutable borrow of the component.   |
| `get_component_mut::<T>(entity)`  | Returns an optional mutable reference to the component.  |
| `insert_component(entity, value)` | Inserts or replaces a component.                         |
| `remove_component::<T>(entity)`   | Removes a component and reports whether one was present. |

Component lookups return `None` when the entity is not alive or does not contain the requested component. `insert_component` and `remove_component` require a live entity; invalid entity use can panic.

`World::despawn` removes an entity and its components. Its children, if any, are detached and remain alive as roots. `World::despawn_recursive` removes the entity and all of its descendants.

## Resources

A resource is application-wide data stored once per type in the world. Any `'static` type can be made a resource with `make_resource!`:

```rust
use worldweft::prelude::*;

struct Score(u32);
make_resource!(Score);

fn setup(app: &mut App) {
    app.insert_resource(Score(0));
}
```

The `Resource` trait is a marker trait. It does not require a particular structure or derive.

The world provides resource operations parallel to component operations:

| Method                    | Behavior                                      |
|---------------------------|-----------------------------------------------|
| `has_resource::<T>()`     | Checks whether the resource exists.           |
| `get_resource::<T>()`     | Returns an optional immutable borrow.         |
| `get_resource_mut::<T>()` | Returns an optional mutable reference.        |
| `insert_resource(value)`  | Inserts or replaces the resource.             |
| `remove_resource::<T>()`  | Removes and returns the resource, if present. |

Systems normally access resources through `Res` and `ResMut`. See [System parameters](#systems-and-system-parameters).

## Systems and system parameters

A system is a function or closure registered with `App::add_system`. Its parameters declare the data it needs from the world.

The `IntoSystem` trait performs the conversion into a runnable system. Supported systems have zero to twelve parameters. Parameter access requirements are checked when the system is registered; incompatible combinations cause registration to panic.

Conflict checking applies to parameters within the same system. For example, a system cannot request both shared and mutable access to the same resource. Component queries that are provably disjoint through `With` and `Without` filters can be used together even when their component access would otherwise conflict.

### Resource parameters

- `Res<T>` provides shared access to a resource.
- `ResMut<T>` provides exclusive mutable access to a resource.
- `Option<Res<T>>` provides optional shared access to a resource. It yields `None` if the resource is absent.
- `Option<ResMut<T>>` provides optional exclusive mutable access to a resource. It yields `None` if the resource is absent.

Both dereference to the underlying resource value:

```rust
use worldweft::prelude::*;

struct Score(u32);
make_resource!(Score);

fn award_point(mut score: ResMut<Score>) {
    score.0 += 1;
}

fn inspect_score(score: Res<Score>) {
    println!("Score: {}", score.0);
}

fn optional_score(score: Option<Res<Score>>) {
  if let Some(score) = score {
    println!("Score: {}", score.0);
  }
}

fn optional_score_mut(mut score: Option<ResMut<Score>>) {
  if let Some(mut score) = score {
    score.0 += 1;
  }
}
```

A resource requested through `Res<T>` or `ResMut<T>` must exist when the system runs; otherwise, the system panics. Optional resource parameters return `None` when the requested resource is absent. The application creates the built-in resources automatically; custom resources can be inserted through `App::insert_resource` or `World::insert_resource`.

### System parameter overview

| Parameter           | Purpose                                                        |
|---------------------|----------------------------------------------------------------|
| `Res<T>`            | Shared access to a resource.                                   |
| `ResMut<T>`         | Mutable access to a resource.                                  |
| `Option<Res<T>>`    | Optional shared access to a resource.                          |
| `Option<ResMut<T>>` | Optional mutable access to a resource.                         |
| `Query<D, F>`       | Access to zero or more matching entities.                      |
| `Single<D, F>`      | Access to exactly one matching entity.                         |
| `Commands`          | Queue entity and world modifications for the end of the frame. |

`D` describes the data fetched from an entity. Common forms include `&T`, `&mut T`, `Entity`, and tuples combining these items. `F` is an optional filter and defaults to `()` (no additional filter).

## Queries and filters

`Query` provides access to entities matching a data specification and an optional filter.

```rust
use worldweft::prelude::*;

struct Player;
struct Enemy;
struct Position { x: i32, y: i32 }

make_component!(Player, Enemy, Position);

fn inspect_players(players: Query<(Entity, &Position), With<Player>>) {
    for (entity, position) in players.iter() {
        println!("{entity:?}: ({}, {})", position.x, position.y);
    }
}
```

### Query data

The query data determines what each match yields:

- `()` matches every alive entity and yields no query data.
- `&T` reads a component.
- `&mut T` reads and mutates a component.
- `Entity` yields the entity identifier.
- `Option<D>` optionally fetches query data. It yields `Some` when the entity matches `D`, or `None` otherwise. Missing optional components do not exclude an entity from the query.
- Tuples combine multiple query items, for example `(Entity, &Position)` or `(&Position, &mut Velocity)`.
- `Or<L, R>` combines alternative query data. This functionality requires the `or_data` feature. When an entity matches both alternatives, the left alternative takes precedence; otherwise, the matching alternative is returned as `Or::Left` or `Or::Right`.
- `Xor<L, R>` combines exclusive query data. This functionality requires the `or_data` feature. An entity matches only when exactly one alternative matches, and the corresponding value is returned as `Xor::Left` or `Xor::Right`.

A query matches entities that satisfy its required query data and filter.
Optional query data does not exclude entities when its component is absent.
Unit query data matches every alive entity without fetching any data.
Alternative query data matches when either alternative matches. Exclusive query data matches only when exactly one alternative matches.

### Filters

- `With<T>` matches entities that have component `T`.
- `Without<T>` matches entities that do not have component `T`.
- `()` matches without additional filtering.
- `Or<L, R>` combines two filters and matches entities that satisfy either filter. This functionality is always available, regardless of whether the `or_data` feature is enabled. Unlike tuples, which require every filter to match, `Or` requires only one.
- `Xor<L, R>` combines two filters and matches entities that satisfy exactly one of the filters. Entities matching both filters, or neither filter, do not match. This functionality is always available.

Filters do not add their component types to the returned query data. Filters can be combined in tuples; every filter in the tuple must match.

```rust
use worldweft::prelude::*;

struct Enemy;
struct Player;
struct Position { x: i32, y: i32 }

make_component!(Enemy, Player, Position);

fn movable_enemies(
    enemies: Query<&Position, (With<Enemy>, Without<Player>)>,
) {
    for position in enemies.iter() {
        println!("Enemy at {}, {}", position.x, position.y);
    }
}
```

### Query methods

| Method               | Behavior                                                                                                                                 |
|----------------------|------------------------------------------------------------------------------------------------------------------------------------------|
| `get(entity)`        | Returns query data if the entity is alive and matches.                                                                                   |
| `get_many(entities)` | Returns data for each matching input entity, preserving input order and repeated identifiers. Non-matching or dead entities are omitted. |
| `has(entity)`        | Checks whether the entity matches.                                                                                                       |
| `iter()`             | Iterates over all matching entities.                                                                                                     |
| `count()`            | Counts matching entities.                                                                                                                |
| `is_empty()`         | Checks whether there are no matches.                                                                                                     |
| `get_mut(entity)`    | Returns mutable query data when the query data supports mutable access.                                                                  |
| `iter_mut()`         | Iterates over mutable query data when supported.                                                                                         |

Do not rely on query iteration order. A query may use whichever available component storage is most efficient for finding candidates.

## Single-entity access

`Single<D, F>` is a system parameter for cases where exactly one entity must match. It is useful when a system operates on a unique player, camera, cursor, or other singleton entity.

```rust
use worldweft::prelude::*;

struct Player;
struct Position { x: i32, y: i32 }

make_component!(Player, Position);

fn move_player(mut player: Single<&mut Position, With<Player>>) {
    player.x += 1;
}
```

`Single` dereferences to its query item, so fields and methods of the underlying item can be accessed directly. `into_inner` consumes the wrapper and returns the query item, which is useful when destructuring a tuple:

```rust
fn move_player(mut player: Single<(Entity, &mut Position), With<Player>>) {
    let (entity, mut position) = player.into_inner();
    position.x += 1;
    println!("Moved {entity:?}");
}
```

The system panics when it runs if zero or more than one entity matches.

## Deferred commands

Systems execute while the world is being accessed by other systems. Structural changes made through `Commands` are therefore queued and applied after all systems have finished for the frame.

```rust
use worldweft::prelude::*;

struct Player;
struct Projectile;
struct Position { x: i32, y: i32 }

make_component!(Player, Projectile, Position);

fn fire(mut commands: Commands, players: Query<&Position, With<Player>>) {
    for position in players.iter() {
        commands
            .spawn()
            .insert(Projectile)
            .insert(Position { x: position.x + 1, y: position.y });
    }
}
```

### `Commands`

- `Commands::spawn` reserves an entity identifier immediately and queues its materialization. The returned handle can be used to queue further operations on that entity.
- `Commands::entity(entity)` returns a handle for queuing operations on an existing or reserved entity. The entity is not validated when the handle is created.
- `Commands::insert_resource(value)` queues insertion of a resource, replacing any existing resource of the same type.
- `Commands::remove_resource::<T>()` queues removal of a resource. If the resource is not present, nothing is changed.
- Primitive resources cannot be inserted or removed through `Commands`; such operations are ignored.
- Deferred operations on an entity that is no longer alive when they are applied are skipped.

A deferred entity identifier is available immediately, but the entity is not visible to queries until the queued spawn operation is applied at the end of the frame.

### `EntityCommands`

An `EntityCommands` handle targets one entity. It can:

- return its identifier with `id`;
- insert or replace a component with `insert`;
- remove a component with `remove`;
- create children with `with_children`;
- despawn the entity with `despawn`;
- recursively despawn the entity and its descendants with `despawn_recursive`.

Handles returned by `World::spawn` operate immediately. Handles obtained through `Commands` queue their operations. Immediate operations require the target entity to be alive; using an immediate handle after its entity has been despawned can panic.

### `ChildBuilder`

`EntityCommands::with_children` invokes a closure with a `ChildBuilder`. Calling `ChildBuilder::spawn` creates a child of the entity targeted by the original handle. The builder follows the same immediate or deferred execution mode as that handle.

## Entity hierarchies

The hierarchy components represent both sides of a parent-child relationship:

- `ChildOf` stores the parent identifier on a child.
- `Children` stores the child identifiers on a parent.

Their fields are public, but directly modifying those fields does not update the corresponding component on the other entity. Prefer `EntityCommands::with_children` or insert/remove hierarchy components through the world so the relationship can be maintained.

The world maintains the reciprocal relationship when hierarchy components are inserted or removed through its component-management operations:

- Inserting `ChildOf` attaches the entity to the new parent and detaches it from any previous parent.
- Inserting `Children` replaces the parent's child list and updates each listed child's `ChildOf`.
- Removing `ChildOf` removes the entity from its parent's `Children`.
- Removing `Children` removes the corresponding `ChildOf` components from the listed children.
- Despawning an entity detaches it from its parent and leaves its children alive as roots.
- Recursive despawning removes the complete descendant hierarchy.

A valid hierarchy cannot contain dead entities, duplicate children, self-parenting, or cycles. Invalid hierarchy relationships are rejected by the world operations that establish them.

Example:

```rust
use worldweft::prelude::*;

struct Position { x: i32, y: i32 }
make_component!(Position);

fn setup(world: &mut World) {
    world.spawn().with_children(|children| {
        children.spawn().insert(Position { x: 1, y: 0 });
        children.spawn().with_children(|grandchildren| {
            grandchildren.spawn().insert(Position { x: 2, y: 0 });
        });
    });
}
```

## Events

Events provide typed communication between systems and frames. Define event types with ordinary Rust structs and implement `Event` using `make_event!`:

```rust
use worldweft::prelude::*;

struct Player;
make_component!(Player);

struct PlayerMoved {
    entity: Entity,
    x: i32,
    y: i32,
}

make_event!(PlayerMoved);

struct Position { x: i32, y: i32 }
make_component!(Position);

fn publish_move(
    mut player: Single<(Entity, &mut Position), With<Player>>,
    input: Res<Input>,
    mut events: ResMut<Events>,
) {
    if input.just_pressed(Key::Right) {
        let (entity, mut position) = player.into_inner();
        position.x += 1;
        events.send(PlayerMoved {
            entity,
            x: position.x,
            y: position.y,
        });
    }
}
```

`Events::send` places an event in its pending queue. After the systems finish, the application advances the queues. The event is then readable during the following frame:

```rust
fn consume(events: Res<Events>) {
    for event in events.read::<PlayerMoved>() {
        println!("Player moved to {}, {}", event.x, event.y);
    }
}
```

Reading does not consume an event. Every system in the readable frame can observe it. Events from that readable frame are discarded at the next queue advancement.

`Events::has::<T>()` reports whether at least one event of type `T` is currently readable. Pending events are not included.

The event store is a built-in resource. Use `Res<Events>` to read it and `ResMut<Events>` to send events.

## Keyboard input

The built-in `Input` resource tracks keyboard state and is updated once per application frame.

The `Key` type is a re-export of `crossterm::event::KeyCode`. Common variants include `Key::Char('w')`, `Key::Up`, `Key::Down`, `Key::Left`, `Key::Right`, `Key::Enter`, and `Key::Esc`. The input module also re-exports `KeyEvent`, `KeyEventKind`, and `KeyModifiers` from `crossterm`.

```rust
fn movement(input: Res<Input>) {
    if input.pressed(Key::Char('w')) {
        // Move upward.
    }

    if input.just_pressed(Key::Enter) {
        // Confirm once on the press transition.
    }
}
```

The input API includes:

| Method                | Meaning                                                                     |
|-----------------------|-----------------------------------------------------------------------------|
| `pressed(key)`        | The key is currently down.                                                  |
| `just_pressed(key)`   | The key changed from up to down during this frame.                          |
| `just_released(key)`  | The key changed from down to up during this frame.                          |
| `any_pressed()`       | At least one key is down.                                                   |
| `any_just_pressed()`  | At least one key was pressed this frame.                                    |
| `any_just_released()` | At least one key was released this frame.                                   |
| `get_pressed()`       | Iterates over currently pressed keys.                                       |
| `get_just_pressed()`  | Iterates over keys pressed this frame.                                      |
| `get_just_released()` | Iterates over keys released this frame.                                     |
| `typed()`             | Returns characters typed during this frame, preserving their original case. |
| `modifiers()`         | Returns the modifiers reported by this frame's key press and repeat events. |

Character keys are normalized to lowercase for state queries, so `Key::Char('A')` and `Key::Char('a')` refer to the same tracked key. Use `modifiers()` to inspect Shift and `typed()` when the original character case matters. Characters received with Control or Alt are not included in `typed()`.

Some terminals do not report key-release events. In that case, a press is treated as a one-frame tap and is released automatically on the next update. The input implementation ensures a press remains observable for at least one frame, even if a press and release occur between updates.

## Time and shutdown

### Time

The built-in `Time` resource is updated before systems execute.

- `delta()` returns the duration of the most recent frame.
- `delta_seconds()` returns that duration in seconds as `f32`.
- `elapsed()` returns the accumulated duration across frames.
- `elapsed_seconds()` returns the accumulated duration in seconds as `f32`.

The delta is measured using elapsed real time by default. `App::set_fixed_delta` can replace it with a fixed duration for every update. Both delta and elapsed time start at zero.

### Exit

The built-in `Exit` resource stores whether shutdown has been requested.

A system can request shutdown through `ResMut<Exit>`:

```rust
fn quit(mut exit: ResMut<Exit>) {
    exit.request();
}
```

`Exit::requested` reports the flag. Once requested, it remains set; the public API does not provide a reset operation.

`World::request_exit` offers the same operation to startup functions or other code with mutable world access. `World::exit_requested` and `App::exit_requested` inspect the state.

`App::run` checks the exit state between frames. A request made during a frame does not interrupt the remaining systems in that frame; the current frame completes before the loop stops. `run_frames` always executes the requested number of frames, regardless of the exit flag.

### Terminal loop

`App::run`:

- enables terminal raw mode;
- reads pending keyboard events through `crossterm`;
- treats Ctrl+C as a shutdown request;
- updates the application;
- flushes standard output;
- waits for the configured frame duration when the frame finishes early;
- stops after shutdown is requested.

The terminal is restored when `run` returns, including during unwinding. The method returns `std::io::Result<()>` and can fail if raw mode cannot be enabled or terminal event reading or output flushing fails. In raw mode, a newline does not automatically return the cursor to column zero; use `\r\n` when printing lines.

The crate handles input and frame execution, but does not impose a rendering API. Applications can render from their own systems using standard output or another terminal library.

## Plugins

A `Plugin` groups reusable application configuration. Implement `Plugin::build` to register resources, startup functions, systems, or other plugins:

```rust
use worldweft::prelude::*;

struct GameplayPlugin;

impl Plugin for GameplayPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(update_game);
    }
}

fn update_game() {
    // Game logic.
}

fn main() {
    let mut app = App::new();
    app.add_plugin(GameplayPlugin);
    app.run_frames(1);
}
```

`App::add_plugin` calls `build` immediately when the plugin is registered. Plugins are not rebuilt automatically during later frames.

## Public API reference

The crate exposes the following public API. The `prelude` re-exports the items most commonly needed by applications.

### `prelude`

Common imports:

- `App`, `Plugin`, `World`
- `Entity`
- `Component`, `ChildOf`, `Children`
- `Resource`, `Event`, `Events`, `Exit`, `Input`, `Key`, `Time`
- `Commands`, `EntityCommands`, `ChildBuilder`
- `Query`, `With`, `Without`, `Or`, `Xor`, `Single`
- `Res`, `ResMut`
- `make_component!`, `make_resource!`, `make_event!`

When the `or_data` feature is enabled, the prelude also exports `Left` and `Right`.

### `app`

**`App`**

- `new() -> App`
- `add_startup(fn(&mut World)) -> &mut Self`
- `add_system(system) -> &mut Self`
- `add_plugin(plugin) -> &mut Self`
- `insert_resource(value) -> &mut Self`
- `set_frame_duration(Duration) -> &mut Self`
- `set_fixed_delta(Option<Duration>) -> &mut Self`
- `world() -> &World`
- `world_mut() -> &mut World`
- `exit_requested() -> bool`
- `update()`
- `run_frames(usize)`
- `run() -> std::io::Result<()>`
- `feed_keys(keys) -> &mut Self`
- `feed_input(text) -> &mut Self`
- `feed_events(events) -> &mut Self`

`App` also implements `Default`.

### `world`

**`World`**

- `spawn() -> EntityCommands`
- `is_alive(Entity) -> bool`
- `entity_count() -> usize`
- `despawn(Entity)`
- `despawn_recursive(Entity)`
- `get_component<T>(Entity) -> Option<Ref<'_, T>>`
- `get_component_mut<T>(Entity) -> Option<&mut T>`
- `insert_component<T>(Entity, T)`
- `remove_component<T>(Entity) -> bool`
- `has_resource<T>() -> bool`
- `get_resource<T>() -> Option<Ref<'_, T>>`
- `get_resource_mut<T>() -> Option<&mut T>`
- `insert_resource<T>(T)`
- `remove_resource<T>() -> Option<T>`
- `request_exit()`
- `exit_requested() -> bool`

The world is created by `App`; its constructor is not part of the public API.

### `entity`

- **`Entity`**: a copyable, hashable, generational identifier. Its index and generation are private.
- **`EntityData`**: low-level entity-slot data exposed by the `entity` module. It is used by the world internally and is not intended to be constructed or managed by application code.

### `component`

- `Component`: marker trait for component types.
- `make_component!(Type, ...)`: implements `Component` for the listed types.
- `hierarchy::ChildOf { parent: Entity }`: parent identifier stored on a child.
- `hierarchy::Children { children: Vec<Entity> }`: child identifiers stored on a parent.

### `resource`

- `Resource`: marker trait for resource types.
- `make_resource!(Type, ...)`: implements `Resource` for the listed types.
- `time::Time`: `delta`, `delta_seconds`, `elapsed`, `elapsed_seconds`.
- `input::Input`: keyboard state and query methods listed in [Keyboard input](#keyboard-input).
- `input::Key`: re-export of `crossterm::event::KeyCode`.
- `input::KeyEvent`, `input::KeyEventKind`, `input::KeyModifiers`: re-exports from `crossterm`.
- `events::Event`: marker trait for event types.
- `make_event!(Type, ...)`: implements `Event` for the listed types.
- `events::Events`: `send`, `read`, and `has`.
- `exit::Exit`: `request` and `requested`.

### `system`

- `IntoSystem<Marker>`: converts a supported function or closure into a runnable system; `into_system` panics if its parameters conflict.
- `param::Res<T>` and `param::ResMut<T>`: shared and mutable resource parameters. Both can be wrapped in `Option` to allow access to resources that may be absent.
- `param::Query<D, F = ()>`: entity query parameter and its query methods.
- `param::With<T>` and `param::Without<T>`: component-presence filters.
- `param::Or<L, R>`: combines two query filters. With the `or_data` feature enabled, it is also a two-variant enum for combining alternative query data, with `Left` and `Right` variants. Provides conversions to and from `Result` and `Option` when query-data support is enabled.
- `param::Xor<L, R>`: combines two query filters, matching entities that satisfy exactly one filter. With the `or_data` feature enabled, it is also a two-variant enum for combining exclusive query data. Provides conversions to and from `Result` and `Option` when query-data support is enabled.
- `param::Single<D, F = ()>`: exactly-one-match query parameter; provides `into_inner`.
- `param::Commands`: deferred world operations, including entity, component, and resource modifications.
- `param::EntityCommands`: operations targeting one entity.
- `param::ChildBuilder`: child entity construction.

`SystemParam` and the internal query/filter machinery are implementation details, not public extension points.

## Design boundaries

This crate focuses on entity-component-system state management and terminal-oriented frame/input handling. It does not prescribe:

- a rendering or UI framework;
- a game loop architecture beyond the provided `App`;
- a serialization format;
- a physics, collision, or navigation system;
- a particular component or resource data model.

Use ordinary Rust types for game data, systems for behavior, and plugins to organize reusable setup.

## License

Licensed under either of

- Apache License, Version 2.0
  ([LICENSE-APACHE](LICENSE-APACHE) or
  <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license
  ([LICENSE-MIT](LICENSE-MIT) or
  <https://opensource.org/licenses/MIT>)

at your option.