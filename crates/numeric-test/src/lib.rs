//! Helper routines for testing numeric libraries.
//!
//! <div class="warning">
//!
//! This crate relies on `libm` internals so may be breakage-prone.
//!
//! </div>

#![cfg_attr(
    all(feature = "unstable-float", test),
    feature(cfg_target_has_reliable_f16_f128)
)]
#![cfg_attr(all(feature = "unstable-float", test), feature(f16))]
#![cfg_attr(all(feature = "unstable-float", test), allow(internal_features))]
#![cfg_attr(all(feature = "unstable-float", test), allow(unused_features))]

mod f8_impl;
pub mod pattern;
pub mod random;

pub use f8_impl::f8;
