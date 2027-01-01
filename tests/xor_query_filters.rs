use worldweft::prelude::*;

#[derive(Component)]
struct A;
#[derive(Component)]
struct B;
#[derive(Component)]
struct C;
#[derive(Component)]
struct Marker;

#[test]
fn xor_filter_matches_exactly_one_branch() {
    let mut app = App::new();
    let a_only = app.world_mut().spawn().insert(A).id();
    let b_only = app.world_mut().spawn().insert(B).id();
    let both = app.world_mut().spawn().insert(A).insert(B).id();
    let neither = app.world_mut().spawn().insert(C).id();

    app.add_system(move |query: Query<Entity, Xor<With<A>, With<B>>>| {
        assert_eq!(query.count(), 2);
        assert!(query.has(a_only));
        assert!(query.has(b_only));
        assert!(!query.has(both));
        assert!(!query.has(neither));
    });

    app.update();
}

#[test]
fn nested_xor_filter_composes_with_or_and_tuple_filters() {
    let mut app = App::new();
    let a_only = app.world_mut().spawn().insert(A).insert(Marker).id();
    let a_and_b = app
        .world_mut()
        .spawn()
        .insert(A)
        .insert(B)
        .insert(Marker)
        .id();
    let c_only = app.world_mut().spawn().insert(C).insert(Marker).id();
    let a_and_c = app
        .world_mut()
        .spawn()
        .insert(A)
        .insert(C)
        .insert(Marker)
        .id();
    app.world_mut().spawn().insert(A);

    app.add_system(
        move |query: Query<Entity, (Xor<Or<With<A>, With<B>>, With<C>>, With<Marker>)>| {
            assert_eq!(query.count(), 3);
            assert!(query.has(a_only));
            assert!(query.has(a_and_b));
            assert!(query.has(c_only));
            assert!(!query.has(a_and_c));
        },
    );

    app.update();
}
