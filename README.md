# Worldweft

A lightweight entity-component-system (ECS) library for terminal text games, written in Rust.

Worldweft provides generational entities, typed components and resources, systems, filtered queries, deferred world
commands, entity hierarchies, typed events, keyboard input, frame timing, plugins, and a terminal application loop.
Rendering and game-specific logic remain the responsibility of the application.

## Features

- **Generational entities** prevent stale identifiers from accessing reused entity slots.
- **Typed components and resources** use ordinary Rust types.
- **System parameters** provide controlled access to resources and entities.
- **Filtered queries** support component reads, writes, entity identifiers, `With`, `Without`, `Or`, and `Xor`.
- **Access conflict checking** detects incompatible parameters during system registration.
- **Deferred commands** apply structural world changes after systems finish.
- **Entity hierarchies** maintain `ChildOf` and `Children` relationships.
- **Typed events** persist across frame boundaries.
- **Keyboard input** tracks pressed keys, transitions, typed characters, and modifiers.
- **Deterministic execution** supports fixed frame deltas and scripted input.
- **Plugins** organize reusable application setup.
- **Conditional systems** support logical AND, OR, NOT, and NOR conditions, including custom predicates with read-only
  world access.
- **Terminal support** includes raw mode, keyboard enhancement, and terminal cleanup.

## Cargo features

- `or_data` — disabled by default. Enables `Or` and `Xor` as query data types in addition to filters.

## Installation

Add Worldweft to `Cargo.toml`:

```toml
[dependencies]
worldweft = "0.3.2"
```

To enable alternative query data support:

```toml
[dependencies]
worldweft = { version = "0.3.2", features = ["or_data"] }
```

The crate requires Rust 1.85 or newer.

## Quick start

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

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

    app.run_frames(1);
}
```

`setup` runs once before the first frame's systems. `report_player` receives the unique entity carrying `Player`.
`Single` panics if no entity or more than one entity matches.

For a terminal application, use `run()` instead of `run_frames(1)`:

```rust,no_run
use worldweft::prelude::*;

fn main() -> std::io::Result<()> {
    let mut app = App::new();
    app.run()
}
```

## Core concepts

| Concept        | Purpose                                                           |
|----------------|-------------------------------------------------------------------|
| `App`          | Owns the world, registers application logic, and advances frames. |
| `World`        | Stores entities, components, and resources.                       |
| `Entity`       | A lightweight, generational entity identifier.                    |
| `Component`    | Data attached to an entity.                                       |
| `Resource`     | Application-wide data stored once per type.                       |
| `System`       | A function or closure operating through typed parameters.         |
| `Query`        | Retrieves entities matching data and filter specifications.       |
| `Commands`     | Queues structural world changes until the frame ends.             |
| `Events`       | Stores typed events across frame boundaries.                      |
| `Plugin`       | Encapsulates reusable application setup.                          |
| `SystemConfig` | Configures a system with conditions controlling its execution.    |

## Application lifecycle

Create an application with `App::new()`. It initializes a world and the built-in `Time`, `Input`, `Events`, and `Exit`
resources.

```rust
use worldweft::prelude::*;

let mut app = App::new();
```

`App` supports:

- `update()` — execute one frame.
- `run_frames(frames)` — execute an exact number of frames without terminal setup or frame pacing.
- `run()` — run the terminal-driven loop until shutdown is requested.

### Frame order

Every `update()` performs these steps:

1. Run startup functions once, in registration order.
2. Update `Time`.
3. Process one scripted input batch, if available, or queued terminal input.
4. Update `Input`.
5. Execute systems in registration order.
6. Apply deferred commands.
7. Advance event queues.

This means:

- Startup functions run before the first frame's systems.
- Resource and entity changes queued with `Commands` become visible after systems finish.
- Events sent during a frame become readable during the next frame.
- Every system in the readable frame can observe the same events. Reading an event does not consume it.

### Registering application logic

`App::add_startup` registers a `fn(&mut World)` function. Startup functions run once during the first update.

`App::add_system` registers a function or closure with supported system parameters. Systems execute in registration
order.

`App::insert_resource` inserts or replaces a resource:

```rust
use worldweft::prelude::*;

#[derive(Resource)]
struct Score(u32);

let mut app = App::new();
app.insert_resource(Score(0));
```

`App::add_plugin` immediately invokes a plugin's `build` method.

### Frame pacing

`App::set_frame_duration(Duration)` controls pacing for `run()`. The default is 50 milliseconds. If a frame completes
early, the loop sleeps for the remaining time. It does not affect `update()` or `run_frames()`.

`App::set_fixed_delta(Some(duration))` makes every update advance `Time` by exactly that duration:

```rust
use std::time::Duration;
use worldweft::prelude::*;

let mut app = App::new();
app.set_fixed_delta(Some(Duration::from_millis(16)));
```

Pass `None` to restore elapsed real-time updates.

### Scripted input

Scripted input is queued one batch per call and consumed once per update:

- `feed_keys(keys)` queues `Key` values.
- `feed_input(text)` queues characters as key presses.
- `feed_events(events)` queues explicit `KeyEvent` values.

```rust
use worldweft::prelude::*;

let mut app = App::new();
app.feed_keys([Key::Char('w'), Key::Enter]);
app.feed_input("Hello");
app.feed_events([]);
```

An empty batch creates an idle frame. Scripted input takes precedence over terminal events. Input pressed in the
previous frame is released on the next update when a source does not provide real release events.

## Entities and components

### Entities

An `Entity` is a copyable identifier containing a private slot index and generation.

If an entity is despawned, its slot may be reused with a new generation. An identifier for the old entity does not
become valid again.

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

let mut world = World::new();

let entity = world.spawn().insert(Position { x: 0, y: 0 }).id();

assert!(world.is_alive(entity));
assert_eq!(world.entity_count(), 1);
```

Useful methods:

- `World::is_alive(entity)` checks whether an entity is currently alive.
- `World::entity_count()` returns the number of living entities.
- `World::despawn(entity)` despawns an entity and detaches it from its parent. Its children remain alive as roots.
- `World::despawn_recursive(entity)` despawns an entity and all descendants.

### Components

A component is any `'static` type that implements `Component`.

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Health(u32);

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}
```

There are no required fields. Use `#[derive(Component)]` to implement the `Component` trait.

### Spawning and direct component access

`World::spawn()` creates an entity immediately and returns `EntityCommands`:

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn setup(world: &mut World) {
    let player = world
        .spawn()
        .insert(Position { x: 0, y: 0 })
        .id();

    assert!(world.is_alive(player));
}
```

`EntityCommands::insert` inserts or replaces a component. `EntityCommands::remove` removes a component.

The world also exposes direct component operations:

| Method                            | Behavior                                                |
|-----------------------------------|---------------------------------------------------------|
| `get_component::<T>(entity)`      | Immutable component access, or `None`.                  |
| `get_component_mut::<T>(entity)`  | Mutable component access, or `None`.                    |
| `insert_component(entity, value)` | Inserts or replaces a component.                        |
| `remove_component::<T>(entity)`   | Removes a component and reports whether it was present. |

Lookups return `None` for dead entities or entities missing the component. Direct insertion and removal require an alive
entity and can panic for invalid entity use.

## Resources

A resource is application-wide data stored once per type.

```rust
use worldweft::prelude::*;

#[derive(Resource)]
struct Score(u32);

let mut world = World::new();
world.insert_resource(Score(0));
```

`Resource` is a marker trait and does not require a particular structure. Use `#[derive(Resource)]` to implement it.

| Method                    | Behavior                                    |
|---------------------------|---------------------------------------------|
| `has_resource::<T>()`     | Checks for a resource.                      |
| `get_resource::<T>()`     | Returns immutable access.                   |
| `get_resource_mut::<T>()` | Returns mutable access.                     |
| `insert_resource(value)`  | Inserts or replaces a resource.             |
| `remove_resource::<T>()`  | Removes and returns a resource, if present. |

Systems normally access resources through `Res` and `ResMut`.

## Systems and system parameters

A system is a function or closure registered with `App::add_system`.

```rust
use worldweft::prelude::*;

#[derive(Resource)]
struct Score(u32);

fn award_point(mut score: ResMut<Score>) {
    score.0 += 1;
}

fn inspect_score(score: Res<Score>) {
    println!("Score: {}", score.0);
}
```

Supported systems accept zero to twelve parameters. Access requirements are checked during registration. Conflicting
access panics when the system is registered.

Component queries that are provably disjoint through `With` and `Without` filters may be used together despite otherwise
overlapping component access.

### Conditional execution

Use `RunIf::run_if` to convert a system into a `SystemConfig`. Add conditions to determine whether the system executes.

```rust
use worldweft::prelude::*;

#[derive(Resource)]
struct GameActive;

#[derive(Event)]
struct GameOver;

fn update_game() {
    // Game logic.
}

fn main() {
    let mut app = App::new();

    app.add_system(
        update_game
            .run_if()
            .has_resource::<GameActive>()
            .not(|condition| condition.event_sent::<GameOver>()),
    );
}
```

#### Available conditions

- `has_resource::<R>()` — checks whether a resource exists.
- `has_resource_and::<R>(predicate)` — checks whether a resource exists and satisfies a predicate. The predicate
  receives `&R`.
- `event_sent::<E>()` — checks whether readable events of type `E` are present.
- `event_sent_and::<E>(predicate)` — evaluates a predicate against all currently readable events of type `E`. The
  predicate receives an iterator over `&E`. If the `Events` resource is missing, the condition evaluates to `false`
  without calling the predicate.
- `custom(condition)` — adds a custom condition receiving immutable access to `World`.

#### Condition combinators

Conditions added directly are combined with AND by default. Group closures return a `SystemConfig`.

- `all(group)` — combines the group with AND.
- `any(group)` — combines the group with OR.
- `not(group)` — negates an AND-combined group.
- `nor(group)` — negates an OR-combined group.

### Resource parameters

- `Res<T>` — shared resource access.
- `ResMut<T>` — exclusive mutable resource access.
- `Option<Res<T>>` — optional shared resource access.
- `Option<ResMut<T>>` — optional mutable resource access.

```rust
use worldweft::prelude::*;

#[derive(Resource)]
struct Score(u32);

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

`Res<T>` and `ResMut<T>` panic if the resource is missing. Optional resource parameters return `None`.

### Available system parameters

| Parameter           | Purpose                           |
|---------------------|-----------------------------------|
| `Res<T>`            | Shared resource access            |
| `ResMut<T>`         | Mutable resource access           |
| `Option<Res<T>>`    | Optional shared resource access   |
| `Option<ResMut<T>>` | Optional mutable resource access  |
| `Query<D, F>`       | Zero or more matching entities    |
| `Single<D, F>`      | Exactly one matching entity       |
| `Commands`          | Deferred structural modifications |

## Queries and filters

### Query data

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn inspect_players(
    players: Query<(Entity, &Position), With<Player>>,
) {
    for (entity, position) in players.iter() {
        println!("{entity:?}: ({}, {})", position.x, position.y);
    }
}
```

Query data can include:

- `()` — every alive entity, with no returned data.
- `&T` — immutable component access.
- `&mut T` — mutable component access.
- `Entity` — the entity identifier.
- `Option<D>` — optional query data. It does not exclude entities missing `D`.
- Tuples — combine items, such as `(Entity, &Position)`.
- `Or<L, R>` — alternative query data with the `or_data` feature. Left takes precedence when both alternatives match.
- `Xor<L, R>` — exclusive query data with the `or_data` feature. It matches only when exactly one alternative matches.

The `or_data` feature exposes `Or` and `Xor` both as query data and as filter types. As query data, `Or` uses `Or::Left`
and `Or::Right`, while `Xor` uses `Xor::Left` and `Xor::Right`. They provide conversions from and to `Result` and
`Option`.

### Filters

- `With<T>` — has component `T`.
- `Without<T>` — does not have component `T`.
- `()` — no additional filter.
- `Or<L, R>` — matches if either filter matches.
- `Xor<L, R>` — matches exactly one of the two filters.

Filters do not add component types to returned query data. Tuple filters require every filter to match.

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Enemy;
#[derive(Component)]
struct Player;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn movable_enemies(
    enemies: Query<&Position, (With<Enemy>, Without<Player>)>,
) {
    for position in enemies.iter() {
        println!("Enemy at {}, {}", position.x, position.y);
    }
}
```

### Query methods

| Method               | Behavior                                                                |
|----------------------|-------------------------------------------------------------------------|
| `get(entity)`        | Returns query data if the entity matches.                               |
| `single()`           | Returns query data if exactly one entity matches.                       |
| `get_many(entities)` | Returns matches in input order, omitting non-matches and dead entities. |
| `has(entity)`        | Checks whether the entity matches.                                      |
| `iter()`             | Iterates over matching entities.                                        |
| `count()`            | Counts matching entities.                                               |
| `is_empty()`         | Checks whether there are no matches.                                    |
| `get_mut(entity)`    | Returns mutable query data when supported.                              |
| `single_mut()`       | Returns mutable query data if exactly one entity matches.               |
| `iter_mut()`         | Iterates over mutable query data when supported.                        |

Queries also implement `IntoIterator` for shared and mutable references, so
you can use them directly in `for` loops:

```rust
for position in & positions {
println!("{}, {}", position.x, position.y);
}

for mut position in & mut positions {
position.x += 1;
}
```

Do not rely on iteration order. Queries use available component storage for efficient candidate selection.

## Single-entity access

`Single<D, F>` requires exactly one matching entity.

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn move_player(mut player: Single<&mut Position, With<Player>>) {
    player.x += 1;
}
```

`Single` dereferences to the underlying query item:

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn move_player(
    mut player: Single<(Entity, &mut Position), With<Player>>,
) {
    let (entity, mut position) = player.into_inner();
    position.x += 1;
    println!("Moved {entity:?}");
}
```

The system panics if zero or more than one entity matches.

For queries that may match zero or multiple entities, use Query::single () or Query::single_mut () instead. These
methods return None unless exactly one entity matches.

## Deferred commands

Systems execute sequentially in registration order, and structural changes are queued until all systems finish.

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Projectile;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn fire(
    mut commands: Commands,
    players: Query<&Position, With<Player>>,
) {
    for position in players.iter() {
        commands
            .spawn()
            .insert(Projectile)
            .insert(Position {
                x: position.x + 1,
                y: position.y,
            });
    }
}
```

### Commands

`Commands` provides:

- `spawn()` — reserve an entity and queue its creation.
- `entity(entity)` — queue operations on an existing or reserved entity.
- `insert_resource(value)` — queue resource insertion or replacement.
- `remove_resource::<T>()` — queue resource removal.

Reserved entity identifiers are available immediately, but reserved entities do not appear in queries until deferred
operations are applied.

Primitive resources cannot be inserted or removed through `Commands`.

Deferred operations skip entities that are no longer alive when they are applied.

### EntityCommands

An `EntityCommands` handle can:

- Return its identifier with `id()`.
- Insert or replace components with `insert()`.
- Remove components with `remove()`.
- Create children with `with_children()`.
- Despawn the entity with `despawn()`.
- Recursively despawn the entity and descendants with `despawn_recursive()`.

Immediate handles returned by `World::spawn()` operate immediately. Handles returned by `Commands` queue operations.

### ChildBuilder

`EntityCommands::with_children` invokes a closure with `ChildBuilder`:

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn use_world(world: &mut World) {
    world.spawn().with_children(|children| {
        children.spawn().insert(Position { x: 1, y: 0 });
    });
}
```

The builder uses the same immediate or deferred execution mode as the original handle.

## Entity hierarchies

Hierarchy components represent both sides of a relationship:

- `ChildOf::new(parent)` creates a parent relationship.
- `Children::new(children)` creates a collection of child relationships.

Both components provide read-only access through `parent()` and `children()`.

The world maintains reciprocal relationships:

- Inserting `ChildOf` attaches a child to the new parent and detaches it from the previous parent.
- Inserting `Children` replaces the parent's children and updates their `ChildOf`.
- Removing `ChildOf` removes the child from the parent's `Children`.
- Removing `Children` removes `ChildOf` from the listed children.
- Despawning an entity detaches it from its parent and leaves its children alive as roots.
- Recursive despawning removes the complete hierarchy.

Invalid relationships are rejected. A valid hierarchy cannot contain dead entities, duplicate children, self-parenting,
or cycles.

Example:

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

fn setup(world: &mut World) {
    world.spawn().with_children(|children| {
        children.spawn().insert(Position { x: 1, y: 0 });

        children.spawn().with_children(|grandchildren| {
            grandchildren
                .spawn()
                .insert(Position { x: 2, y: 0 });
        });
    });
}
```

## Events

Define event types using ordinary Rust types and `#[derive(Event)]`:

```rust
use worldweft::prelude::*;

#[derive(Event)]
struct PlayerMoved {
    entity: Entity,
    x: i32,
    y: i32,
}
```

Send events through the built-in `Events` resource:

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}

#[derive(Event)]
struct PlayerMoved {
    entity: Entity,
    x: i32,
    y: i32,
}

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

After systems finish, event queues advance. Sent events become readable during the following frame.

```rust
use worldweft::prelude::*;

#[derive(Event)]
struct PlayerMoved {
    entity: Entity,
    x: i32,
    y: i32,
}

fn consume(events: Res<Events>) {
    for event in events.read::<PlayerMoved>() {
        println!("Player moved to {}, {}", event.x, event.y);
    }
}
```

- `Events::send(event)` adds an event to the pending queue.
- `Events::read::<T>()` reads currently readable events.
- `Events::has::<T>()` checks whether readable events exist.

Reading does not consume events. Reading systems observe the same readable events. Events leave the readable queue at
the next queue advancement.

## Keyboard input

The built-in `Input` resource tracks keyboard state and updates once per application frame.

`Key` is `crossterm::event::KeyCode`. The input module re-exports:

- `KeyEvent`
- `KeyEventKind`
- `KeyModifiers`

```rust
use worldweft::prelude::*;

fn movement(input: Res<Input>) {
    if input.pressed(Key::Char('w')) {
        // Move upward.
    }

    if input.just_pressed(Key::Enter) {
        // Confirm once on the press transition.
    }
}
```

### Input methods

| Method                | Meaning                                          |
|-----------------------|--------------------------------------------------|
| `pressed(key)`        | Key is currently down.                           |
| `just_pressed(key)`   | Key changed from up to down this frame.          |
| `just_released(key)`  | Key changed from down to up this frame.          |
| `any_pressed()`       | Any key is down.                                 |
| `any_just_pressed()`  | Any key was pressed this frame.                  |
| `any_just_released()` | Any key was released this frame.                 |
| `get_pressed()`       | Iterates over currently pressed keys.            |
| `get_just_pressed()`  | Iterates over keys pressed this frame.           |
| `get_just_released()` | Iterates over keys released this frame.          |
| `typed()`             | Returns typed characters in their original case. |
| `modifiers()`         | Returns modifiers from press and repeat events.  |

Character state queries are normalized to lowercase. `Key::Char('A')` and `Key::Char('a')` refer to the same tracked
key.

Use `typed()` for original character case and `modifiers()` for `Shift`, `Control`, `Alt`, and other modifiers.
Characters received with Control or Alt are not included in `typed()`.

Some terminals do not report release events. In that case, Worldweft holds presses for at least one frame and releases
them on the next update.

## Time and shutdown

### Time

The built-in `Time` resource starts at zero and updates before systems execute.

- `delta()` — duration of the latest frame.
- `delta_seconds()` — latest delta as `f32`.
- `elapsed()` — accumulated frame duration.
- `elapsed_seconds()` — accumulated elapsed time as `f32`.
- `fps()` — approximate number of updates per second, based on the latest frame's delta.

Use `App::set_fixed_delta` for deterministic updates.

### Exit

Request shutdown through `ResMut<Exit>`:

```rust
use worldweft::prelude::*;

fn quit(mut exit: ResMut<Exit>) {
    exit.request();
}
```

- `Exit::request()` requests shutdown.
- `Exit::requested()` reports whether shutdown was requested.
- `World::request_exit()` requests shutdown from startup or other world access.
- `World::exit_requested()` and `App::exit_requested()` inspect the state.

A shutdown request remains set and has no public reset operation.

`run()` checks exit state between frames. A request does not interrupt remaining systems in the current frame.

`run_frames()` always executes the requested number of frames, even if exit has been requested.

## Terminal loop

`App::run()`:

- Enables terminal raw mode.
- Enables keyboard enhancement when supported.
- Reads pending keyboard events.
- Requests shutdown for Ctrl+C by default. This can be disabled with `App::set_ctrl_c_exits(false)`.
- Processes application updates.
- Flushes standard output.
- Sleeps for the remainder of the configured frame duration.
- Restores terminal state before returning.

Raw mode can fail during initialization or event/output operations. `run()` returns `std::io::Result<()>`.

The terminal is restored when `run()` returns, including during unwinding. In raw mode, newline does not automatically
return the cursor to column zero; use `\r\n` when printing lines.

Worldweft does not provide a rendering API. Render from systems using standard output or another terminal library.

## Plugins

A plugin implements `Plugin::build` to register application configuration.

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

`App::add_plugin` builds plugins immediately. Plugins are not rebuilt automatically during later frames.

## Public API reference

Import common types with:

```rust
use worldweft::prelude::*;
```

The prelude exports:

- `App`, `Plugin`, `World`
- `Entity`
- `Component`, `ChildOf`, `Children`
- `Resource`, `Event`, `Events`, `Exit`, `Input`, `Key`, `Time`
- `Commands`, `EntityCommands`, `ChildBuilder`
- `Query`, `With`, `Without`, `Or`, `Xor`, `Single`
- `Res`, `ResMut`
- `RunIf`, `SystemConfig`
- `Component`, `Resource`, `Event` (derive macros)

Standalone `Left` and `Right` types are not exported. Use the variants as `Or::Left`, `Or::Right`, `Xor::Left`, and
`Xor::Right`.

### App

- `new() -> App`
- `add_startup(fn(&mut World)) -> &mut App`
- `add_system(system) -> &mut App`
- `add_plugin(plugin) -> &mut App`
- `insert_resource(value) -> &mut App`
- `set_ctrl_c_exits(bool) -> &mut App`
- `set_frame_duration(Duration) -> &mut App`
- `set_fixed_delta(Option<Duration>) -> &mut App`
- `world() -> &World`
- `world_mut() -> &mut World`
- `exit_requested() -> bool`
- `update()`
- `run_frames(usize)`
- `run() -> std::io::Result<()>`
- `feed_keys(keys) -> &mut App`
- `feed_input(text) -> &mut App`
- `feed_events(events) -> &mut App`
- `Default`

### World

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
- `update_time()` — updates the built-in `Time` resource using actual elapsed time.
- `apply_commands()` — applies all pending deferred commands to the world.
- `advance_events()` — advances event queues to the next frame, making pending events readable.

The world is publicly constructible with `World::new()`, although applications normally receive it through `App`.

### Entity and component modules

- `Entity` — copyable, hashable, generational identifier.
- `EntityData` — low-level slot data used internally by the world.
- `Component` — marker trait for components.
- `#[derive(Component)]` — implements `Component`.
- `ChildOf::new(Entity) -> ChildOf`
- `ChildOf::parent() -> Entity`
- `Children::new(&[Entity]) -> Children`
- `Children::children() -> &[Entity]`

### Resource module

- `Resource` — marker trait for resources.
- `#[derive(Resource)]` — implements `Resource`.
- `Time`
- `Input`
- `Key`
- `KeyEvent`
- `KeyEventKind`
- `KeyModifiers`
- `Event` — marker trait for events.
- `#[derive(Event)]` — implements `Event`.
- `Events`
- `Exit`
- `Time::new() -> Time`
- `Input::new() -> Input`
- `Events::new() -> Events`
- `Exit::new() -> Exit`

### System module

- `IntoSystem<Marker>` — converts supported functions and closures into systems.
- `SystemParamInternal` — implementation interface; not a public extension point.
- `Res<T>` and `ResMut<T>`
- `Query<D, F = ()>`
-
    - `QueryIter<'w, D, F = ()>` — iterator over shared query data.
- `QueryIterMut<'w, D, F = ()>` — iterator over mutable query data.
- `With<T>` and `Without<T>`
- `Or<L, R>` and `Xor<L, R>`
- `Single<D, F = ()>`
- `Commands`
- `EntityCommands`
- `ChildBuilder`
- `RunIf<Marker>` — extension trait for converting systems into conditional configurations.
- `SystemConfig` — configures a system and its execution conditions.
- `SystemConfig::has_resource<T>()`
- `SystemConfig::event_sent<T>()`
- `SystemConfig::custom(condition)`
- `SystemConfig::all(conditions)`
- `SystemConfig::any(conditions)`
- `SystemConfig::not(conditions)`
- `SystemConfig::nor(conditions)`
- `SystemConfig::has_resource_and::<R>(predicate)`
- `SystemConfig::event_sent_and::<E>(predicate)`

## Design boundaries

Worldweft intentionally does not prescribe:

- A rendering or UI framework.
- An architecture beyond the provided `App`.
- A serialization format.
- A physics, collision, or navigation system.
- A particular component or resource data model.

Use ordinary Rust types for game data, systems for behavior, resources for shared application state, and plugins for
reusable setup.

## License

Worldweft is dual-licensed under either:

- Apache License, Version 2.0
  [LICENSE-APACHE](worldweft_macros/LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>
- MIT License
  [LICENSE-MIT](worldweft_macros/LICENSE-MIT) or <https://opensource.org/licenses/MIT>

Use either license at your option.
