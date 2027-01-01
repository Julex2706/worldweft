use std::rc::Rc;
use std::time::Duration;

use crossterm::event::KeyModifiers;
use worldweft::prelude::*;

#[derive(Component)]
struct Player;
#[derive(Component)]
struct Enemy;
#[derive(Component)]
struct Position {
    x: i32,
    y: i32,
}
#[derive(Component)]
struct Health(u32);

#[derive(Resource)]
struct Counter(u32);

#[derive(Event)]
struct Damage(u32);

#[test]
fn world_supports_queries_filters_and_mutation() {
    let mut app = App::new();
    let player = app
        .world_mut()
        .spawn()
        .insert(Player)
        .insert(Position { x: 1, y: 2 })
        .id();
    app.world_mut()
        .spawn()
        .insert(Enemy)
        .insert(Position { x: 8, y: 9 });

    app.world_mut()
        .get_component_mut::<Position>(player)
        .unwrap()
        .x = 5;

    let position = app.world().get_component::<Position>(player).unwrap();
    assert_eq!(position.x, 5);
    assert_eq!(position.y, 2);
    assert_eq!(app.world().entity_count(), 2);
}

#[test]
fn app_runs_startup_systems_and_fixed_delta() {
    fn setup(world: &mut World) {
        world.spawn().insert(Player).insert(Position { x: 0, y: 0 });
    }

    fn movement(mut player: Single<&mut Position, With<Player>>, mut counter: ResMut<Counter>) {
        player.x += 1;
        counter.0 += 1;
    }

    let mut app = App::new();
    let observed_x = Rc::new(std::cell::RefCell::new(0));
    let observed_x_system = Rc::clone(&observed_x);
    app.insert_resource(Counter(0))
        .set_fixed_delta(Some(Duration::from_millis(16)))
        .add_startup(setup)
        .add_system(movement);
    app.add_system(move |player: Single<&Position, With<Player>>| {
        *observed_x_system.borrow_mut() = player.x;
    });

    app.run_frames(3);

    let world = app.world();
    assert_eq!(world.get_resource::<Counter>().unwrap().0, 3);
    assert_eq!(*observed_x.borrow(), 3);
    assert_eq!(
        world.get_resource::<Time>().unwrap().elapsed(),
        Duration::from_millis(48)
    );
}

#[test]
fn hierarchy_and_recursive_despawn_work_through_the_public_api() {
    let mut app = App::new();
    let parent = app.world_mut().spawn().id();
    let child = app.world_mut().spawn().id();

    app.world_mut().insert_component(child, ChildOf::new(parent));
    assert_eq!(
        app.world()
            .get_component::<Children>(parent)
            .unwrap()
            .children(),
        vec![child]
    );

    assert!(app.world_mut().despawn_recursive(parent));
    assert!(!app.world().is_alive(parent));
    assert!(!app.world().is_alive(child));
}

#[test]
fn events_and_termination_resources_are_public() {
    let mut app = App::new();
    app.add_system(|mut events: ResMut<Events>, mut exit: ResMut<Exit>| {
        events.send(Damage(12));
        exit.request();
    });

    app.update();
    assert!(app.exit_requested());

    let events = app.world().get_resource::<Events>().unwrap();
    assert_eq!(events.read::<Damage>().next().unwrap().0, 12);
}

#[test]
fn scripted_text_tracks_typed_characters_and_modifiers() {
    let mut app = App::new();
    app.feed_input("A");
    app.update();

    let input = app.world().get_resource::<Input>().unwrap();
    assert_eq!(input.typed(), "A");
    assert!(input.modifiers().contains(KeyModifiers::SHIFT));
    assert!(input.pressed(Key::Char('a')));
}

#[test]
fn with_and_without_filters_restrict_queries() {
    let mut app = App::new();
    let with_count = Rc::new(std::cell::RefCell::new(0));
    let without_count = Rc::new(std::cell::RefCell::new(0));

    app.add_startup(|world| {
        world.spawn().insert(Player).insert(Health(100));
        world.spawn().insert(Enemy).insert(Health(50));
        world.spawn().insert(Position { x: 1, y: 1 });
    });

    let with_count_system = Rc::clone(&with_count);
    app.add_system(move |players: Query<&Health, With<Player>>| {
        *with_count_system.borrow_mut() = players.count();
        let _ = players.iter().map(|health| health.0).sum::<u32>();
    });

    let without_count_system = Rc::clone(&without_count);
    app.add_system(move |no_position: Query<Entity, Without<Position>>| {
        *without_count_system.borrow_mut() = no_position.count();
    });

    app.update();

    assert_eq!(*with_count.borrow(), 1);
    assert_eq!(*without_count.borrow(), 2);
}
