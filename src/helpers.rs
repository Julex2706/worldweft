//! Helpers for the project.
//!
//! Provides [`for_each!`], a helper macro that invokes another macro once
//! for each item in a sequence, passing the accumulated items to each
//! invocation.

/// Invokes a macro for each item in a sequence, passing all preceding items
/// along with the current item.
///
/// The first argument specifies the macro to invoke, followed by a semicolon
/// and a comma-separated sequence of items.
///
/// Each invocation receives the preceding items and the current item as
/// separate arguments.
macro_rules! for_each {
    ($mac:ident; $($items:tt),* $(,)?) => {
        for_each!(@next $mac [] $($items)*);
    };

    (@next $mac:ident [] $item:tt) => {
        $mac!($item);
    };

    (@next $mac:ident [$($acc:tt)*] $item:tt) => {
        for_each!(@next $mac [] $($acc)*);
        $mac!($($acc,)* $item);
    };

    (@next $mac:ident [$($acc:tt)*] $item:tt $($items:tt)*) => {
        for_each!(@next $mac [$($acc)* $item] $($items)*);
    };
}

pub(crate) use for_each;