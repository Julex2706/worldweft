use worldweft::prelude::*;

// ─────────────────────────── Components ───────────────────────────

struct Name(&'static str);
struct Description(&'static str);

struct Player {
    workshop_unlocked: bool,
}

struct Keeper;
struct Fixture;
struct Talkable;
struct Interactable;
struct Collectible;

struct Oil;
struct Lens;

struct Beacon {
    lit: bool,
}

make_component!(
    Name,
    Description,
    Player,
    Keeper,
    Fixture,
    Talkable,
    Interactable,
    Collectible,
    Oil,
    Lens,
    Beacon,
);

// ─────────────────────────── Resources ────────────────────────────

struct SceneEntities {
    player: Entity,
}

struct Storm {
    remaining: f32,
    warned: bool,
}

make_resource!(SceneEntities, Storm);

// ───────────────────────────── Events ─────────────────────────────

enum Action {
    Look,
    Talk,
    TakeOil,
    TakeLens,
    Ignite,
    Inventory,
    Quit,
}

make_event!(Action);

// ─────────────────────────── Query types ──────────────────────────

// Either a person or a fixture, with an optional description.
//
// The query also selects entities that are either talkable or
// interactable.

type SceneQuery<'w> = Query<
    (
        Entity,
        &'w Name,
        Option<&'w Keeper>,
        Option<&'w Fixture>,
        Option<&'w Description>,
    ),
    Or<With<Talkable>, With<Interactable>>,
>;

// Items that have been removed from the interactable world and
// moved into the player's hierarchy.

type InventoryQuery<'w> = Query<
    (&'w ChildOf, Option<&'w Oil>, Option<&'w Lens>),
    (With<Collectible>, Without<Interactable>),
>;

// ───────────────────────────── Plugins ────────────────────────────

struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.add_startup(setup_scene);
    }
}

struct InputPlugin;

impl Plugin for InputPlugin {
    fn build(&self, app: &mut App) {
        app.add_system(capture_input);
    }
}

struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_system(process_actions);
        app.add_system(show_inventory);
        app.add_system(advance_storm);
    }
}

// ─────────────────────────── Scene setup ──────────────────────────

fn setup_scene(world: &mut World) {
    let mut player_id = None;

    world
        .spawn()
        .insert(Name("The Last Light"))
        .with_children(|site| {
            site.spawn()
                .insert(Name("Entry hall"))
                .with_children(|hall| {
                    // The player.

                    player_id = Some(
                        hall.spawn()
                            .insert(Name("You"))
                            .insert(Player {
                                workshop_unlocked: false,
                            })
                            .id(),
                    );

                    // The lighthouse keeper.

                    hall.spawn()
                        .insert(Name("The keeper"))
                        .insert(Keeper)
                        .insert(Talkable)
                        .insert(Description("An old keeper watching over the lighthouse."));

                    // The workshop and its contents.

                    hall.spawn()
                        .insert(Name("Workshop"))
                        .with_children(|workshop| {
                            workshop
                                .spawn()
                                .insert(Name("Lamp oil"))
                                .insert(Fixture)
                                .insert(Oil)
                                .insert(Collectible)
                                .insert(Interactable)
                                .insert(Description("A flask of oil for the beacon."));

                            workshop
                                .spawn()
                                .insert(Name("Fresnel lens"))
                                .insert(Fixture)
                                .insert(Lens)
                                .insert(Collectible)
                                .insert(Interactable)
                                .insert(Description("A heavy glass lens, carefully wrapped."));
                        });

                    // The beacon has deliberately no Description.

                    hall.spawn()
                        .insert(Name("Beacon lamp"))
                        .insert(Fixture)
                        .insert(Beacon { lit: false })
                        .insert(Interactable);
                });
        });

    world.insert_resource(SceneEntities {
        player: player_id.expect("the scene must contain a player"),
    });

    world.insert_resource(Storm {
        remaining: 180.0,
        warned: false,
    });

    println!();
    println!("══════════════════════════════════════");
    println!("             THE LAST LIGHT");
    println!("══════════════════════════════════════");
    println!();
    println!("A storm is approaching the coast.");
    println!("The lighthouse beacon has gone dark.");
    println!("You must restore it before the storm arrives.");
    println!();
    println!("  [1] Talk to the keeper");
    println!("  [2] Take the lamp oil");
    println!("  [3] Take the Fresnel lens");
    println!("  [4] Light the beacon");
    println!("  [I] Check inventory");
    println!("  [L] Look around");
    println!("  [Q] Quit");
    println!();
}

// ─────────────────────────── Input system ─────────────────────────

// Convert keyboard input into typed game events.
//
// These events are processed by the other systems during the
// following application update.

fn capture_input(input: Res<Input>, mut events: ResMut<Events>) {
    if input.just_pressed(Key::Char('1')) {
        events.send(Action::Talk);
    }

    if input.just_pressed(Key::Char('2')) {
        events.send(Action::TakeOil);
    }

    if input.just_pressed(Key::Char('3')) {
        events.send(Action::TakeLens);
    }

    if input.just_pressed(Key::Char('4')) {
        events.send(Action::Ignite);
    }

    if input.just_pressed(Key::Char('i')) {
        events.send(Action::Inventory);
    }

    if input.just_pressed(Key::Char('l')) {
        events.send(Action::Look);
    }

    if input.just_pressed(Key::Char('q')) {
        events.send(Action::Quit);
    }
}

// ─────────────────────────── Query helpers ────────────────────────

fn find_fixture(objects: &SceneQuery, wanted: &str) -> Option<Entity> {
    objects.iter().find_map(|(entity, name, _, fixture, _)| {
        if name.0 == wanted && fixture.is_some() {
            Some(entity)
        } else {
            None
        }
    })
}

fn carries_oil(items: &InventoryQuery, player: Entity) -> bool {
    items
        .iter()
        .any(|(parent, oil, _)| parent.parent == player && oil.is_some())
}

fn carries_lens(items: &InventoryQuery, player: Entity) -> bool {
    items
        .iter()
        .any(|(parent, _, lens)| parent.parent == player && lens.is_some())
}

fn look_around(objects: &SceneQuery) {
    let mut entries = objects
        .iter()
        .map(|(_, name, keeper, fixture, description)| {
            let category = if keeper.is_some() {
                "person"
            } else if fixture.is_some() {
                "fixture"
            } else {
                unreachable!("every scene entity must be a keeper or fixture")
            };

            let description = description
                .map_or("There is nothing more to notice.", |description| {
                    description.0
                });

            (name.0, category, description)
        })
        .collect::<Vec<_>>();

    // Query iteration order is unspecified.
    entries.sort_unstable_by_key(|entry| entry.0);

    println!();
    println!("You look around:");

    for (name, category, description) in entries {
        println!("  {name} ({category})");
        println!("    {description}");
    }

    println!();
}

// ─────────────────────────── Gameplay system ──────────────────────

fn process_actions(
    events: Res<Events>,
    scene: Res<SceneEntities>,
    mut player: Single<&mut Player>,
    mut beacon: Single<&mut Beacon>,
    objects: SceneQuery,
    items: InventoryQuery,
    mut commands: Commands,
    mut exit: ResMut<Exit>,
) {
    for action in events.read::<Action>() {
        match action {
            Action::Look => {
                look_around(&objects);
            }

            Action::Talk => {
                let keeper_present = objects.iter().any(|(_, _, keeper, _, _)| keeper.is_some());

                if !keeper_present {
                    println!("There is nobody here to talk to.");
                    continue;
                }

                if player.workshop_unlocked {
                    println!("The keeper has already given you the key.");
                } else {
                    player.workshop_unlocked = true;

                    println!();
                    println!("The keeper hands you a small brass key.");
                    println!(
                        "\"The oil and the lens are in the workshop. \
                         You'll need both to restore the beacon.\""
                    );
                    println!();
                }
            }

            Action::TakeOil => {
                if !player.workshop_unlocked {
                    println!("The workshop is locked. Talk to the keeper first.");
                    continue;
                }

                if carries_oil(&items, scene.player) {
                    println!("You already have the lamp oil.");
                    continue;
                }

                if let Some(entity) = find_fixture(&objects, "Lamp oil") {
                    // Reparent the oil to the player.
                    //
                    // The changes are deferred until all systems finish.

                    commands
                        .entity(entity)
                        .remove::<Interactable>()
                        .insert(ChildOf {
                            parent: scene.player,
                        });

                    println!("You take the lamp oil.");
                } else {
                    println!("There is no lamp oil here.");
                }
            }

            Action::TakeLens => {
                if !player.workshop_unlocked {
                    println!("The workshop is locked. Talk to the keeper first.");
                    continue;
                }

                if carries_lens(&items, scene.player) {
                    println!("You already have the Fresnel lens.");
                    continue;
                }

                if let Some(entity) = find_fixture(&objects, "Fresnel lens") {
                    commands
                        .entity(entity)
                        .remove::<Interactable>()
                        .insert(ChildOf {
                            parent: scene.player,
                        });

                    println!("You carefully take the Fresnel lens.");
                } else {
                    println!("There is no lens here.");
                }
            }

            Action::Ignite => {
                if beacon.lit {
                    println!("The beacon is already burning.");
                    continue;
                }

                let oil = carries_oil(&items, scene.player);
                let lens = carries_lens(&items, scene.player);

                match (oil, lens) {
                    (false, false) => {
                        println!("You need both lamp oil and the Fresnel lens.");
                    }

                    (false, true) => {
                        println!("The beacon needs lamp oil before it can burn.");
                    }

                    (true, false) => {
                        println!("The beacon needs its Fresnel lens.");
                    }

                    (true, true) => {
                        beacon.lit = true;

                        println!();
                        println!("You fill the lamp and fit the lens.");
                        println!("A brilliant light sweeps across the sea.");
                        println!();
                        println!("The lighthouse is restored!");
                        println!("Ships can see the coast again.");
                        println!();
                        println!("             YOU WIN!");
                        println!();

                        exit.request();
                    }
                }
            }

            Action::Quit => {
                println!();
                println!("You leave the lighthouse behind.");
                exit.request();
            }

            Action::Inventory => {
                // Handled by show_inventory.
            }
        }
    }
}

// ───────────────────────── Inventory system ───────────────────────

fn show_inventory(
    events: Res<Events>,
    scene: Res<SceneEntities>,
    player: Single<&Player>,
    items: InventoryQuery,
) {
    for action in events.read::<Action>() {
        if let Action::Inventory = action {
            println!();
            println!("Inventory");

            println!(
                "  Workshop key: {}",
                if player.workshop_unlocked {
                    "yes"
                } else {
                    "no"
                }
            );

            let mut contents = items
                .iter()
                .filter_map(|(parent, oil, lens)| {
                    if parent.parent != scene.player {
                        return None;
                    }

                    if oil.is_some() {
                        Some("Lamp oil")
                    } else if lens.is_some() {
                        Some("Fresnel lens")
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();

            contents.sort_unstable();

            if contents.is_empty() {
                println!("  Items: empty");
            } else {
                println!("  Items:");

                for item in contents {
                    println!("    - {item}");
                }
            }

            println!();
        }
    }
}

// ─────────────────────────── Time system ──────────────────────────

fn advance_storm(time: Res<Time>, mut storm: ResMut<Storm>, mut exit: ResMut<Exit>) {
    if exit.requested() {
        return;
    }

    storm.remaining = (storm.remaining - time.delta_seconds()).max(0.0);

    if storm.remaining <= 30.0 && !storm.warned {
        storm.warned = true;

        println!();
        println!("The storm is almost here!");
        println!("You must hurry!");
        println!();
    }

    if storm.remaining <= 0.0 {
        println!();
        println!("The storm reaches the coast.");
        println!("The lighthouse remains dark.");
        println!("             YOU LOSE!");
        println!();

        exit.request();
    }
}

// ───────────────────────────── Main ───────────────────────────────

fn main() {
    let mut app = App::new();

    app.add_plugin(ScenePlugin);
    app.add_plugin(InputPlugin);
    app.add_plugin(GamePlugin);

    if let Err(error) = app.run() {
        eprintln!("Failed to run the game: {error}");
    }
}
