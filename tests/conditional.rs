use std::cell::Cell;
use std::rc::Rc;
use worldweft::prelude::*;

#[derive(Resource, Default)]
struct RunCount(usize);

#[derive(Resource)]
struct Ready(bool);

#[derive(Event)]
struct Signal(u8);

#[test]
fn run_if_runs_unconditionally_when_no_condition_is_added() {
    let mut app = App::new();
    let runs = Rc::new(Cell::new(0));
    let system_runs = Rc::clone(&runs);

    app.add_system((move || system_runs.set(system_runs.get() + 1)).run_if());

    app.run_frames(2);
    assert_eq!(runs.get(), 2);
}

#[test]
fn resource_conditions_check_presence_and_predicate() {
    let mut app = App::new();
    app.insert_resource(RunCount::default());
    let mut system = (|mut runs: ResMut<RunCount>| runs.0 += 1).run_if();

    system.has_resource::<Ready>();
    system.has_resource_and::<Ready>(|ready| ready.0);
    app.add_system(system);

    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 0);

    app.world_mut().insert_resource(Ready(false));
    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 0);

    app.world_mut().insert_resource(Ready(true));
    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 1);
}

#[test]
fn event_conditions_only_match_readable_events() {
    let mut app = App::new();
    app.insert_resource(RunCount::default());
    let mut system = (|mut runs: ResMut<RunCount>| runs.0 += 1).run_if();

    system.event_sent::<Signal>();
    system.event_sent_and::<Signal>(|events| events.next().is_some_and(|event| event.0 == 7));
    app.add_system(system);

    app.world_mut()
        .get_resource_mut::<Events>()
        .unwrap()
        .send(Signal(7));

    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 0);

    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 1);
}

#[test]
fn nested_all_any_and_not_conditions_compose() {
    let mut app = App::new();
    app.insert_resource(RunCount::default());
    let mut passing_system = (|mut runs: ResMut<RunCount>| runs.0 += 1).run_if();

    passing_system.all(|condition| {
        condition.custom(|_| true);
        condition.any(|condition| {
            condition.custom(|_| false);
            condition.custom(|_| true);
        });
    });
    passing_system.not(|condition| {
        condition.custom(|_| false);
    });
    app.add_system(passing_system);

    let mut blocked_system = (|mut runs: ResMut<RunCount>| runs.0 += 1).run_if();
    blocked_system.not(|condition| {
        condition.custom(|_| true);
    });
    app.add_system(blocked_system);

    app.update();
    assert_eq!(app.world().get_resource::<RunCount>().unwrap().0, 1);
}
