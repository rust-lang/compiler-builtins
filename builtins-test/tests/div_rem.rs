#![feature(f128)]
#![allow(unused_macros, unused_features)]

use std::fmt::Debug;
use std::hint::black_box;
use std::process::Command;

use builtins_test::*;
use compiler_builtins::int::sdiv::{
    __divdi3, __divmoddi4, __divmodsi4, __divmodti4, __divsi3, __divti3, __moddi3, __modsi3,
    __modti3,
};
use compiler_builtins::int::udiv::{
    __udivdi3, __udivmoddi4, __udivmodsi4, __udivmodti4, __udivsi3, __udivti3, __umoddi3,
    __umodsi3, __umodti3, slice_single_shift_binary_long, u128_divide_sparc,
};
use compiler_builtins::support::Int;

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

/// How the quotient of division-by-zero behaves on this target. See `zero_div_fn` in
/// `compiler-builtins/src/int/specialized_div_rem/mod.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)]
enum ZeroDiv {
    /// the quotient saturates
    Saturate,
    /// all bits set
    AllOnes,
    /// all bits set, except that it is numerical 1 for negative numerators
    AllOnesOrOne,
    /// all bits unset
    Zero,
    /// there is an exception
    Trap,
}

const ZERO_DIV: ZeroDiv = cfg_select! {
    any(target_arch = "riscv32", target_arch = "riscv64") => ZeroDiv::AllOnes,
    target_arch = "bpf" => ZeroDiv::Zero,
    target_arch = "avr" => ZeroDiv::AllOnesOrOne,
    any(
        target_family = "wasm",
        target_arch = "sparc",
        target_arch = "sparc64",
        target_arch = "mips",
        target_arch = "mips32r6",
        target_arch = "mips64",
        target_arch = "mips64r6",
        target_arch = "xtensa",
        target_arch = "x86",
        target_arch = "x86_64",
        target_arch = "s390x",
        target_arch = "m68k",
        all(target_arch = "csky", target_feature = "hwdiv"),
    ) => ZeroDiv::Trap,
    all(
        any(target_arch = "aarch64", target_arch = "arm64ec"),
        target_os = "windows"
    ) => ZeroDiv::Trap,
    target_arch = "aarch64" => ZeroDiv::Zero,
    all(target_arch = "arm", target_env = "msvc") => ZeroDiv::Trap,
    // this includes the ARM EABI when using our `__aeabi_*div0`
    _ => ZeroDiv::Saturate,
};

/// Returns the expected quotient
fn expected_quo<I: Int>(n: I) -> I {
    match ZERO_DIV {
        // saturating default for `ZeroDiv::Trap`
        ZeroDiv::Saturate | ZeroDiv::Trap => {
            if n < I::ZERO {
                I::MIN
            } else if n == I::ZERO {
                I::ZERO
            } else {
                I::MAX
            }
        }
        ZeroDiv::AllOnes => !I::ZERO,
        ZeroDiv::AllOnesOrOne => {
            if n < I::ZERO {
                I::ONE
            } else {
                !I::ZERO
            }
        }
        ZeroDiv::Zero => I::ZERO,
    }
}

/// A division by zero to test
struct ZeroDivCase {
    name: String,
    /// Divides by zero. To make this easy and because there are only a few cases anyways, just use
    /// formatted strings of the quotient and remainder that the function returns.
    run: Box<dyn Fn() -> String>,
    /// The expected output of `run` if division by zero does not trap
    expected: String,
}

impl ZeroDivCase {
    fn new<T: Debug + 'static>(
        name: &str,
        numerator: T,
        expected: (Option<T>, Option<T>),
        run: impl Fn() -> (Option<T>, Option<T>) + 'static,
    ) -> Self {
        Self {
            name: format!("{name}({numerator:?}, 0)"),
            run: Box::new(move || format!("{:?}", run())),
            expected: format!("{expected:?}"),
        }
    }
}

/// Pushes the division by zero cases of the functions of one size
macro_rules! zero_div_cases {
    (
        $cases:ident, // `Vec` of cases to push to
        $uX:ident, // unsigned integer type of the functions
        $iX:ident, // signed version of $uX
        $udivmod:ident, // unsigned division function returning the quotient and remainder
        $udiv:ident, // unsigned division function returning the quotient
        $umod:ident, // unsigned division function returning the remainder
        $sdivmod:ident, // signed division function returning the quotient and remainder
        $sdiv:ident, // signed division function returning the quotient
        $smod:ident, // signed division function returning the remainder
    ) => {
        for n in [0, 1, 7, $uX::MAX] {
            let quo = expected_quo(n);
            $cases.push(ZeroDivCase::new(
                stringify!($udivmod),
                n,
                (Some(quo), Some(n)),
                move || {
                    let mut rem = 0;
                    let quo = $udivmod(black_box(n), black_box(0), Some(&mut rem));
                    (Some(quo), Some(rem))
                },
            ));
            $cases.push(ZeroDivCase::new(
                stringify!($udiv),
                n,
                (Some(quo), None),
                move || (Some($udiv(black_box(n), black_box(0))), None),
            ));
            $cases.push(ZeroDivCase::new(
                stringify!($umod),
                n,
                (None, Some(n)),
                move || (None, Some($umod(black_box(n), black_box(0)))),
            ));
        }
        for n in [$iX::MIN, -7, -1, 0, 1, 7, $iX::MAX] {
            let quo = expected_quo(n);
            $cases.push(ZeroDivCase::new(
                stringify!($sdivmod),
                n,
                (Some(quo), Some(n)),
                move || {
                    let mut rem = 0;
                    let quo = $sdivmod(black_box(n), black_box(0), &mut rem);
                    (Some(quo), Some(rem))
                },
            ));
            $cases.push(ZeroDivCase::new(
                stringify!($sdiv),
                n,
                (Some(quo), None),
                move || (Some($sdiv(black_box(n), black_box(0))), None),
            ));
            $cases.push(ZeroDivCase::new(
                stringify!($smod),
                n,
                (None, Some(n)),
                move || (None, Some($smod(black_box(n), black_box(0)))),
            ));
        }
    };
}

/// Returns all the division by zero cases
fn zero_div_cases() -> Vec<ZeroDivCase> {
    let mut cases = Vec::new();
    zero_div_cases!(
        cases,
        u32,
        i32,
        __udivmodsi4,
        __udivsi3,
        __umodsi3,
        __divmodsi4,
        __divsi3,
        __modsi3,
    );
    zero_div_cases!(
        cases,
        u64,
        i64,
        __udivmoddi4,
        __udivdi3,
        __umoddi3,
        __divmoddi4,
        __divdi3,
        __moddi3,
    );
    zero_div_cases!(
        cases,
        u128,
        i128,
        __udivmodti4,
        __udivti3,
        __umodti3,
        __divmodti4,
        __divti3,
        __modti3,
    );
    for n in [0, 1, 7, u128::MAX] {
        cases.push(ZeroDivCase::new(
            "u128_divide_sparc",
            n,
            (Some(expected_quo(n)), Some(n)),
            move || {
                let mut rem = 0;
                let quo = u128_divide_sparc(black_box(n), black_box(0), &mut rem);
                (Some(quo), Some(rem))
            },
        ));
    }
    cases
}

/// The environment variable that tells `zero_div_child` which case to run
const ZERO_DIV_CASE: &str = "BUILTINS_TEST_ZERO_DIV_CASE";

/// The exit code of `zero_div_child` if the division does not trap
const NO_TRAP_EXIT_CODE: i32 = 2;

#[cfg(unix)]
mod trap {
    use std::ffi::c_int;

    const SIGTRAP: c_int = 5;
    const SIGFPE: c_int = 8;

    /// The exit code of `zero_div_child` after `SIGFPE`
    const SIGFPE_EXIT_CODE: i32 = 97;
    /// The exit code of `zero_div_child` after `SIGTRAP`
    const SIGTRAP_EXIT_CODE: i32 = 98;

    /// NOTE: On MIPS, QEMU's user mode loses the break code and delivers `SIGTRAP` instead
    /// (`generate_exception_break` in `target/mips/tcg/translate.c` stores the code in
    /// `error_code`, but then raises the exception with an `error_code` of 0, as of QEMU 11.1.2)
    const MIPS: bool = cfg!(any(
        target_arch = "mips",
        target_arch = "mips32r6",
        target_arch = "mips64",
        target_arch = "mips64r6"
    ));

    /// The exit codes of `zero_div_child` that mean that it trapped as expected.
    pub const EXIT_CODES: &[i32] = if MIPS {
        &[SIGFPE_EXIT_CODE, SIGTRAP_EXIT_CODE]
    } else {
        &[SIGFPE_EXIT_CODE]
    };

    unsafe extern "C" {
        fn signal(signum: c_int, handler: extern "C" fn(c_int)) -> usize;
        fn _exit(status: c_int) -> !;
    }

    extern "C" fn on_signal(signum: c_int) {
        let code = if signum == SIGFPE {
            SIGFPE_EXIT_CODE
        } else {
            SIGTRAP_EXIT_CODE
        };
        // SAFETY: `_exit` is async-signal-safe
        unsafe { _exit(code) }
    }

    /// Makes the process exit with `SIGFPE_EXIT_CODE` upon `SIGFPE`, and on MIPS with
    /// `SIGTRAP_EXIT_CODE` upon `SIGTRAP`. Exiting instead of being terminated by the signal also
    /// prevents core dumps.
    pub fn install() {
        // SAFETY: `on_signal` only calls async-signal-safe functions
        unsafe {
            signal(SIGFPE, on_signal);
            if MIPS {
                signal(SIGTRAP, on_signal);
            }
        }
    }
}

#[cfg(windows)]
mod trap {
    /// `STATUS_INTEGER_DIVIDE_BY_ZERO`
    pub const EXIT_CODES: &[i32] = &[0xC0000094_u32 as i32];

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn SetErrorMode(mode: u32) -> u32;
    }

    /// Prevents error dialogs for the exception
    pub fn install() {
        const SEM_NOGPFAULTERRORBOX: u32 = 0x0002;
        // SAFETY: this only changes the error mode of the process
        unsafe { SetErrorMode(SEM_NOGPFAULTERRORBOX) };
    }
}

/// Divides by zero for `zero_div` when it is run in a subprocess, and does nothing otherwise
#[test]
fn zero_div_child() {
    let Some(i) = std::env::var_os(ZERO_DIV_CASE) else {
        return;
    };
    let i: usize = i.to_str().unwrap().parse().unwrap();
    #[cfg(any(unix, windows))]
    trap::install();
    let found = (zero_div_cases()[i].run)();
    println!("did not trap: {found}");
    std::process::exit(NO_TRAP_EXIT_CODE);
}

/// Runs `zero_div_cases` with case index `i` in `zero_div_child` in a subprocess.
/// Returns a description of the problem if it did not trap.
#[cfg(any(unix, windows))]
fn run_trapping_case(i: usize) -> Option<String> {
    let exe = std::env::current_exe().unwrap();
    // The runner (e.g. QEMU) is needed for running the subprocess, if Cargo got it from the
    // environment
    let runner_var = format!(
        "CARGO_TARGET_{}_RUNNER",
        env!("BUILTINS_TEST_TARGET")
            .to_uppercase()
            .replace(['-', '.'], "_")
    );
    let runner = std::env::var(&runner_var).unwrap_or_default();
    let mut runner = runner.split_whitespace();
    let mut cmd = match runner.next() {
        Some(program) => {
            let mut cmd = Command::new(program);
            cmd.args(runner).arg(exe);
            cmd
        }
        None => Command::new(exe),
    };
    let output = cmd
        .args([
            "zero_div_child",
            "--exact",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(ZERO_DIV_CASE, i.to_string())
        .output()
        .unwrap_or_else(|e| {
            panic!(
                "failed to run the test binary in a subprocess ({e}), set `{runner_var}` if it \
                needs a runner"
            )
        });
    if output
        .status
        .code()
        .is_some_and(|code| trap::EXIT_CODES.contains(&code))
    {
        None
    } else {
        Some(format!(
            "expected a trap, found {} with the output:\n{}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr),
        ))
    }
}

#[cfg(not(any(unix, windows)))]
fn run_trapping_case(_: usize) -> Option<String> {
    unreachable!()
}

#[test]
fn zero_div() {
    if ZERO_DIV == ZeroDiv::Trap && cfg!(not(any(unix, windows))) {
        eprintln!("skipping `zero_div`, only running trap detection on Unix-likes and Windows");
        return;
    }
    let mut failures = Vec::new();
    for (i, case) in zero_div_cases().iter().enumerate() {
        let failure = if ZERO_DIV == ZeroDiv::Trap {
            run_trapping_case(i)
        } else {
            let found = (case.run)();
            (found != case.expected).then(|| format!("expected {}, found {found}", case.expected))
        };
        if let Some(failure) = failure {
            failures.push(format!("{}: {failure}", case.name));
        }
    }
    if !failures.is_empty() {
        panic!(
            "division by zero should be `{ZERO_DIV:?}`, but:\n{}",
            failures.join("\n")
        );
    }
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
