# `worldweft_macros`

Procedural derive macros for [Worldweft](https://github.com/Julex2706/worldweft), a lightweight entity-component system for Rust.

This crate provides `#[derive(Component)]`, `#[derive(Resource)]`, and `#[derive(Event)]`. These macros implement the corresponding marker traits from `worldweft`.

## Usage

Most applications should depend on `worldweft`, which re-exports these derive macros:

```toml
[dependencies]
worldweft = "0.4.0"
```

```rust
use worldweft::prelude::*;

#[derive(Component)]
struct Position {
    x: f32,
    y: f32,
}

#[derive(Resource)]
struct GameSettings;

#[derive(Event)]
struct PlayerJoined;
```

If you need the derive macros directly, add `worldweft_macros` as a dependency alongside `worldweft`:

```toml
[dependencies]
worldweft = "0.4.0"
worldweft_macros = "0.1.2"
```

```rust
use worldweft_macros::{Component, Event, Resource};

#[derive(Component)]
struct Position;
```

## Links

- [Worldweft repository](https://github.com/Julex2706/worldweft)
- [Worldweft documentation](https://docs.rs/worldweft)
- [`worldweft_macros` on crates.io](https://crates.io/crates/worldweft_macros)
- [`worldweft_macros` API documentation](https://docs.rs/worldweft_macros)

Licensed under either [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
