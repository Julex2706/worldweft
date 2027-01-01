use super::*;
use crate::app::App;
use crate::component::hierarchy::{ChildOf, Children};
use crate::resource::events::Events;
use crate::resource::exit::Exit;
use crate::resource::input;
use crate::resource::time::Time;
use crate::world::World;
use std::time::Duration;

struct Position {
    x: i32,
    y: i32,
}

struct Score(u32);

make_component!(Position);
make_resource!(Score);

struct Damage(u32);
make_event!(Damage);

#[test]
fn world_spawns_entities_and_updates_components() {
    let mut world = World::new();
    let first = world.spawn().insert(Position { x: 1, y: 2 }).id();

    assert!(world.is_alive(first));
    assert_eq!(world.entity_count(), 1);
    assert_eq!(world.get_component::<Position>(first).unwrap().x, 1);
    assert_eq!(world.get_component::<Position>(first).unwrap().y, 2);

    world.get_component_mut::<Position>(first).unwrap().x = 10;
    assert_eq!(world.get_component::<Position>(first).unwrap().x, 10);

    assert!(world.remove_component::<Position>(first));
    assert!(world.get_component::<Position>(first).is_none());
    assert!(!world.remove_component::<Position>(first));
}

#[test]
fn despawning_and_respawning_change_entity_generation() {
    let mut world = World::new();
    let old = world.spawn().id();

    assert!(world.despawn(old));
    assert!(!world.is_alive(old));
    assert_eq!(world.entity_count(), 0);

    let reused = world.spawn().id();
    assert_ne!(old, reused);
    assert!(world.is_alive(reused));
}

#[test]
fn hierarchy_components_stay_synchronized() {
    let mut world = World::new();
    let parent = world.spawn().id();
    let child = world.spawn().id();

    world.insert_component(child, ChildOf::new(parent));

    assert_eq!(
        world.get_component::<ChildOf>(child).unwrap().parent(),
        parent
    );
    assert_eq!(
        world.get_component::<Children>(parent).unwrap().children(),
        vec![child]
    );

    assert!(world.remove_component::<ChildOf>(child));
    assert!(world.get_component::<ChildOf>(child).is_none());
    assert!(world.get_component::<Children>(parent).is_none());
}

#[test]
fn recursive_despawn_removes_the_entire_hierarchy() {
    let mut world = World::new();
    let parent = world.spawn().id();
    let child = world.spawn().id();

    assert!(world.is_alive(parent));
    assert!(world.is_alive(child));

    world.insert_component(child, ChildOf::new(parent));
    assert!(world.despawn_recursive(parent));
    assert_eq!(world.entity_count(), 0);
}

#[test]
fn resources_can_be_inserted_replaced_and_removed() {
    let mut world = World::new();

    assert!(world.has_resource::<Time>());
    assert!(world.has_resource::<Events>());
    assert!(world.has_resource::<Exit>());

    world.insert_resource(Score(10));
    assert_eq!(world.get_resource::<Score>().unwrap().0, 10);

    world.insert_resource(Score(25));
    assert_eq!(world.get_resource::<Score>().unwrap().0, 25);
    assert_eq!(world.remove_resource::<Score>().unwrap().0, 25);
    assert!(!world.has_resource::<Score>());
}

#[test]
fn events_are_double_buffered() {
    let mut world = World::new();

    world.get_resource_mut::<Events>().unwrap().send(Damage(7));
    assert!(!world.get_resource::<Events>().unwrap().has::<Damage>());

    world.advance_events();
    {
        let events = world.get_resource::<Events>().unwrap();
        assert!(events.has::<Damage>());
        assert_eq!(events.read::<Damage>().next().unwrap().0, 7);
    }

    world.advance_events();
    assert!(!world.get_resource::<Events>().unwrap().has::<Damage>());
}

#[test]
fn startup_runs_once_and_fixed_time_is_deterministic() {
    fn startup(world: &mut World) {
        world.insert_resource(Score(1));
        world.spawn();
    }

    let mut app = App::new();
    app.set_fixed_delta(Some(Duration::from_secs(1)))
        .add_startup(startup);

    app.update();
    assert_eq!(app.world().entity_count(), 1);
    assert_eq!(app.world().get_resource::<Score>().unwrap().0, 1);
    assert_eq!(
        app.world().get_resource::<Time>().unwrap().elapsed(),
        Duration::from_secs(1)
    );

    app.update();
    assert_eq!(app.world().entity_count(), 1);
    assert_eq!(
        app.world().get_resource::<Time>().unwrap().elapsed(),
        Duration::from_secs(2)
    );
}

#[test]
fn scripted_input_is_processed_for_one_frame() {
    let mut app = App::new();
    app.feed_input("A");
    app.update();
    {
        let input = app.world().get_resource::<input::Input>().unwrap();
        assert!(input.pressed(input::Key::Char('a')));
        assert!(input.just_pressed(input::Key::Char('a')));
        assert_eq!(input.typed(), "A");
    }

    app.update();
    let input = app.world().get_resource::<input::Input>().unwrap();
    assert!(!input.pressed(input::Key::Char('a')));
    assert!(input.just_released(input::Key::Char('a')));
}

#[test]
fn deferred_spawn_is_applied_after_the_frame() {
    let mut app = App::new();
    app.add_system(|mut commands: system::param::commands::Commands| {
        commands.spawn().insert(Position { x: 3, y: 4 });
    });

    assert_eq!(app.world().entity_count(), 0);
    app.update();
    assert_eq!(app.world().entity_count(), 1);
}
