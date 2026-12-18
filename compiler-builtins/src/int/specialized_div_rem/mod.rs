// TODO: when `unsafe_block_in_unsafe_fn` is stabilized, remove this
#![allow(unused_unsafe)]
// The functions are complex with many branches, and explicit
// `return`s makes it clear where function exit points are
#![allow(clippy::needless_return)]
#![allow(clippy::comparison_chain)]
// Clippy is confused by the complex configuration
#![allow(clippy::if_same_then_else)]
#![allow(clippy::needless_bool)]

//! This `specialized_div_rem` module is originally from version 2.0.0 of the
//! `specialized-div-rem` crate. Note that `for` loops with ranges are not used in this
//! module, since unoptimized compilation may generate references to `memcpy`.
//!
//! The purpose of these macros is to easily change the both the division algorithm used
//! for a given integer size and the half division used by that algorithm. The way
//! functions call each other is also constructed such that linkers will find the chain of
//! software and hardware divisions needed for every size of signed and unsigned division.
//! For example, most target compilations do the following:
//!
//!  - Many 128 bit division functions like `u128::wrapping_div` use
//!    `std::intrinsics::unchecked_div`, which gets replaced by `__udivti3` because there
//!    is not a 128 bit by 128 bit hardware division function in most architectures.
//!    `__udivti3` uses `u128_div_rem` (this extra level of function calls exists because
//!    `__umodti3` and `__udivmodti4` also exist, and `specialized_div_rem` supplies just
//!    one function to calculate both the quotient and remainder. If configuration flags
//!    enable it, `impl_trifecta!` defines `u128_div_rem` to use the trifecta algorithm,
//!    which requires the half sized division `u64_by_u64_div_rem`. If the architecture
//!    supplies a 64 bit hardware division instruction, `u64_by_u64_div_rem` will be
//!    reduced to those instructions. Note that we do not specify the half size division
//!    directly to be `__udivdi3`, because hardware division would never be introduced.
//!  - If the architecture does not supply a 64 bit hardware division instruction, u64
//!    divisions will use functions such as `__udivdi3`. This will call `u64_div_rem`
//!    which is defined by `impl_delegate!`. The half division for this algorithm is
//!    `u32_by_u32_div_rem` which in turn becomes hardware division instructions or more
//!    software division algorithms.
//!  - If the architecture does not supply a 32 bit hardware instruction, linkers will
//!    look for `__udivsi3`. `impl_binary_long!` is used, but this  algorithm uses no half
//!    division, so the chain of calls ends here.
//!
//! On some architectures like x86_64, an asymmetrically sized division is supplied, in
//! which 128 bit numbers can be divided by 64 bit numbers. `impl_asymmetric!` is used to
//! extend the 128 by 64 bit division to a full 128 by 128 bit division.

// `allow(dead_code)` is used in various places, because the configuration code would otherwise be
// ridiculously complex

use crate::support::{CastFrom, CastInto, Int};

#[macro_use]
mod norm_shift;

#[macro_use]
mod binary_long;

// used on AVR and MSP430
#[allow(unused_imports)]
#[cfg(not(feature = "unstable-public-internals"))]
pub(crate) use self::binary_long::slice_single_shift_binary_long;
#[cfg(feature = "unstable-public-internals")]
pub use self::binary_long::slice_single_shift_binary_long;

#[macro_use]
mod delegate;

// used on SPARC
#[allow(unused_imports)]
#[cfg(not(feature = "unstable-public-internals"))]
pub(crate) use self::delegate::u128_divide_sparc;
#[cfg(feature = "unstable-public-internals")]
pub use self::delegate::u128_divide_sparc;

#[macro_use]
mod trifecta;

#[macro_use]
mod asymmetric;

/// The behavior of all divisions by zero is controlled by this function. The saturating quotient
/// (zero for `0 / 0`, MAX for positive numerators, and MIN for negative signed numerators) is
/// passed to this and returns the quotient to use (or diverges by calling the trap required by
/// ABI), and the remainder is always the numerator. This function should be impossible to reach by
/// Rust users, unless `core/std::unchecked_div/rem` is used in a way that violates its safety
/// contract. However, the symbols can be used directly or by code from other languages compiled
/// into the same program.
///
/// Some ABIs allow multiple choices in what to return, but whenever allowed, we return our
/// saturating quotient, and are always able to return the original numerator as remainder.
/// In case the execution environment resumes after the trap or a function doesn't actually diverge,
/// the saturating quotient is returned. In many cases there isn't a well defined ABI, but we try to
/// follow preexisting conventions to return a value or raise the standard exceptions.
#[cold]
#[allow(unused_variables)]
pub fn zero_div_fn<T>(quo: T) -> T
where
    T: Int + CastInto<i64> + CastFrom<i64>,
{
    core::cfg_select! {
        // RISC-V: "The quotient of division by zero has all bits set, and the remainder of
        // division by zero equals the dividend [it is the same for unsigned and signed division]"
        // (The RISC-V Instruction Set Manual Volume I, "M" Extension, "Division Operations").
        any(target_arch = "riscv32", target_arch = "riscv64") => !T::ZERO,
        // BPF: "If BPF program execution would result in division by zero, the destination
        // register is instead set to zero ... if execution would result in modulo by zero, for
        // ALU64 the value of the destination register is unchanged" (BPF Instruction Set
        // Architecture, RFC 9669, "1.3.1 Arithmetic instructions").
        target_arch = "bpf" => T::ZERO,
        // AVR: there is no ABI document. compiler-rt has inconsistent results with its generic C
        // implementations for 32 and 64 bits. libgcc (`libgcc/config/avr/lib1funcs.S`) consistently
        // returns `!T::ZERO` for the quotient and returns the dividend for unsigned divisions. The
        // signed divisions are just like the standard `impl_signed` from the `specialized-div-rem`
        // crate except there is no division-by-zero check at the very beginning, and instead it
        // just follows through with whatever the unsigned division returns, and negates the
        // quotient if their signs differ. This means that for a positive input, `!T::ZERO` is
        // returned, and for the negative input, that is negated resulting in `T::ONE`. We decide to
        // follow this so that in principle the compiler could omit the checks. Note that
        // `compiler-builtins` currently implements `__udivmodqi4` and `__udivmodhi4` this way for
        // AVR.
        target_arch = "avr" => {
            if quo < T::ZERO {
                T::ONE
            } else {
                !T::ZERO
            }
        }
        // WebAssembly: "If i2 is 0, then the result is undefined" (WebAssembly Specification,
        // "Numerics", `idiv_u`) and instructions trap when their result is undefined.
        target_family = "wasm" => {
            // SAFETY: `unreachable` only traps
            unsafe { core::arch::asm!("unreachable", options(noreturn, nomem, nostack)) }
        }
        // SPARC: libgcc uses software trap 2 (`ST_DIV0` in `libgcc/config/sparc/lb1spc.S`), which
        // Linux reports `SIGFPE` with `FPE_INTDIV` for, just like the trap of the hardware division
        // instructions (see `tl0_div0` and `tl0_divz` in `linux/arch/sparc/kernel/ttable_64.S`).
        any(target_arch = "sparc", target_arch = "sparc64") => {
            // SAFETY: `ta 2` only traps
            unsafe { core::arch::asm!("ta 2", options(nomem, nostack)) };
            quo
        }
        // MIPS: We decide to uniformly use the `break 7` instruction. Linux reports `SIGFPE` for it
        // (`linux/arch/mips/include/uapi/asm/break.h`). There is a `teq` trap that can be used, but
        // only on MIPS II and above. GCC and LLVM use these (e.g. `insertDivByZeroTrap` in
        // `llvm/lib/Target/Mips/MipsISelLowering.cpp`).
        any(
            target_arch = "mips",
            target_arch = "mips32r6",
            target_arch = "mips64",
            target_arch = "mips64r6"
        ) => {
            // SAFETY: `break 7` only traps
            unsafe { core::arch::asm!("break 7", options(nomem, nostack)) };
            quo
        }
        // Xtensa: libgcc's division functions "Use an illegal instruction to force an exception.
        // The subsequent "DIV0" string can be recognized by the exception handler to identify the
        // real cause of the exception" (`libgcc/config/xtensa/lib1funcs.S`), which Linux has a
        // special check for (`check_div0` in `arch/xtensa/kernel/traps.c`), raising `SIGFPE` with
        // `FPE_INTDIV`.
        target_arch = "xtensa" => {
            // SAFETY: `ill` only traps
            unsafe { core::arch::asm!("ill", ".ascii \"DIV0\"", options(noreturn, nomem, nostack)) }
        }
        // x86: the division instructions raise a #DE exception (Intel 64 and IA-32 Architectures
        // Software Developer's Manual, Volume 2, `DIV`), which Linux reports as `SIGFPE`
        // (`exc_divide_error` in `arch/x86/kernel/traps.c`) and Windows as
        // `STATUS_INTEGER_DIVIDE_BY_ZERO`. We follow libgcc division functions which "Divide
        // intentionally by zero" (`libgcc/libgcc2.c`).
        any(target_arch = "x86", target_arch = "x86_64") => {
            // SAFETY: only `eax` and `edx` can be modified
            unsafe {
                core::arch::asm!(
                    "xor eax, eax",
                    "div eax",
                    out("eax") _,
                    out("edx") _,
                    options(nomem, nostack),
                )
            };
            quo
        }
        // s390x: the division instructions raise a fixed-point divide exception (z/Architecture
        // Principles of Operation, `DIVIDE LOGICAL`), which Linux reports as `SIGFPE` with
        // `FPE_INTDIV` (`divide_exception` in `arch/s390/kernel/traps.c`). We follow libgcc
        // division functions again in dividing intentionally by zero.
        target_arch = "s390x" => {
            // SAFETY: only `r0`, `r1`, and `z` can be modified
            unsafe {
                core::arch::asm!(
                    // load 0 into a general purpose register
                    "lhi {z}, 0",
                    // divide (r0, r1) by {z}, with output written to (r0, r1) (r1 is implicit)
                    "dlr %r0, {z}",
                    z = out(reg) _,
                    out("r0") _,
                    out("r1") _,
                    options(nomem, nostack),
                )
            };
            quo
        }
        // m68k: the division instructions raise the zero divide exception (M68000 Family
        // Programmer's Reference Manual, `DIVU`), which Linux reports as `SIGFPE` with `FPE_INTDIV`
        // (`VEC_ZERODIV` in `arch/m68k/kernel/traps.c`).
        target_arch = "m68k" => {
            // SAFETY: only `d0` and `d1` can be modified
            unsafe {
                core::arch::asm!(
                    // load 0 into d1
                    "moveq #0, %d1",
                    // Divides by d1 because of Motorola ordering, this is in-place
                    "divu %d1, %d0",
                    out("d0") _,
                    out("d1") _,
                    options(nomem, nostack),
                )
            };
            quo
        }
        // C-SKY: the division instructions raise the division by zero exception (C-SKY ISA
        // Userguide), which Linux reports as `SIGFPE` with `FPE_INTDIV` (`do_trap_zdiv` in
        // `arch/csky/kernel/traps.c`).
        all(target_arch = "csky", target_feature = "hwdiv") => {
            // SAFETY: only `z` can be modified
            unsafe {
                core::arch::asm!(
                    // load 0 into a general purpose register
                    "movi32 {z}, 0",
                    "divu32 {z}, {z}, {z}",
                    z = out(reg) _,
                    options(nomem, nostack),
                )
            };
            quo
        }
        // Windows on AArch64: MSVC triggers `STATUS_INTEGER_DIVIDE_BY_ZERO` through `brk #0xf004`.
        // See https://devblogs.microsoft.com/oldnewthing/20220822-00/?p=107032 (yes this is only
        // officially documented in a blog post) and Wine's conforming behavior against 0xf004 at
        // `dlls/ntdll/unix/signal_arm64.c`
        all(
            any(target_arch = "aarch64", target_arch = "arm64ec"),
            target_os = "windows"
        ) => {
            // SAFETY: `brk #0xf004` only traps
            unsafe { core::arch::asm!("brk #0xf004", options(nomem, nostack)) };
            quo
        }
        // All other AArch64 targets: `UDIV` and `SDIV` write zero for a zero divisor (Arm
        // Architecture Reference Manual for A-profile architecture, `UDIV` and `SDIV`). There is
        // not a remainder instruction, but the standard computation `numerator - (0 * divisor)`
        // results in the right value for us.
        target_arch = "aarch64" => T::ZERO,
        // ARM EABI: "If an integer or long long division helper function is called upon to divide
        // by 0, it should return as quotient the value returned by a call to __aeabi_idiv0 or
        // __aeabi_ldiv0, respectively. A *divmod helper should return as remainder either 0 or the
        // original numerator. ... [The *div0 functions can return the value passed to them as a
        // parameter, or a fixed value, or raise a signal or exception] ... Out of line
        // implementations of the *div and *divmod functions call *div0 with the following parameter
        // values. [and it describes the saturating quotient]"
        // (https://github.com/ARM-software/abi-aa/blob/main/rtabi32/rtabi32.rst#division-by-zero).
        // Meaning that we must call the `*div0` functions with the saturating quotient, and that
        // our weak `*div0` symbols are allowed to be the identity function. compiler-rt
        // (`lib/builtins/arm/aeabi_div0.c`) and libgcc for bare metal (`L_dvmd_tls` in
        // `libgcc/config/arm/lib1funcs.S`) do this. libgcc for GNU/Linux (`L_dvmd_lnx`) instead
        // calls `raise(SIGFPE)`. We choose to not go with the SIGFPE option in this case, because
        // it needs libc, and programs can override the symbols if they want. There are no 128 bit
        // helpers in the RTABI, so the saturating quotient is used directly for those.
        all(
            target_arch = "arm",
            not(any(target_vendor = "apple", target_env = "msvc"))
        ) => {
            #[cfg(feature = "unmangled-names")]
            unsafe extern "aapcs" {
                fn __aeabi_idiv0(return_value: i32) -> i32;
                fn __aeabi_ldiv0(return_value: i64) -> i64;
            }
            #[cfg(not(feature = "unmangled-names"))]
            use crate::arm::{__aeabi_idiv0, __aeabi_ldiv0};

            // SAFETY: overrides must follow RTABI, and may return any value or raise a signal.
            // RTABI also allows throwing, but that is unsupported because this is not
            // `aapcs-unwind`.
            #[allow(unused_unsafe)]
            let quo = unsafe {
                match T::BITS {
                    32 => {
                        let quo = __aeabi_idiv0(<T as CastInto<i32>>::cast_lossy(quo));
                        <T as CastFrom<i32>>::cast_from_lossy(quo)
                    }
                    64 => {
                        let quo = __aeabi_ldiv0(<T as CastInto<i64>>::cast_lossy(quo));
                        <T as CastFrom<i64>>::cast_from_lossy(quo)
                    }
                    _ => quo,
                }
            };
            quo
        }
        // Windows on 32 bit ARM: LLVM triggers `STATUS_INTEGER_DIVIDE_BY_ZERO`. See
        // `LowerDIV_Windows`, `WIN__DBZCHK`, and `__brkdiv0` in
        // `llvm-project/llvm/lib/Target/ARM/`, `0xdef9` translates to `udf #249`.
        all(target_arch = "arm", target_env = "msvc") => {
            // SAFETY: `udf #249` only traps
            unsafe { core::arch::asm!("udf #249", options(nomem, nostack)) };
            quo
        }
        // Apple on 32 bit ARM: does not use RTABI.

        // PowerPC: does not trap and returns with an unspecified RT (Power ISA, Book I,
        // "Fixed-Point Arithmetic Instructions").

        // LoongArch: "When the divisor is 0, the result can be any value, but no exception will be
        // triggered" (LoongArch Reference Manual Volume 1). GCC and LLVM can add a `break 7` check,
        // which Linux reports as `SIGFPE`, but it is off by default except in GCC at `-O0` and
        // `-Og`
        // (https://gcc.gnu.org/onlinedocs/gcc/LoongArch-Options.html#index-mcheck-zero-division).

        // C-SKY without `hwdiv`: libgcc uses `trap 3`, but Linux uses that for reading the TLS
        // pointer (`csky_get_tls` in `arch/csky/kernel/entry.S`) and resumes without raising a
        // signal.

        // In these cases and by default, we return the saturating quotient.
        _ => quo,
    }
}

const USE_LZ: bool = {
    if cfg!(target_arch = "arm") {
        if cfg!(target_feature = "thumb-mode") {
            // ARM thumb targets have CLZ instructions if the instruction set of ARMv6T2 is
            // supported. This is needed to successfully differentiate between targets like
            // `thumbv8.base` and `thumbv8.main`.
            cfg!(target_feature = "v6t2")
        } else {
            // Regular ARM targets have CLZ instructions if the ARMv5TE instruction set is
            // supported. Technically, ARMv5T was the first to have CLZ, but the "v5t" target
            // feature does not seem to work.
            cfg!(target_feature = "v5te")
        }
    } else if cfg!(target_arch = "xtensa") {
        //  NSAU instruction
        cfg!(target_feature = "nsa")
    } else if cfg!(any(target_arch = "sparc", target_arch = "sparc64")) {
        // LZD or LZCNT on SPARC only exists for the VIS 3 extension and later.

        // TODO this is an LLVM code generation feature that may be added in the future
        //cfg!(target_feature = "vis3")
        false
    } else if cfg!(any(target_arch = "riscv32", target_arch = "riscv64")) {
        // The 'Zbb' Basic Bit-Manipulation extension on RISC-V
        // determines if a CLZ assembly instruction exists
        cfg!(target_feature = "zbb")
    } else if cfg!(any(
        target_arch = "loongarch32",
        target_arch = "loongarch64"
    )) {
        // The '32s' 32-bit standard feature on LoongArch
        // determines if a CLZ assembly instruction exists
        cfg!(target_feature = "32s")
    } else if cfg!(any(
        target_arch = "avr",
        target_arch = "msp430",
        // LLVM does not use the 68020+ `BFFFO`
        target_arch = "m68k",
    )) {
        false
    } else {
        // The MIPS and eBPF cases are too weird to configure around if you
        // look into the details

        // Assume the ideal case by default.
        true
    }
};

impl_normalization_shift!(
    #[allow(dead_code)]
    u32_normalization_shift,
    USE_LZ,
    u32,
);
impl_normalization_shift!(
    #[allow(dead_code)]
    u64_normalization_shift,
    USE_LZ,
    u64,
);

/// Divides `duo` by `div` and returns a tuple of the quotient and the remainder.
///
/// # Safety
///
/// Must not be called with `div == 0`
#[inline]
#[allow(dead_code)]
unsafe fn u32_by_u32_div_rem(duo: u32, div: u32) -> (u32, u32) {
    // avoid bringing in panic dependencies
    unsafe {
        (
            core::intrinsics::unchecked_div(duo, div),
            core::intrinsics::unchecked_rem(duo, div),
        )
    }
}

/// Divides `duo` by `div` and returns a tuple of the quotient and the remainder.
///
/// # Safety
///
/// Must not be called with `div == 0`
#[inline]
unsafe fn u64_by_u64_div_rem(duo: u64, div: u64) -> (u64, u64) {
    // avoid bringing in panic dependencies
    unsafe {
        (
            core::intrinsics::unchecked_div(duo, div),
            core::intrinsics::unchecked_rem(duo, div),
        )
    }
}

// u128
core::cfg_select! {
    // use `asymmetric` instead of `trifecta` on x86_64
    all(feature = "arch", target_arch = "x86_64") => {
        /// Divides `duo` by `div` and returns a tuple of the quotient and the remainder.
        ///
        /// # Safety
        ///
        /// If the quotient does not fit in a `u64`, a floating point exception occurs.
        /// If `div == 0`, then a division by zero exception occurs.
        #[inline]
        unsafe fn u128_by_u64_div_rem(duo: u128, div: u64) -> (u64, u64) {
            let duo_lo = duo as u64;
            let duo_hi = (duo >> 64) as u64;
            let quo: u64;
            let rem: u64;
            unsafe {
                // divides the combined registers rdx:rax (`duo` is split into two 64 bit parts to
                // do this) by `div`. The quotient is stored in rax and the remainder in rdx.
                core::arch::asm!(
                    "div {0}",
                    in(reg) div,
                    inlateout("rax") duo_lo => quo,
                    inlateout("rdx") duo_hi => rem,
                    options(pure, nomem, nostack),
                );
            }
            (quo, rem)
        }

        impl_asymmetric!(
            u128_div_rem,
            zero_div_fn,
            u64_by_u64_div_rem,
            u128_by_u64_div_rem,
            u32,
            u64,
            u128,
        );
    }
    // `u128_divide_sparc` is specially configured
    any(target_arch = "sparc", target_arch = "sparc64") => {}
    // These have very little program memory, and variable shifts are expensive
    any(target_arch = "avr", target_arch = "msp430") => {
        impl_single_shift_binary_long!(
            u128_div_rem,
            zero_div_fn,
            slice_single_shift_binary_long,
            u128,
        );
    }
    // Whether `trifecta` or `delegate` is faster for 128 bit division depends on the speed at which
    // a microarchitecture can multiply and divide. We decide to be optimistic and assume `trifecta`
    // is faster if the target pointer width is at least 64. Note that this implementation is
    // additionally included on WebAssembly despite the typical pointer width there being 32
    // because it's typically run on a 64-bit machine that has access to faster 64-bit operations.
    any(
        not(any(target_pointer_width = "16", target_pointer_width = "32")),
        target_family = "wasm"
    ) => {
        impl_trifecta!(
            u128_div_rem,
            zero_div_fn,
            u64_by_u64_div_rem,
            u32,
            u64,
            u128,
        );
    }
    // If the pointer width less than 64 and this isn't wasm, then the target
    // architecture almost certainly does not have the fast 64 to 128 bit widening
    // multiplication needed for `trifecta` to be faster.
    _ => {
        impl_delegate!(
            u128_div_rem,
            zero_div_fn,
            u64_normalization_shift,
            u64_by_u64_div_rem,
            u32,
            u64,
            u128,
            i128,
        );
    }
}

// u64
core::cfg_select! {
    // use `asymmetric` instead of `delegate` on x86
    all(feature = "arch", target_arch = "x86") => {
        /// Divides `duo` by `div` and returns a tuple of the quotient and the remainder.
        ///
        /// # Safety
        ///
        /// If the quotient does not fit in a `u32`, a floating point exception occurs.
        /// If `div == 0`, then a division by zero exception occurs.
        #[inline]
        unsafe fn u64_by_u32_div_rem(duo: u64, div: u32) -> (u32, u32) {
            let duo_lo = duo as u32;
            let duo_hi = (duo >> 32) as u32;
            let quo: u32;
            let rem: u32;
            unsafe {
                // divides the combined registers edx:eax (`duo` is split into two 32 bit parts to
                // do this) by `div`. The quotient is stored in eax and the remainder in edx.
                core::arch::asm!(
                    "div {0}",
                    in(reg) div,
                    inlateout("eax") duo_lo => quo,
                    inlateout("edx") duo_hi => rem,
                    options(pure, nomem, nostack),
                );
            }
            (quo, rem)
        }

        impl_asymmetric!(
            u64_div_rem,
            zero_div_fn,
            u32_by_u32_div_rem,
            u64_by_u32_div_rem,
            u16,
            u32,
            u64,
        );
    }
    any(target_arch = "avr", target_arch = "msp430") => {
        impl_single_shift_binary_long!(
            u64_div_rem,
            zero_div_fn,
            slice_single_shift_binary_long,
            u64,
        );
    }
    // if there isn't a 64 bit division instruction on a 64 bit architecture, use full binary long
    // division
    target_pointer_width = "64" => {
        impl_binary_long!(u64_div_rem, zero_div_fn, u64_normalization_shift, u64, i64,);
    }
    // the division size is larger than the register size and `trifecta` is rarely or never faster
    // on smaller architectures
    _ => {
        impl_delegate!(
            u64_div_rem,
            zero_div_fn,
            u32_normalization_shift,
            u32_by_u32_div_rem,
            u16,
            u32,
            u64,
            i64,
        );
    }
}

// u32
core::cfg_select! {
    any(target_arch = "avr", target_arch = "msp430") => {
        impl_single_shift_binary_long!(
            u32_div_rem,
            zero_div_fn,
            slice_single_shift_binary_long,
            u32,
        );
    }
    // TODO optimize m68k when https://github.com/llvm/llvm-project/issues/253834 and
    // https://github.com/llvm/llvm-project/issues/224385 is fixed, also
    // need normalization shift option for `impl_asymmetric` because 68010 doesn't have CLZ.

    // When we don't have a division instruction at this size, `delegate` would only be beneficial
    // to cycle count, but the function call overhead on restricted targets is such that it
    // significantly harms common small inputs and instruction count
    _ => {
        impl_binary_long!(
            #[allow(dead_code)]
            u32_div_rem,
            zero_div_fn,
            u32_normalization_shift,
            u32,
            i32,
        );
    }
}
