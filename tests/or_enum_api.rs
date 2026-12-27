#![cfg(feature = "or_data")]

use worldweft::prelude::*;

#[test]
fn variants_support_inspection_and_extraction() {
    let left: Or<u8, &str> = Left(7);
    assert!(left.is_left());
    assert!(!left.is_right());
    assert_eq!(left.left(), Some(&7));
    assert_eq!(left.right(), None);
    assert_eq!(left.into_left(), Some(7));

    let right: Or<u8, &str> = Right("blue");
    assert!(right.is_right());
    assert!(!right.is_left());
    assert_eq!(right.left(), None);
    assert_eq!(right.right(), Some(&"blue"));
    assert_eq!(right.into_right(), Some("blue"));
}

#[test]
fn map_methods_transform_only_the_selected_branch() {
    let left: Or<u8, &str> = Left(4);
    assert!(matches!(left.map_left(|value| value * 2), Left(8)));

    let right: Or<u8, &str> = Right("x");
    assert!(matches!(right.map_right(str::len), Right(1)));

    let value: Or<u8, &str> = Right("rust");
    assert!(matches!(
        value.map(|left| left.to_string(), str::len),
        Right(4)
    ));
}

#[test]
fn map_or_methods_use_the_correct_default_and_mapper() {
    let left: Or<u8, &str> = Left(5);
    assert_eq!(left.left_map_or(0, |value| value + 1), 6);

    let right: Or<u8, &str> = Right("hi");
    assert_eq!(right.left_map_or(9, |_| 0), 9);

    let right: Or<u8, &str> = Right("hey");
    assert_eq!(right.right_map_or(0, str::len), 3);

    let left: Or<u8, &str> = Left(2);
    assert_eq!(left.right_map_or(8, str::len), 8);
}

#[test]
fn lazy_defaults_run_only_for_the_missing_branch() {
    let calls = std::cell::Cell::new(0);
    let left: Or<u8, &str> = Left(2);
    assert_eq!(
        left.left_map_or_else(
            || {
                calls.set(calls.get() + 1);
                0
            },
            |value| value as usize,
        ),
        2
    );
    assert_eq!(calls.get(), 0);

    let right: Or<u8, &str> = Right("x");
    assert_eq!(
        right.right_map_or_else(
            || {
                calls.set(calls.get() + 1);
                0
            },
            str::len,
        ),
        1
    );
    assert_eq!(calls.get(), 0);

    let right: Or<u8, &str> = Right("x");
    assert_eq!(
        right.left_map_or_else(
            || {
                calls.set(calls.get() + 1);
                12
            },
            |_| 0,
        ),
        12
    );
    assert_eq!(calls.get(), 1);
}

#[test]
fn flip_swaps_variants_and_payloads() {
    let left: Or<u8, &str> = Left(3);
    assert!(matches!(left.flip(), Right(3)));

    let right: Or<u8, &str> = Right("right");
    assert!(matches!(right.flip(), Left("right")));
}

#[test]
fn conversions_to_and_from_result_preserve_both_payloads() {
    let left: Or<u8, &str> = Result::<u8, &str>::Ok(10).into();
    assert!(matches!(left, Left(10)));

    let right: Or<u8, &str> = Result::<u8, &str>::Err("error").into();
    assert!(matches!(right, Right("error")));

    let ok: Result<u8, &str> = Left(11).into();
    assert_eq!(ok, Ok(11));

    let err: Result<u8, &str> = Right("failure").into();
    assert_eq!(err, Err("failure"));
}

#[test]
fn conversions_to_and_from_option_use_default_for_none() {
    let some: Or<u8, String> = Some(6).into();
    assert!(matches!(some, Left(6)));

    let none: Or<u8, String> = Option::<u8>::None.into();
    assert!(matches!(none, Right(value) if value.is_empty()));

    let left: Option<u8> = Or::<u8, String>::Left(13).into();
    assert_eq!(left, Some(13));

    let right: Option<u8> = Right(String::from("discarded")).into();
    assert_eq!(right, None);
}

#[test]
#[should_panic(expected = "called unwrap_left on a Right")]
fn unwrap_left_panics_on_the_right_variant() {
    let value: Or<u8, &str> = Right("no");
    let _ = value.unwrap_left();
}

#[test]
#[should_panic(expected = "called unwrap_right on a Left")]
fn unwrap_right_panics_on_the_left_variant() {
    let value: Or<u8, &str> = Left(1);
    let _ = value.unwrap_right();
}
