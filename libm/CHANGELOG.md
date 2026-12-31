# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to
[Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.17](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.16...libm-v0.2.17) - 2026-12-29

### Other

- preserve product sticky bit in generic fma
- Add log2p1 from CORE-MATH
- Fix new Clippy lints
- Add a size hint for `bitwise_subsets`
- Move CORE-MATH helpers like `fast_two_sum` to the `Float` trait
- Enable math rendering via KaTeX and start using it
- Use `jsonl` rather than printing via debug format
- Use the VEX encoded square roots when AVX is enabled
- update the musl URL in LICENSE.txt
- Merge ref 'a8e6cff86016' from rust-lang/rust
- Stabilize `float_bits_const`
- Use `roundevenf128` directly in a skipped test
- Merge ref '859220648ede' from rust-lang/rust
- Make `fma` and `fmuladd` generic
- Make rounding intrinsics generic
- Add exp2m1f16
- Revert "Avoid inlining `floor` into `rem_pio2`"
- Add exp2m1 from CORE-math
- Skip runtime fma detection when enabled at compile time
- Fix `i_to_f` test
- Merge ref '5d8937173e7c' from rust-lang/rust
- Mark `CastInto` methods `#[inline]`
- Skip fdim bitwise NAN tests
- Avoid `debug_assert_eq!` if `feature = "compiler-builtins"`
- Fix thumb_1 cfg to include all "thumb but not thumbv2" targets.
- Add a disabled assertion for thumb mode config
- Rename `thumb_1` to `thumb1_only`
- Make `assert_biteq` usable outside of `libm`
- Add a quieted signaling NaN constant
- support hardware sqrtf/sqrt on Arm32 and Thumb targets
- Remove an MSRV hack that is no longer needed
- implement `Complex` mul and div
- Add comments about why miri is configured out
- Expose `hypotf64` in `relaxed`
- Rename the `approx` module to `relaxed`
- generator for varying specific bits
- Clean up lints
- Rename the `cfg_select` polyfill to `cfg_select_nofmt`
- Don't export `cfg_select`
- update comment for using workspace-inherited dependency
- test Miri on libm
- do not use arch-specific implementations with Miri
- Update the license comment for fma / fma_wide
- Rename `HFloat` and `DFloat` to `NarrowFloat` and `WideFloat`
- add tests for fdim*
- Add LoongArch implementations of fma, rint, and sqrt
- replace `cfg_if` with `cfg_select`
- Enable `unstable-float` for docs.rs builds
- Add `fmaf16`
- Clean up unit test cases and add a few more
- Update vendored cfg-if to upstream for `true` and `false` support
- Fix printing bitwise float reprs in error printing
- Always print a leading `+` sign and the NaN payload
- Eliminate parser hacks needed for the previous MSRV
- Add tests against `rug` for `i256`
- Add basic tests for u256::shl
- Use a single configure file for all libraries
- Use an assembly implementation on i586
- Deprecate `feature = "force-soft-float"`
- Print build config if LIBM_BUILD_VERBOSE is set
- Change the `mangled-names` feature to `unmangled-names`
- Add an `approx` module
- Add cr_hypot from CORE-math
- Move the existing implementation to the `approx` module
- Also test the non-generic function for rounding ops
- Use the shorthand `cfg(x86_no_sse2)` in more places
- Replace `cfg(x86_no_sse)` with `cfg(x86_no_sse2)`
- Make unit test setup consistent across rounding functions
- Add status output support to `rint_status`
- Use the libm `Float` trait
- Clean up an unused type parameter
- Move tests out of `generic` to the consuming module
- Reorder functions in `arch/` from smallest to largest type
- Split files in `arch/`
- Prepare to split files in `arch/`
- Consolidate `Hexf`, `Hexi`, and the `Hex` trait
- Cover compiler-builtins float comparison in libm-test 
- Remove `hexu` in favor of formatting traits on `u256`
- fix test for overflow in u256::shr
- Add tests for signaling NaNs and update documentation
- Print sNaN or qNaN for hex floats
- Add different NaN types to the `Float` trait
- Add `Hexi` for printing integers in hex
- Allow a clippy lint that appears in recent versions
- Replace `div!` with `unchecked_div_*`
- Replace `core::intrinsics::{cold_path, likely}`
- Reenable sincosf tests on ppc64
- Reenable should_panic tests on ppc64le
- Upgrade all dependencies to the latest incompatible versions
- Add an optimization for `trunc`
- Add an optimization for `floor`
- Fix `_status` status outputs on null-mantissa inputs
- Improve debug output for `Status`
- Add `frexpf16`
- Switch to a non-recursive algorithm for subnormals
- Print `Hexf<i32>` with `0x` and zero padding
- Add `frexpf128`, `ilogbf16`, and `ilogbf128`
- Convert `frexp` and `ilogb` to a generic implementations
- Perform some simplifications possible with the MSRV bump
- Bump the libm MSRV to 1.67
- Sort Cargo.toml `[features]` table after `[dependencies]`
- Switch to workspace dependencies
- Fix acoshf and acosh for negative inputs
- Allow unstable_name_collisions
- Merge ref '44e34e1ac6d7' from rust-lang/rust
- Remove the no-f16-f128 feature
- Rollup merge of #150803 - update-builtins, r=tgross35

## [0.2.16](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.15...libm-v0.2.16) - 2025-12-07

### Fixed

- Fix an incorrect result for `fminimum` and `fmaximum` with the input (-0, NaN)
- Fix a typo in `libm::Libm::roundeven`
- Fix the `expm1f` overflow threshold
- Change `CmpResult` to use a pointer-sized return type
- Compare against `CARGO_CFG_TARGET_FAMILY` in a multi-valued fashion
- Implement `exp` and its variants for i586 with inline assembly
- Implement `floor` and `ceil` in assembly on `i586`

### Other

- Significantly optimize `fmod` worst case performance ([#1002](https://github.com/rust-lang/compiler-builtins/pull/1002))

## [0.2.15](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.14...libm-v0.2.15) - 2025-05-06

### Other

- Require `target_has_atomic = "ptr"` for runtime feature detection

## [0.2.14](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.13...libm-v0.2.14) - 2025-05-03

### Other

- Use runtime feature detection for fma routines on x86

## [0.2.13](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.12...libm-v0.2.13) - 2025-04-21

### Fixed

- Switch back to workspace resolver v2 to unbreak builds without the 2024 edition

## [0.2.12](https://github.com/rust-lang/compiler-builtins/compare/libm-v0.2.11...libm-v0.2.12) - 2025-04-21

- Mark generic functions `#[inline]`
- Combine the source files for `fmod`
- Ensure all public functions are marked `no_panic`
- Add assembly version of simple operations on aarch64
- Add `roundeven{,f,f16,f128}`
- Add `fminimum`, `fmaximum`, `fminimum_num`, and `fmaximum_num`
- Eliminate the use of `force_eval!` in `ceil`, `floor`, and `trunc`
- Port the CORE-MATH version of `cbrt`
- Add `fmaf128`
- fma: Ensure zero has the correct sign
- Add `scalbnf16`, `scalbnf128`, `ldexpf16`, and `ldexpf128`
- Specify license as just MIT
- Add `fmodf128`
- Add `fmodf16` using the generic implementation
- Add `fminf16`, `fmaxf16`, `fminf128`, and `fmaxf128`
- Add `roundf16` and `roundf128`
- Add `rintf16` and `rintf128`
- Add `floorf16` and `floorf128`
- Add `ceilf16` and `ceilf128`
- Add `sqrtf16` and `sqrtf128`
- Simplify and optimize `fdim` ([#442](https://github.com/rust-lang/libm/pull/442))
- Add `fdimf16` and `fdimf128`
- Add `truncf16` and `truncf128`
- Add `fabsf16`, `fabsf128`, `copysignf16`, and `copysignf128`
- Move some numeric trait logic to default implementations
- Add some more basic docstrings ([#352](https://github.com/rust-lang/libm/pull/352))
- Add support for loongarch64-unknown-linux-gnu
- Add an "arch" Cargo feature that is on by default
- Rename the `special_case` module to `precision` and move default ULP
- Move the existing "unstable" feature to "unstable-intrinsics"

There are a number of things that changed internally, see the git log for a full
list of changes.

## [0.2.11](https://github.com/rust-lang/libm/compare/libm-v0.2.10...libm-v0.2.11) - 2024-10-28

### Fixed

- fix type of constants in ported sincosf ([#331](https://github.com/rust-lang/libm/pull/331))

### Other

- Disable a unit test that is failing on i586
- Add a procedural macro for expanding all function signatures
- Introduce `musl-math-sys` for bindings to musl math symbols
- Add basic docstrings to some functions ([#337](https://github.com/rust-lang/libm/pull/337))

## [0.2.10](https://github.com/rust-lang/libm/compare/libm-v0.2.9...libm-v0.2.10) - 2024-10-28

### Other

- Set the MSRV to 1.63 and test this in CI

## [0.2.9](https://github.com/rust-lang/libm/compare/libm-v0.2.8...libm-v0.2.9) - 2024-10-26

### Fixed

- Update exponent calculations in nextafter to match musl

### Changed

- Update licensing to MIT AND (MIT OR Apache-2.0), as this is derivative from
  MIT-licensed musl.
- Set edition to 2021 for all crates
- Upgrade all dependencies

### Other

- Don't deny warnings in lib.rs
- Rename the `musl-bitwise-tests` feature to `test-musl-serialized`
- Rename the `musl-reference-tests` feature to `musl-bitwise-tests`
- Move `musl-reference-tests` to a new `libm-test` crate
- Add a `force-soft-floats` feature to prevent using any intrinsics or
  arch-specific code
- Deny warnings in CI
- Fix `clippy::deprecated_cfg_attr` on compiler_builtins
- Corrected English typos
- Remove unneeded `extern core` in `tgamma`
- Allow internal_features lint when building with "unstable"

## [v0.2.1] - 2019-11-22

### Fixed

- sincosf

## [v0.2.0] - 2019-10-18

### Added

- Benchmarks
- signum
- remainder
- remainderf
- nextafter
- nextafterf

### Fixed

- Rounding to negative zero
- Overflows in rem_pio2 and remquo
- Overflows in fma
- sincosf

### Removed

- F32Ext and F64Ext traits

## [v0.1.4] - 2019-06-12

### Fixed

- Restored compatibility with Rust 1.31.0

## [v0.1.3] - 2019-05-14

### Added

- minf
- fmin
- fmaxf
- fmax

## [v0.1.2] - 2018-07-18

### Added

- acosf
- asin
- asinf
- atan
- atan2
- atan2f
- atanf
- cos
- cosf
- cosh
- coshf
- exp2
- expm1
- expm1f
- expo2
- fmaf
- pow
- sin
- sinf
- sinh
- sinhf
- tan
- tanf
- tanh
- tanhf

## [v0.1.1] - 2018-07-14

### Added

- acos
- acosf
- asin
- asinf
- atanf
- cbrt
- cbrtf
- ceil
- ceilf
- cosf
- exp
- exp2
- exp2f
- expm1
- expm1f
- fdim
- fdimf
- floorf
- fma
- fmod
- log
- log2
- log10
- log10f
- log1p
- log1pf
- log2f
- roundf
- sinf
- tanf

## v0.1.0 - 2018-07-13

- Initial release

[Unreleased]: https://github.com/japaric/libm/compare/v0.2.1...HEAD
[v0.2.1]: https://github.com/japaric/libm/compare/0.2.0...v0.2.1
[v0.2.0]: https://github.com/japaric/libm/compare/0.1.4...v0.2.0
[v0.1.4]: https://github.com/japaric/libm/compare/0.1.3...v0.1.4
[v0.1.3]: https://github.com/japaric/libm/compare/v0.1.2...0.1.3
[v0.1.2]: https://github.com/japaric/libm/compare/v0.1.1...v0.1.2
[v0.1.1]: https://github.com/japaric/libm/compare/v0.1.0...v0.1.1
