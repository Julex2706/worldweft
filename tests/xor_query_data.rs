#![cfg(feature = "or_data")]

use worldweft::prelude::*;

#[derive(Component)]
struct Red(u32);
#[derive(Component)]
struct Blue(u32);
#[derive(Component)]
struct Green;

#[test]
fn xor_query_data_returns_only_the_exclusive_branch() {
    let mut app = App::new();
    let red_only = app.world_mut().spawn().insert(Red(1)).id();
    let blue_only = app.world_mut().spawn().insert(Blue(2)).id();
    let both = app.world_mut().spawn().insert(Red(3)).insert(Blue(4)).id();
    let neither = app.world_mut().spawn().insert(Green).id();

    app.add_system(move |query: Query<(Entity, Xor<&Red, &Blue>)>| {
        assert_eq!(query.count(), 2);
        assert!(query.get(both).is_none());
        assert!(query.get(neither).is_none());

        match query.get(red_only).unwrap().1 {
            Xor::Left(red) => assert_eq!(red.0, 1),
            Xor::Right(_) => panic!("red-only entity must select the left branch"),
        }
        match query.get(blue_only).unwrap().1 {
            Xor::Left(_) => panic!("blue-only entity must select the right branch"),
            Xor::Right(blue) => assert_eq!(blue.0, 2),
        }
    });

    app.update();
}

#[test]
fn mutable_xor_query_data_updates_only_exclusive_matches() {
    let mut app = App::new();
    let red = app.world_mut().spawn().insert(Red(5)).id();
    let blue = app.world_mut().spawn().insert(Blue(7)).id();
    let both = app
        .world_mut()
        .spawn()
        .insert(Red(11))
        .insert(Blue(13))
        .id();

    app.add_system(|mut query: Query<Xor<&mut Red, &mut Blue>>| {
        assert_eq!(query.iter().count(), 2);
        for value in query.iter_mut() {
            match value {
                Xor::Left(mut red) => red.0 *= 2,
                Xor::Right(mut blue) => blue.0 *= 3,
            }
        }
    });

    app.update();
    assert_eq!(app.world().get_component::<Red>(red).unwrap().0, 10);
    assert_eq!(app.world().get_component::<Blue>(blue).unwrap().0, 21);
    assert_eq!(app.world().get_component::<Red>(both).unwrap().0, 11);
    assert_eq!(app.world().get_component::<Blue>(both).unwrap().0, 13);
}

#[test]
fn mutable_xor_get_mut_rejects_entities_matching_both_branches() {
    let mut app = App::new();
    let red_only = app.world_mut().spawn().insert(Red(2)).id();
    let blue_only = app.world_mut().spawn().insert(Blue(3)).id();
    let both = app.world_mut().spawn().insert(Red(5)).insert(Blue(7)).id();

    app.add_system(move |mut query: Query<Xor<&mut Red, &mut Blue>>| {
        match query.get_mut(red_only).unwrap() {
            Xor::Left(mut red) => red.0 += 1,
            Xor::Right(_) => panic!("red-only entity must select the left branch"),
        }
        match query.get_mut(blue_only).unwrap() {
            Xor::Left(_) => panic!("blue-only entity must select the right branch"),
            Xor::Right(mut blue) => blue.0 += 1,
        }
        assert!(query.get_mut(both).is_none());
    });

    app.update();
    assert_eq!(app.world().get_component::<Red>(red_only).unwrap().0, 3);
    assert_eq!(app.world().get_component::<Blue>(blue_only).unwrap().0, 4);
    assert_eq!(app.world().get_component::<Red>(both).unwrap().0, 5);
    assert_eq!(app.world().get_component::<Blue>(both).unwrap().0, 7);
}
