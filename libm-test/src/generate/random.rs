use std::fmt;
use std::hash::Hash;
use std::ops::{Deref, DerefMut, RangeInclusive};

use libm::support::{Float, Int};
use numeric_test::random::{Seed, rand};
use rand::distr::StandardUniform;
use rand::distr::uniform::SampleUniform;
use rand::prelude::Distribution;
use rand::rngs::ChaCha8Rng;
use rand::{RngExt, SeedableRng};

use crate::CheckCtx;
use crate::generate::{KnownSize, product2, product3};
use crate::num::full_range;
use crate::run_cfg::{arg_max_iterations, int_range};

pub(crate) const SEED_ENV: &str = "LIBM_SEED";

pub(crate) fn seed() -> (Seed, &'static str) {
    numeric_test::random::seed_from_env(SEED_ENV)
}

pub fn default_det_rng() -> ChaCha8Rng {
    numeric_test::random::default_det_rng(seed().0)
}

pub fn unique_det_rng(key: impl Hash + fmt::Debug) -> ChaCha8Rng {
    numeric_test::random::unique_det_rng(seed().0, key)
}

/// Generate a sequence of random values of this type.
pub trait RandomInput: Sized {
    fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self> + Send, u64);
}

/// Version of chacha8rng that allows cloning.
#[derive(Debug)]
struct ChaCha8Clone(ChaCha8Rng);

impl Deref for ChaCha8Clone {
    type Target = ChaCha8Rng;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for ChaCha8Clone {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Clone for ChaCha8Clone {
    fn clone(&self) -> Self {
        let mut ret = ChaCha8Rng::from_seed(self.0.get_seed());
        ret.set_stream(self.0.get_stream());
        ret.set_word_pos(self.0.get_word_pos());
        Self(ret)
    }
}

/// Generate a sequence of deterministically random floats.
fn random_floats<F: Float>(
    ctx: &CheckCtx,
    argnum: usize,
    count: u64,
) -> impl Iterator<Item = F> + Clone
where
    StandardUniform: Distribution<F::Int>,
{
    let mut rng = ChaCha8Clone(unique_det_rng((ctx.fn_ident, argnum)));

    // Generate integers to get a full range of bitpatterns (including NaNs), then convert back
    // to the float type.
    (0..count).map(move |_| F::from_bits(rng.random::<F::Int>()))
}

/// Generate a sequence of deterministically random `i32`s within a specified range.
fn random_ints<I>(
    ctx: &CheckCtx,
    argnum: usize,
    count: u64,
    range: RangeInclusive<I>,
) -> impl Iterator<Item = I> + Clone
where
    I: Int + SampleUniform,
{
    let mut rng = ChaCha8Clone(unique_det_rng((ctx.fn_ident, argnum)));
    (0..count).map(move |_| rng.random_range::<I, _>(range.clone()))
}

macro_rules! impl_random_input {
    ($fty:ty) => {
        impl RandomInput for ($fty,) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count = arg_max_iterations(ctx, 0);
                let iter = random_floats(ctx, 0, count).map(|f: $fty| (f,));
                (iter, count)
            }
        }

        impl RandomInput for ($fty, $fty) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let iter0 = random_floats(ctx, 0, count0);
                let iter1 = random_floats(ctx, 1, count1);
                let iter = product2(iter0, iter1);
                let count = count0.strict_mul(count1);
                (iter, count)
            }
        }

        impl RandomInput for ($fty, $fty, $fty) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let count2 = arg_max_iterations(ctx, 2);
                let iter0 = random_floats(ctx, 0, count0);
                let iter1 = random_floats(ctx, 1, count1);
                let iter2 = random_floats(ctx, 2, count2);
                let iter = product3(iter0, iter1, iter2);
                let count = count0.strict_mul(count1).strict_mul(count2);
                (iter, count)
            }
        }

        impl RandomInput for (i32, $fty) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let range0 = int_range::<i32>(ctx, 0).unwrap_or(full_range());
                let iter0 = random_ints(ctx, 0, count0, range0);
                let iter1 = random_floats(ctx, 1, count1);
                let iter = product2(iter0, iter1);
                let count = count0.strict_mul(count1);
                (iter, count)
            }
        }

        impl RandomInput for ($fty, i32) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let range1 = int_range::<i32>(ctx, 1).unwrap_or(full_range());
                let iter0 = random_floats(ctx, 0, count0);
                let iter1 = random_ints(ctx, 1, count1, range1.clone());
                let iter = product2(iter0, iter1);
                let count = count0.strict_mul(count1);
                (iter, count)
            }
        }
    };
}

#[cfg(f16_enabled)]
impl_random_input!(f16);
impl_random_input!(f32);
impl_random_input!(f64);
#[cfg(f128_enabled)]
impl_random_input!(f128);

macro_rules! impl_random_input_int {
    (@skip_u32 $ity:ty) => {
        impl RandomInput for ($ity,) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count = arg_max_iterations(ctx, 0);
                let range = int_range::<$ity>(ctx, 0).unwrap_or(full_range());
                let iter = random_ints(ctx, 0, count, range).map(|f: $ity| (f,));
                (iter, count)
            }
        }

        impl RandomInput for ($ity, $ity) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let range0 = int_range::<$ity>(ctx, 0).unwrap_or(full_range());
                let range1 = int_range::<$ity>(ctx, 1).unwrap_or(full_range());
                let iter0 = random_ints(ctx, 0, count0, range0);
                let iter1 = random_ints(ctx, 1, count1, range1.clone());
                let iter = product2(iter0, iter1);
                (iter, count0 * count1)
            }
        }
    };
    ($ity:ty) => {
        impl_random_input_int!(@skip_u32 $ity);

        impl RandomInput for ($ity, u32) {
            fn get_cases(ctx: &CheckCtx) -> (impl Iterator<Item = Self>, u64) {
                let count0 = arg_max_iterations(ctx, 0);
                let count1 = arg_max_iterations(ctx, 1);
                let range0 = int_range::<$ity>(ctx, 0).unwrap_or(full_range());
                let range1 = int_range::<u32>(ctx, 1).unwrap_or(full_range());
                let iter0 = random_ints(ctx, 0, count0, range0);
                let iter1 = random_ints(ctx, 1, count1, range1.clone());
                let iter = product2(iter0, iter1);
                (iter, count0 * count1)
            }
        }
    };
}

impl_random_input_int!(i32);
impl_random_input_int!(i64);
impl_random_input_int!(i128);
impl_random_input_int!(@skip_u32 u32);
impl_random_input_int!(u64);
impl_random_input_int!(u128);

/// Create a test case iterator.
pub fn get_test_cases<RustArgs: RandomInput>(
    ctx: &CheckCtx,
) -> (
    impl Iterator<Item = RustArgs> + Send + use<'_, RustArgs>,
    u64,
) {
    let (iter, count) = RustArgs::get_cases(ctx);

    // Wrap in `KnownSize` so we get an assertion if the cuunt is wrong.
    (KnownSize::new(iter, count), count)
}
