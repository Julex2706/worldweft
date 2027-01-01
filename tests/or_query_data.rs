#![cfg(feature = "or_data")]

use worldweft::prelude::*;

#[derive(Component)]
struct Red(u32);
#[derive(Component)]
struct Blue(u32);
#[derive(Component)]
struct Green;

#[test]
fn or_data_matches_either_branch_and_prefers_left_on_overlap() {
    let mut app = App::new();
    let red_only = app.world_mut().spawn().insert(Red(1)).id();
    let blue_only = app.world_mut().spawn().insert(Blue(2)).id();
    let both = app.world_mut().spawn().insert(Red(3)).insert(Blue(4)).id();
    let neither = app.world_mut().spawn().insert(Green).id();

    app.add_system(move |query: Query<(Entity, Or<&Red, &Blue>)>| {
        assert_eq!(query.count(), 3);
        assert!(query.get(neither).is_none());

        match query.get(red_only).unwrap().1 {
           Or::Left(red) => assert_eq!(red.0, 1),
           Or::Right(_) => panic!("red-only entity should select the left branch"),
        }
        match query.get(blue_only).unwrap().1 {
           Or::Left(_) => panic!("blue-only entity should select the right branch"),
           Or::Right(blue) => assert_eq!(blue.0, 2),
        }
        match query.get(both).unwrap().1 {
           Or::Left(red) => assert_eq!(red.0, 3),
           Or::Right(_) => panic!("left branch must take precedence when both match"),
        }
    });

    app.update();
}

#[test]
fn or_data_iterates_each_entity_once() {
    let mut app = App::new();
    app.world_mut().spawn().insert(Red(1));
    app.world_mut().spawn().insert(Blue(2));
    app.world_mut().spawn().insert(Red(3)).insert(Blue(4));
    app.world_mut().spawn();

    app.add_system(|query: Query<Or<&Red, &Blue>>| {
        assert_eq!(query.iter().count(), 3);
        assert_eq!(query.count(), 3);
    });

    app.update();
}

#[test]
fn mutable_or_data_updates_the_selected_branch() {
    let mut app = App::new();
    let red = app.world_mut().spawn().insert(Red(5)).id();
    let blue = app.world_mut().spawn().insert(Blue(7)).id();

    app.add_system(|mut query: Query<Or<&mut Red, &mut Blue>>| {
        for value in query.iter_mut() {
            match value {
               Or::Left(mut red) => red.0 *= 2,
               Or::Right(mut blue) => blue.0 *= 3,
            }
        }
    });

    app.update();
    assert_eq!(app.world().get_component::<Red>(red).unwrap().0, 10);
    assert_eq!(app.world().get_component::<Blue>(blue).unwrap().0, 21);
}

#[test]
fn mutable_or_data_get_mut_updates_the_requested_entity() {
    let mut app = App::new();
    let red = app.world_mut().spawn().insert(Red(4)).id();
    let blue = app.world_mut().spawn().insert(Blue(6)).id();

    app.add_system(move |mut query: Query<Or<&mut Red, &mut Blue>>| {
        match query.get_mut(red).unwrap() {
           Or::Left(mut red) => red.0 += 1,
           Or::Right(_) => panic!("expected the red branch"),
        }
        match query.get_mut(blue).unwrap() {
           Or::Left(_) => panic!("expected the blue branch"),
           Or::Right(mut blue) => blue.0 += 2,
        }
    });

    app.update();
    assert_eq!(app.world().get_component::<Red>(red).unwrap().0, 5);
    assert_eq!(app.world().get_component::<Blue>(blue).unwrap().0, 8);
}

#[test]
fn or_data_composes_with_optional_data() {
    let mut app = App::new();
    let red = app.world_mut().spawn().insert(Red(11)).id();
    let blue = app.world_mut().spawn().insert(Blue(12)).id();

    app.add_system(move |query: Query<(Or<&Red, &Blue>, Option<&Green>)>| {
        assert_eq!(query.count(), 2);
        assert!(query.get(red).unwrap().0.is_left());
        assert!(query.get(blue).unwrap().0.is_right());
        assert!(query.get(red).unwrap().1.is_none());
    });

    app.update();
}

#[test]
fn single_can_fetch_the_right_or_data_branch_mutably() {
    let mut app = App::new();
    let blue = app.world_mut().spawn().insert(Blue(13)).id();

    app.add_system(
        |single: Single<Or<&mut Red, &mut Blue>>| match single.into_inner() {
           Or::Left(_) => panic!("expected the right branch"),
           Or::Right(mut blue) => blue.0 += 1,
        },
    );

    app.update();
    assert_eq!(app.world().get_component::<Blue>(blue).unwrap().0, 14);
}
