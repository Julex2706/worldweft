use worldweft::prelude::*;

#[derive(Component)]
struct A;
#[derive(Component)]
struct B;
#[derive(Component)]
struct C;
#[derive(Component)]
struct Marker;

type AOrBWithoutC = (Or<With<A>, With<B>>, Without<C>);
type NestedAOrBOrC = Or<Or<With<A>, With<B>>, With<C>>;

#[test]
fn or_filter_matches_the_union_without_duplicate_entities() {
    let mut app = App::new();
    let a_only = app.world_mut().spawn().insert(A).id();
    let b_only = app.world_mut().spawn().insert(B).id();
    let both = app.world_mut().spawn().insert(A).insert(B).id();
    let neither = app.world_mut().spawn().insert(C).id();

    app.add_system(move |query: Query<Entity, Or<With<A>, With<B>>>| {
        assert_eq!(query.count(), 3);
        assert!(query.has(a_only));
        assert!(query.has(b_only));
        assert!(query.has(both));
        assert!(!query.has(neither));
    });

    app.update();
}

#[test]
fn or_filter_composes_with_tuple_filters() {
    let mut app = App::new();
    let a = app.world_mut().spawn().insert(A).id();
    let b = app.world_mut().spawn().insert(B).id();
    let both = app.world_mut().spawn().insert(A).insert(B).id();
    let excluded = app.world_mut().spawn().insert(B).insert(C).id();

    app.add_system(move |query: Query<Entity, AOrBWithoutC>| {
        assert_eq!(query.count(), 3);
        assert!(query.has(a));
        assert!(query.has(b));
        assert!(query.has(both));
        assert!(!query.has(excluded));
    });

    app.update();
}

#[test]
fn nested_or_filters_match_any_nested_branch() {
    let mut app = App::new();
    let a = app.world_mut().spawn().insert(A).id();
    let b = app.world_mut().spawn().insert(B).id();
    let c = app.world_mut().spawn().insert(C).id();
    let none = app.world_mut().spawn().insert(Marker).id();

    app.add_system(move |query: Query<Entity, NestedAOrBOrC>| {
        assert_eq!(query.count(), 3);
        assert!(query.has(a));
        assert!(query.has(b));
        assert!(query.has(c));
        assert!(!query.has(none));
    });

    app.update();
}

#[test]
fn or_of_complementary_filters_matches_every_live_entity() {
    let mut app = App::new();
    let with_a = app.world_mut().spawn().insert(A).id();
    let without_a = app.world_mut().spawn().insert(B).id();

    app.add_system(move |query: Query<Entity, Or<With<A>, Without<A>>>| {
        assert_eq!(query.count(), 2);
        assert!(query.has(with_a));
        assert!(query.has(without_a));
    });

    app.update();
}

#[test]
fn truly_disjoint_or_and_tuple_filters_allow_mutable_queries() {
    let mut app = App::new();
    app.add_system(
        |_: Query<&mut Marker, Or<With<A>, With<B>>>,
         _: Query<&mut Marker, (Without<A>, Without<B>)>| {},
    );
}

#[test]
fn optional_data_does_not_make_its_component_a_match_requirement() {
    let mut app = App::new();
    app.add_system(|_: Query<Option<&mut Marker>>, _: Query<&mut Marker, Without<Marker>>| {});
}

#[test]
#[should_panic(expected = "conflicting parameter access")]
fn optional_mutable_data_conflicts_when_another_query_requires_it() {
    let mut app = App::new();
    app.add_system(|_: Query<Option<&mut Marker>>, _: Query<&mut Marker>| {});
}

#[test]
#[should_panic(expected = "conflicting parameter access")]
fn detects_overlap_between_or_branches_and_without_left() {
    let mut app = App::new();
    app.add_system(
        |_: Query<&mut Marker, Or<With<A>, With<B>>>, _: Query<&mut Marker, Without<A>>| {},
    );
}

#[test]
#[should_panic(expected = "conflicting parameter access")]
fn detects_overlap_between_or_branches_and_without_right() {
    let mut app = App::new();
    app.add_system(
        |_: Query<&mut Marker, Or<With<A>, With<B>>>, _: Query<&mut Marker, Without<B>>| {},
    );
}

#[test]
#[should_panic(expected = "conflicting parameter access")]
fn detects_overlap_when_or_has_a_without_branch() {
    let mut app = App::new();
    app.add_system(
        |_: Query<&mut Marker, Or<With<A>, Without<B>>>, _: Query<&mut Marker, With<B>>| {},
    );
}

#[cfg(feature = "or_data")]
#[test]
#[should_panic(expected = "accesses the same component more than once")]
fn detects_shared_mutable_access_inside_one_or_data_parameter() {
    let mut app = App::new();
    app.add_system(|_: Query<Or<&mut Marker, &mut Marker>>| {});
}
