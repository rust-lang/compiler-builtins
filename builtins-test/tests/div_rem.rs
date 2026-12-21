#![feature(f128)]
#![allow(unused_macros, unused_features)]

use builtins_test::*;
use compiler_builtins::int::sdiv::{
    __divdi3, __divmoddi4, __divmodsi4, __divmodti4, __divsi3, __divti3, __moddi3, __modsi3,
    __modti3,
};
use compiler_builtins::int::udiv::{
    __udivdi3, __udivmoddi4, __udivmodsi4, __udivmodti4, __udivsi3, __udivti3, __umoddi3,
    __umodsi3, __umodti3, slice_single_shift_binary_long, u128_divide_sparc,
};

// Division algorithms have by far the nastiest and largest number of edge cases, and experience shows
// that sometimes 100_000 iterations of the random fuzzer is needed.

/// Creates intensive test functions for division functions of a certain size
macro_rules! test {
    (
        $uX:ident, // unsigned integer that will be shifted
        $iX:ident, // signed version of $uX
        $test_name:ident, // name of the test function
        $udivmod:ident, // unsigned division function returning the quotient and remainder
        $udiv:ident, // unsigned division function returning the quotient
        $umod:ident, // unsigned division function returning the remainder
        $sdivmod:ident, // signed division function returning the quotient and remainder
        $sdiv:ident, // signed division function returning the quotient
        $smod:ident, // signed division function returning the remainder
    ) => {
        #[test]
        fn $test_name() {
            fuzz_2(N, |lhs, rhs| {
                if rhs == 0 {
                    return;
                }

                let mut rem: $uX = 0;
                let quo: $uX = $udivmod(lhs, rhs, Some(&mut rem));
                // use checked arithmetic instead of a plain
                // `lhs != rhs.wrapping_mul(quo).wrapping_add(rem)`, because it would accept
                // quotients with high set bits that get erased
                if rhs <= rem
                    || (Some(lhs) != rhs.checked_mul(quo).and_then(|p| p.checked_add(rem)))
                {
                    panic!(
                        "{}({lhs}, {rhs}): std:({}, {}) builtins:({quo}, {rem})",
                        stringify!($udivmod),
                        lhs.wrapping_div(rhs),
                        lhs.wrapping_rem(rhs),
                    );
                }
                let quo1 = $udiv(lhs, rhs);
                let rem1 = $umod(lhs, rhs);
                if (quo1 != quo) || (rem1 != rem) {
                    panic!(
                        "{}({lhs}, {rhs}) and {}({lhs}, {rhs}): expected:({quo}, {rem}) \
                        builtins:({quo1}, {rem1})",
                        stringify!($udiv),
                        stringify!($umod),
                    );
                }

                // test the signed division functions also
                let lhs = lhs as $iX;
                let rhs = rhs as $iX;
                let mut rem: $iX = 0;
                let quo: $iX = $sdivmod(lhs, rhs, &mut rem);
                // It fortunately happens that this holds for all cases with the standard
                // implementation of signed division. But this has the same blind spot that
                // the unsigned case has, and we end up just inverting the standard
                // implementation and doing the same check.
                /*
                assert_eq!(lhs, rhs.wrapping_mul(quo).wrapping_add(rem));
                let incorrect_rem = if rem == 0 {
                    false
                } else if rhs == $iX::MIN {
                    // `rhs.wrapping_abs()` would overflow, so handle this case
                    // separately.
                    (lhs.is_negative() != rem.is_negative()) || (rem == $iX::MIN)
                } else {
                    (lhs.is_negative() != rem.is_negative())
                        || (rhs.wrapping_abs() <= rem.wrapping_abs())
                };
                */
                let lhs_neg = lhs < 0;
                let rhs_neg = rhs < 0;
                // convert because of the checked ops not working with $iX::MIN
                let mut lhs_mag = lhs as $uX;
                let mut rhs_mag = rhs as $uX;
                let mut quo_mag = quo as $uX;
                let mut rem_mag = rem as $uX;
                if lhs_neg {
                    lhs_mag = lhs_mag.wrapping_neg();
                    rem_mag = rem_mag.wrapping_neg();
                }
                if rhs_neg {
                    rhs_mag = rhs_mag.wrapping_neg();
                }
                if lhs_neg != rhs_neg {
                    quo_mag = quo_mag.wrapping_neg();
                }
                if rhs_mag <= rem_mag
                    || (Some(lhs_mag)
                        != rhs_mag
                            .checked_mul(quo_mag)
                            .and_then(|p| p.checked_add(rem_mag)))
                {
                    panic!(
                        "{}({lhs}, {rhs}): std:({}, {}) builtins:({quo}, {rem})",
                        stringify!($sdivmod),
                        lhs.wrapping_div(rhs),
                        lhs.wrapping_rem(rhs),
                    );
                }
                let quo1 = $sdiv(lhs, rhs);
                let rem1 = $smod(lhs, rhs);
                if (quo1 != quo) || (rem1 != rem) {
                    panic!(
                        "{}({lhs}, {rhs}) and {}({lhs}, {rhs}): expected:({quo}, {rem}) \
                        builtins:({quo1}, {rem1})",
                        stringify!($sdiv),
                        stringify!($smod),
                    );
                }
            });
        }
    };
}

test!(
    u32,
    i32,
    div_rem_si4,
    __udivmodsi4,
    __udivsi3,
    __umodsi3,
    __divmodsi4,
    __divsi3,
    __modsi3,
);
test!(
    u64,
    i64,
    div_rem_di4,
    __udivmoddi4,
    __udivdi3,
    __umoddi3,
    __divmoddi4,
    __divdi3,
    __moddi3,
);
test!(
    u128,
    i128,
    div_rem_ti4,
    __udivmodti4,
    __udivti3,
    __umodti3,
    __divmodti4,
    __divti3,
    __modti3,
);

#[test]
fn divide_sparc() {
    fuzz_2(N, |lhs, rhs| {
        if rhs == 0 {
            return;
        }

        let mut rem: u128 = 0;
        let quo: u128 = u128_divide_sparc(lhs, rhs, &mut rem);
        if rhs <= rem || (Some(lhs) != rhs.checked_mul(quo).and_then(|p| p.checked_add(rem))) {
            panic!(
                "u128_divide_sparc({lhs}, {rhs}): std:({}, {}), builtins:({quo}, {rem})",
                lhs.wrapping_div(rhs),
                lhs.wrapping_rem(rhs),
            );
        }
    });
}

/// Creates tests for the algorithm that is used on AVR and MSP430, since those targets cannot run
/// these tests
macro_rules! single_shift {
    ($($uX:ident, $test_name:ident);* $(;)?) => {
        $(
            #[test]
            fn $test_name() {
                fuzz_2(N, |lhs: $uX, rhs: $uX| {
                    let mut rem = [0; size_of::<$uX>()];
                    let mut quo = lhs.to_le_bytes();
                    // SAFETY: the slices have equal lengths between 1 and 31 bytes
                    let zero_div = unsafe {
                        slice_single_shift_binary_long(&mut rem, &mut quo, &rhs.to_le_bytes())
                    };
                    let found = ($uX::from_le_bytes(quo), $uX::from_le_bytes(rem), zero_div);
                    let expected = if rhs == 0 {
                        (if lhs == 0 { 0 } else { $uX::MAX }, lhs, true)
                    } else {
                        (lhs / rhs, lhs % rhs, false)
                    };
                    assert_eq!(found, expected, "{lhs} / {rhs}");
                });
            }
        )*
    };
}

single_shift! {
    u32, divide_single_shift_32;
    u64, divide_single_shift_64;
    u128, divide_single_shift_128;
}

macro_rules! float {
    ($($f:ty, $fn:ident, $apfloat_ty:ident, $sys_available:meta);*;) => {
        $(
            #[test]
            fn $fn() {
                use imp::$fn;
                use compiler_builtins::support::Float;
                use core::ops::Div;

                fuzz_float_2(N, |x: $f, y: $f| {
                    let quo0: $f = apfloat_fallback!($f, $apfloat_ty, $sys_available, Div::div, x, y);
                    let quo1: $f = $fn(x, y);

                    // ARM SIMD instructions always flush subnormals to zero
                    if cfg!(target_arch = "arm") &&
                        ((Float::is_subnormal(quo0)) || Float::is_subnormal(quo1)) {
                        return;
                    }

                    if !Float::eq_repr(quo0, quo1) {
                        panic!(
                            "{}({:?}, {:?}): std: {:?}, builtins: {:?}",
                            stringify!($fn),
                            x,
                            y,
                            quo0,
                            quo1
                        );
                    }
                });
            }
        )*
    };
}

mod float_div {
    mod imp {
        pub use compiler_builtins::float::div::{__divdf3, __divsf3};
        #[cfg(f128_enabled)]
        cfg_select! {
            any(target_arch = "powerpc", target_arch = "powerpc64") => {
                pub use compiler_builtins::float::div::__divkf3 as __divtf3;
            }
            _ => {
                pub use compiler_builtins::float::div::__divtf3;
            }
        }
    }

    use super::*;

    // Hard float is inaccurate on i586 but we can still test against apfloat.
    float! {
        f32, __divsf3, Single, not(x86_no_sse2);
        f64, __divdf3, Double, not(x86_no_sse2);
    }

    #[cfg(f128_enabled)]
    float! {
        f128, __divtf3, Quad, not(no_sys_f128);
    }
}
