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
