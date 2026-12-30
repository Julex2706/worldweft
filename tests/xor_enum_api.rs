#![cfg(feature = "or_data")]

use worldweft::prelude::*;

#[test]
fn xor_enum_inspection_mapping_and_conversions_work_for_both_variants() {
    let left: Xor<u8, &str> = Xor::Left(7);
    assert!(left.is_left());
    assert!(!left.is_right());
    assert_eq!(left.left(), Some(&7));
    assert_eq!(left.right(), None);
    assert!(matches!(left.map_left(|value| value + 1), Xor::Left(8)));

    let right: Xor<u8, &str> = Xor::Right("blue");
    assert!(right.is_right());
    assert!(!right.is_left());
    assert_eq!(right.left(), None);
    assert_eq!(right.right(), Some(&"blue"));
    assert!(matches!(right.map_right(str::len), Xor::Right(4)));

    let result: Result<u8, &str> = Xor::Left(11).into();
    assert_eq!(result, Ok(11));
    let result: Result<u8, &str> = Xor::Right("failure").into();
    assert_eq!(result, Err("failure"));

    let from_result: Xor<u8, &str> = Result::<u8, &str>::Err("error").into();
    assert!(matches!(from_result, Xor::Right("error")));
    let from_option: Xor<u8, String> = Option::<u8>::None.into();
    assert!(matches!(from_option, Xor::Right(value) if value.is_empty()));
}
