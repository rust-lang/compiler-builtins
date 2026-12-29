//! Tools for working with deterministic randomness.
//!
//! The idea is that there is a single seed that serves as a root, typically generated randomly but
//! can also be specified via environment variable. This is used to seed pseudorandom number
//! generators that produce statistically varied but deterministic and reproducible outputs. See
//! [`seed_from_env`] for seed creation.
//!
//! This seed is then used to construct deterministic RNGs, such as with [`unique_det_rng`]. The
//! RNG can be used to produce a sequence of numbers that appear stochastic but are deterministic,
//! and can be reproduced when run with the same seed.
//!
//! The result is that each test invocation gets a different set of random inputs (due to the
//! generated root seed), so total input coverage increases over time. If a failure ever appears,
//! it can be reproduced by passing the same seed via environment variable.

use std::hash::{BuildHasher, Hash, RandomState};
use std::sync::{Mutex, OnceLock};
use std::{env, fmt};

use nohash_hasher::IntSet;
pub use rand;
use rand::SeedableRng;
use rand_seeder::Seeder;

/// The type of seed needed to work with this module.
pub type Seed = [u8; 32];
pub use rand::rngs::ChaCha8Rng;

/// Get a seed from environment or create one randomly, for seeding a deterministic RNG. Returns
/// the seed as a byte away and its printable hex representation.
///
/// **YOU PROBABLY WANT TO LOG THE SEED SOMEWHERE!** If you have it logged, the seed can be passed
/// via environment variable to run again with the exact same inputs. This can be helpful for
/// locating failures.
///
// Standalone because it uses `env::set_var`
/// ```standalone_crate
/// use std::sync::Once;
///
/// use numeric_test::random::Seed;
/// use numeric_test::random::seed_from_env;
///
/// const SEED_ENV: &str = "DEMO_TEST_SEED1";
/// # unsafe {
/// #     std::env::set_var(
/// #         SEED_ENV,
/// #         "bf5aac75e5c751b1370ba24d62b1582331310eaac4b48c9b9c31387944c7087b",
/// #     );
/// # }
///
/// /// Wrapper function to avoid repeating seed setup.
/// fn seed() -> (Seed, &'static str) {
///     static LOG_SEED: Once = Once::new();
///     let (seed, seed_str) = seed_from_env(SEED_ENV);
///     LOG_SEED.call_once(|| eprintln!("test seed: {SEED_ENV}={seed_str}"));
///     (seed, seed_str)
/// }
///
/// let (_seed, seed_str) = seed();
/// assert_eq!(
///     seed_str,
///     "bf5aac75e5c751b1370ba24d62b1582331310eaac4b48c9b9c31387944c7087b",
/// );
/// ```
pub fn seed_from_env(env: &str) -> (Seed, &'static str) {
    static SEED: OnceLock<([u8; 32], Box<str>)> = OnceLock::new();
    let (seed, seed_str) = SEED.get_or_init(|| {
        let seed = match env::var(env) {
            Ok(s) => {
                seed_from_str(&s).unwrap_or_else(|| panic!("{env} must be 32 bytes, hex encoded"))
            }
            Err(_) => {
                let mut seed = [0u8; 32];
                rand::fill(&mut seed);
                seed
            }
        };

        let lo = u128::from_le_bytes(seed[..16].try_into().unwrap());
        let hi = u128::from_le_bytes(seed[16..].try_into().unwrap());
        let encoded = format!("{hi:032x}{lo:032x}").into_boxed_str();
        (seed, encoded)
    });
    (*seed, seed_str)
}

/// RNG that mixes a key into the seed to construct a deterministic generator.
///
/// The sequence produced by the returned RNG will be unique to the seed+key combination.
///
/// # Panics
///
/// To prevent accidental RNG reuse, this panics if called more than once with the same key.
///
// Standalone because it uses `env::set_var`
/// ```standalone_crate
/// use numeric_test::random::ChaCha8Rng;
/// use numeric_test::random::Seed;
/// use numeric_test::random::rand;
/// use rand::RngExt;
///
/// const SEED_ENV: &str = "DEMO_TEST_SEED2";
/// # unsafe {
/// #     std::env::set_var(
/// #         SEED_ENV,
/// #         "0000000000000000000000000000000000000000000000000000000000000000",
/// #     );
/// # }
///
/// /// Wrapper function to avoid repeating seed setup.
/// fn unique_det_rng(key: &'static str) -> ChaCha8Rng {
///     let (seed, _seed_str) = numeric_test::random::seed_from_env(SEED_ENV);
///     numeric_test::random::unique_det_rng(seed, key)
/// }
///
/// let mut rng1 = unique_det_rng("test distinct 1");
/// let mut rng2 = unique_det_rng("test distinct 2");
/// let v1 = (0..32).map(|_| rng1.random::<u32>()).collect::<Vec<_>>();
/// let v2 = (0..32).map(|_| rng2.random::<u32>()).collect::<Vec<_>>();
/// // technically not impossible to fail but that would be rather unlucky
/// assert_ne!(v1, v2);
/// ```
///
/// ```should_panic
/// use numeric_test::random::Seed;
/// use numeric_test::random::unique_det_rng;
///
/// let _ = unique_det_rng(Seed::default(), "not unique!");
/// let _ = unique_det_rng(Seed::default(), "not unique!");
/// ```
pub fn unique_det_rng<K>(seed: Seed, key: K) -> ChaCha8Rng
where
    K: Hash + fmt::Debug,
{
    /* Hash anything and store the hashes in an `IntSet`, which is just a `HashSet` that skips
     * the hashing. This lets us check uniqueness without needing a single concrete `K` or needing
     * tricks with `Any`.
     *
     * Collisions are possible but should be very unlikely (< ~100 uses), and we fail safe with a
     * panic.
     */

    static USED: OnceLock<(Mutex<IntSet<u64>>, RandomState)> = OnceLock::new();

    let (set_mtx, hasher) =
        USED.get_or_init(|| (Mutex::new(IntSet::default()), RandomState::new()));
    let hash = hasher.hash_one(&key);
    let new = set_mtx.lock().unwrap().insert(hash);
    assert!(new, "key {key:?} has been repeated");

    let seed = Seeder::from((seed, &key)).make_seed();
    ChaCha8Rng::from_seed(seed)
}

/// Deterministic RNG starting with the provided seed. See also [`unique_det_rng`].
///
// Standalone because it uses `env::set_var`
/// ```standalone_crate
/// use numeric_test::random::Seed;
/// use numeric_test::random::ChaCha8Rng;
/// use numeric_test::random::rand;
/// use rand::RngExt;
///
/// const SEED_ENV: &str = "DEMO_TEST_SEED3";
/// # unsafe {
/// #     std::env::set_var(
/// #         SEED_ENV,
/// #         "0000000000000000000000000000000000000000000000000000000000000000",
/// #     );
/// # }
///
/// /// Wrapper function to avoid repeating seed setup.
/// fn default_det_rng() -> ChaCha8Rng {
///     let (seed, _seed_str) = numeric_test::random::seed_from_env(SEED_ENV);
///     numeric_test::random::default_det_rng(seed)
/// }
///
/// let mut rng1 = default_det_rng();
/// let mut rng2 = default_det_rng();
/// let v1 = (0..32).map(|_| rng1.random::<u32>()).collect::<Vec<_>>();
/// let v2 = (0..32).map(|_| rng2.random::<u32>()).collect::<Vec<_>>();
/// assert_eq!(v1, v2);
/// ```
///
/// <div class="warning">
///
/// This has a footgun when working with multi-input functions. [`unique_det_rng`] does not, so
/// should be preferred in most cases.
///
/// </div>
///
/// Because every RNG produced by this function has the same seed and initial state, using multiple
/// generators created by this function to test the same function can hide bugs:
///
/// ```
/// use numeric_test::random::Seed;
/// use numeric_test::random::rand;
/// use rand::RngExt;
///
/// /// Return a * b.
/// fn multiply(a: u16, b: u16) -> u32 {
///     u32::from(a).pow(2) // incorrect
/// }
///
/// let mut x_rng = numeric_test::random::default_det_rng(Seed::default());
/// let mut y_rng = numeric_test::random::default_det_rng(Seed::default());
///
/// for _ in 0..2048 {
///     let x: u16 = x_rng.random();
///     let y: u16 = y_rng.random();
///     // Looks fine, but x_rng and y_rng are in lockstep so we're only testing squares!
///     assert_eq!(multiply(x, y), u32::from(x) * u32::from(y));
/// }
///
/// println!("our multiplication algorithm passed!");
/// ```
///
/// To avoid this, either use [`unique_det_rng`] or use a single RNG for all inputs.
///
/// ```should_panic
/// use numeric_test::random::Seed;
/// use numeric_test::random::rand;
/// use rand::RngExt;
///
/// /// Return a * b.
/// fn multiply(a: u16, b: u16) -> u32 {
///     u32::from(a).pow(2) // obviously not multiplication
/// }
///
/// let mut x_rng = numeric_test::random::unique_det_rng(Seed::default(), "test-mul-x");
/// let mut y_rng = numeric_test::random::unique_det_rng(Seed::default(), "test-mul-y");
///
/// for _ in 0..2048 {
///     let x: u16 = x_rng.random();
///     let y: u16 = y_rng.random();
///     // Should panic at some point since we're now checking reasonable inputs
///     assert_eq!(multiply(x, y), u32::from(x) * u32::from(y));
/// }
/// ```
pub fn default_det_rng(seed: Seed) -> ChaCha8Rng {
    ChaCha8Rng::from_seed(seed)
}

fn seed_from_str(s: &str) -> Option<[u8; 32]> {
    let hi = s.get(..32)?;
    let hi = u128::from_str_radix(hi, 16).ok()?;
    let lo = s.get(32..)?;
    let lo = u128::from_str_radix(lo, 16).ok()?;

    let mut out = [0u8; 32];
    out[..16].copy_from_slice(&lo.to_le_bytes());
    out[16..].copy_from_slice(&hi.to_le_bytes());

    Some(out)
}
