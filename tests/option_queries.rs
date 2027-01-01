use worldweft::prelude::*;

#[derive(Component)]
struct Health(u32);
#[derive(Component)]
struct Label(&'static str);
#[derive(Component)]
struct Active;

#[test]
fn optional_data_includes_entities_missing_the_component() {
    let mut app = App::new();
    let healthy = app.world_mut().spawn().insert(Health(17)).id();
    let empty = app.world_mut().spawn().id();

    app.add_system(move |query: Query<(Entity, Option<&Health>)>| {
        assert_eq!(query.count(), 2);
        assert!(query.has(empty));
        assert!(query.get(empty).unwrap().1.is_none());
        assert_eq!(query.get(healthy).unwrap().1.as_ref().unwrap().0, 17);

        let rows: Vec<_> = query
            .iter()
            .map(|(entity, health)| (entity, health.map(|health| health.0)))
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(rows.contains(&(healthy, Some(17))));
        assert!(rows.contains(&(empty, None)));
    });

    app.update();
}

#[test]
fn optional_mutable_data_updates_only_entities_that_have_it() {
    let mut app = App::new();
    let healthy = app.world_mut().spawn().insert(Health(2)).id();
    app.world_mut().spawn();

    app.add_system(|mut query: Query<(Entity, Option<&mut Health>)>| {
        for (_, health) in query.iter_mut() {
            if let Some(mut health) = health {
                health.0 += 3;
            }
        }
    });

    app.update();
    assert_eq!(app.world().get_component::<Health>(healthy).unwrap().0, 5);
}

#[test]
fn optional_tuple_is_some_only_when_all_nested_data_matches() {
    let mut app = App::new();
    let health_only = app.world_mut().spawn().insert(Health(1)).id();
    let both = app
        .world_mut()
        .spawn()
        .insert(Health(2))
        .insert(Label("ready"))
        .id();
    let label_only = app.world_mut().spawn().insert(Label("waiting")).id();

    app.add_system(move |query: Query<(Entity, Option<(&Health, &Label)>)>| {
        assert_eq!(query.count(), 3);
        assert!(query.get(health_only).unwrap().1.is_none());
        assert!(query.get(label_only).unwrap().1.is_none());

        let (health, label) = query.get(both).unwrap().1.unwrap();
        assert_eq!(health.0, 2);
        assert_eq!(label.0, "ready");
    });

    app.update();
}

#[test]
fn optional_data_composes_with_filters() {
    let mut app = App::new();
    let selected_without_health = app.world_mut().spawn().insert(Active).id();
    app.world_mut().spawn().insert(Active).insert(Health(8));
    app.world_mut().spawn().insert(Health(9));

    app.add_system(
        move |query: Query<(Entity, Option<&Health>), With<Active>>| {
            assert_eq!(query.count(), 2);
            assert!(query.get(selected_without_health).unwrap().1.is_none());
        },
    );

    app.update();
}

#[test]
fn optional_data_get_returns_none_only_for_a_nonmatching_entity() {
    let mut app = App::new();
    let entity = app.world_mut().spawn().id();
    let stale = app.world_mut().spawn().id();
    assert!(app.world_mut().despawn(stale));

    app.add_system(move |query: Query<Option<&Health>>| {
        assert!(query.get(entity).unwrap().is_none());
        assert!(query.get(stale).is_none());
    });

    app.update();
}

#[test]
fn single_accepts_one_entity_without_optional_data() {
    let mut app = App::new();
    app.world_mut().spawn();

    app.add_system(|single: Single<Option<&Health>>| {
        assert!(single.into_inner().is_none());
    });

    app.update();
}

#[test]
fn single_optional_mutable_data_can_be_absent() {
    let mut app = App::new();
    app.world_mut().spawn();

    app.add_system(|single: Single<Option<&mut Health>>| {
        assert!(single.into_inner().is_none());
    });

    app.update();
}

#[test]
fn single_optional_mutable_data_can_be_updated_when_present() {
    let mut app = App::new();
    let entity = app.world_mut().spawn().insert(Health(10)).id();

    app.add_system(|single: Single<Option<&mut Health>>| {
        let mut data = single.into_inner();
        data.as_mut().unwrap().0 += 4;
    });

    app.update();
    assert_eq!(app.world().get_component::<Health>(entity).unwrap().0, 14);
}
