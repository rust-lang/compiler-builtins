//! Pattern generation algorithms.

use std::ops::RangeInclusive;

use libm::support::{Float, Int, MinInt};

/// Iterate all the bitwise subsets of the given mask.
///
/// Produces the same sequence as `(0..=uN::MAX).filter(|x| x & !mask == 0)`,
/// but each item is generated in O(1) time. Returns the iterator and an exact
/// count of total iterations.
///
/// # Panics
///
/// Panics if the mask has all bits set, or if the mask has $\ge 64$ bits set.
///
/// # Example
///
/// ```
/// use numeric_test::pattern::iter_bitmask;
///
/// assert_eq!(
///     iter_bitmask(0b1001_u8).0.collect::<Vec<_>>(),
///     [0b0000, 0b0001, 0b1000, 0b1001],
/// );
/// ```
#[inline]
pub fn iter_bitmask<I>(mask: I) -> (impl Iterator<Item = I> + Clone, u64)
where
    I: Int<Unsigned = I>,
{
    assert!(
        mask != I::MAX,
        "to optimize the implementation, varying every bit is not supported"
    );
    let Some(total) = 1u64.checked_shl(mask.count_ones()) else {
        panic!("would exceed u64::MAX iterations");
    };
    let fixed = !mask;
    let counter = fixed - I::ONE;
    (BitwiseSubsetIter { fixed, counter }, total)
}

#[derive(Clone, Debug)]
struct BitwiseSubsetIter<I> {
    fixed: I,
    counter: I,
}

impl<I: Int<Unsigned = I>> Iterator for BitwiseSubsetIter<I> {
    type Item = I;

    fn next(&mut self) -> Option<Self::Item> {
        // `(counter + 1) & !fixed` is initially 0, and increases after each item returned
        self.counter = self.counter.checked_add(I::ONE)? | self.fixed;
        Some(self.counter ^ self.fixed)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let mask = !self.fixed;
        let Some(next) = self.clone().next() else {
            return (0, Some(0));
        };
        // Null masks return a single value
        if mask == I::ZERO {
            return (1, Some(1));
        }

        // Basically delete bits that are zeros in the mask from both the mask and `next`,
        // squishing the result into the rightmost bits. Not a super fast operation but this is
        // mostly for precomputation.
        let packed_mask = I::MAX >> (I::BITS - mask.count_ones());
        let packed_next = parallel_bit_extract(next, mask);
        let diff = packed_mask - packed_next;

        // Convert to usize and add one, because we're looking at the next item rather
        // than current.
        let diffz: Option<usize> = diff.try_into().ok();
        let v = diffz.and_then(|v| v.checked_add(1));

        match v {
            Some(remaining) => (remaining, Some(remaining)),
            None => (usize::MAX, None),
        }
    }
}

/// Compute a result such that the nth bit of the result correlates to `src[m] & mask[m]`, where
/// `m` is the index of the `n`th _set_ bit of the mask. PEXT on x86.
fn parallel_bit_extract<I: Int>(src: I, mask: I) -> I {
    let mut r = I::ZERO;
    let mut bit = I::ONE;
    let mut cbit = I::ONE;
    for _ in 0..I::BITS {
        if mask & bit != I::ZERO {
            if src & bit != I::ZERO {
                r += cbit;
            }

            cbit <<= 1;
        }
        bit <<= 1;
    }

    r
}

/// Create a float bitmask with `count` ones, setting the most valuable bits to toggle. Useful with
/// [`iter_bitmask`].
///
/// The ones are filled in this order:
///
/// 1. Sign bit
/// 2. Significand low bits
/// 3. Significand high bits, exponent low bits, exponent high bits (increment together)
///
/// ```
/// use numeric_test::pattern::most_wanted_float_bitmask;
///
/// assert_eq!(most_wanted_float_bitmask::<f32>(3), 0b1_00000000_00000000000000000000011);
/// assert_eq!(most_wanted_float_bitmask::<f32>(14), 0b1_11100111_11100000000000000001111);
/// ```
pub fn most_wanted_float_bitmask<F: Float>(count: u32) -> F::Int {
    if count == 0 {
        return F::Int::ZERO;
    }
    let mut mask = F::SIGN_MASK;
    let n = (count - 1) / 4;
    mask |= low_mask_bits(n, F::EXP_MASK);
    mask |= high_mask_bits(n, F::EXP_MASK);
    mask |= high_mask_bits(n, F::SIG_MASK);
    // spend most of the remaining budget on the least significant bits, then use up remainders
    mask |= low_mask_bits(count - mask.count_ones(), F::SIG_MASK);
    mask |= high_mask_bits(n + count - mask.count_ones(), F::SIG_MASK);
    mask |= high_mask_bits(n + count - mask.count_ones(), F::EXP_MASK);
    mask |= low_mask_bits(n + count - mask.count_ones(), F::EXP_MASK);
    mask
}

/// Create an int bitmask with `count` ones, setting the most valuable bits to toggle. Useful with
/// [`iter_bitmask`].
///
/// the ones are filled in this order:
///
/// 1. 3 LSBs
/// 2. The MSB and some bits in the middle (incremented together)
pub fn most_wanted_int_bitmask<I: Int<Unsigned = I>>(count: u32) -> I {
    if count == 0 {
        return I::ZERO;
    }
    let mut mask = I::ZERO;
    let n = count / 4;

    let low_mask = I::MAX >> (I::BITS / 2);
    let high_mask = low_mask << (I::BITS / 2);

    mask |= low_mask_bits(n, high_mask);
    mask |= high_mask_bits(n, high_mask);
    mask |= high_mask_bits(n, low_mask);
    // spend most of the remaining budget on the least significant bits, then use up remainders
    mask |= low_mask_bits(count - mask.count_ones(), low_mask);
    mask |= high_mask_bits(n + count - mask.count_ones(), low_mask);
    mask |= high_mask_bits(n + count - mask.count_ones(), high_mask);
    mask |= low_mask_bits(n + count - mask.count_ones(), high_mask);
    mask
}

/// Set `count` bits in the LSB of `mask`.
fn low_mask_bits<I: Int>(count: u32, mask: I) -> I {
    mask & (mask >> (mask.count_ones().saturating_sub(count)))
}

/// Set `count` bits in the MSB of `mask`.
fn high_mask_bits<I: Int>(count: u32, mask: I) -> I {
    mask & (mask << (mask.count_ones().saturating_sub(count)))
}

/// Generate floats that are exhaustive within a pattern, setting remaining bits to `filler`.
///
/// Starts with `filler` then toggles `bits_to_vary` bits exhaustively on top of it. The bits
/// that get toggled are determined by [`most_wanted_float_bitmask`].
///
/// Returns the iterator and the total number of iterations.
///
/// ```
/// use numeric_test::pattern::gen_pattern_exhaustive_floats;
///
/// let (it, count)= gen_pattern_exhaustive_floats::<f32>(2, 0);
/// let floats = it.map(f32::to_bits).collect::<Vec<_>>();
/// assert_eq!(
///     floats,
///     [
///         0b0_00000000_00000000000000000000000,
///         0b0_00000000_00000000000000000000001,
///         0b1_00000000_00000000000000000000000,
///         0b1_00000000_00000000000000000000001,
///     ],
/// );
/// assert_eq!(count, 4);
///
/// let filler = 0b0_00000111_00000011110000000000000;
/// let (it, count)= gen_pattern_exhaustive_floats::<f32>(2, filler);
/// let floats = it.map(f32::to_bits).collect::<Vec<_>>();
/// assert_eq!(
///     floats,
///     [
///         0b0_00000111_00000011110000000000000,
///         0b0_00000111_00000011110000000000001,
///         0b1_00000111_00000011110000000000000,
///         0b1_00000111_00000011110000000000001,
///     ],
/// );
/// assert_eq!(count, 4);
/// ```
pub fn gen_pattern_exhaustive_floats<F>(
    bits_to_vary: u32,
    filler: F::Int,
) -> (impl Iterator<Item = F>, u64)
where
    F: Float,
    F::Int: Int<Unsigned = F::Int>,
{
    let varying = most_wanted_float_bitmask::<F>(bits_to_vary);
    let (patterns, count) = iter_bitmask(varying);
    (patterns.map(move |v| F::from_bits(v ^ filler)), count)
}

/// Generate ints that are exhaustive within a pattern, setting remaining bits to `filler`.
///
/// Starts with `filler` then toggles `bits_to_vary` bits exhaustively on top of it. The bits
/// that get toggled are determined by [`most_wanted_int_bitmask`].
///
/// Returns the iterator and the total number of iterations.
/// ```
/// use numeric_test::pattern::gen_pattern_exhaustive_ints;
///
/// let (it, count) = gen_pattern_exhaustive_ints::<u8>(2, 0);
/// let ints = it.collect::<Vec<_>>();
/// assert_eq!(
///     ints,
///     [
///         0b0000_0000,
///         0b0000_0001,
///         0b0000_0010,
///         0b0000_0011,
///     ],
/// );
/// assert_eq!(count, 4);
///
/// let filler = 0b0011_1011;
/// let (it, count) = gen_pattern_exhaustive_ints::<u8>(2, filler);
/// let ints = it.collect::<Vec<_>>();
/// assert_eq!(
///     ints,
///     [
///         0b0011_1011,
///         0b0011_1010,
///         0b0011_1001,
///         0b0011_1000,
///     ],
/// );
/// assert_eq!(count, 4);
/// ```
pub fn gen_pattern_exhaustive_ints<I>(
    bits_to_vary: u32,
    filler: I,
) -> (impl Iterator<Item = I>, u64)
where
    I: Int<Unsigned = I>,
{
    let varying = most_wanted_int_bitmask::<I>(bits_to_vary);
    let (patterns, count) = iter_bitmask(varying);
    (patterns.map(move |v| v ^ filler), count)
}

/// Returns an iterator of every possible value of type `F` and the total number of iterations.
/// Includes NaNs.
///
/// # Panics
///
/// Panics if count exceeds `u64::MAX`.
///
/// ```
/// use numeric_test::f8;
/// use numeric_test::pattern::gen_exhaustive_floats;
///
/// let (it, count) = gen_exhaustive_floats::<f8>();
/// let floats = it.map(f8::to_bits).collect::<Vec<_>>();
///
/// assert_eq!(floats, (0u8..=u8::MAX).collect::<Vec<_>>());
/// assert_eq!(count, 256);
/// ```
pub fn gen_exhaustive_floats<F: Float>() -> (impl Iterator<Item = F> + Clone, u64)
where
    RangeInclusive<F::Int>: Iterator<Item = F::Int>,
{
    let (iter, count) = gen_exhaustive_ints::<F::Int>();
    let iter = iter.map(|bits| F::from_bits(bits));
    (iter, count)
}

/// Returns an iterator of every integer. Same as `I::MIN..=I::MAX`, but also computes the
/// total item count.
///
/// # Panics
///
/// Panics if count exceeds `u64::MAX`.
///
/// ```
/// use numeric_test::f8;
/// use numeric_test::pattern::gen_exhaustive_ints;
///
/// let (it, count) = gen_exhaustive_ints::<u8>();
/// let ints = it.collect::<Vec<_>>();
/// assert_eq!(ints, (0u8..=u8::MAX).collect::<Vec<_>>());
/// assert_eq!(count, 256);
///
/// let (it, count) = gen_exhaustive_ints::<i8>();
/// let ints = it.collect::<Vec<_>>();
/// assert_eq!(ints, (i8::MIN..=i8::MAX).collect::<Vec<_>>());
/// assert_eq!(count, 256);
/// ```
pub fn gen_exhaustive_ints<I: Int>() -> (impl Iterator<Item = I> + Clone, u64)
where
    RangeInclusive<I>: Iterator<Item = I>,
{
    let mut count: Option<u64> = I::MAX.try_into().ok();
    // Without using `I::Unsigned` (to avoid extra trait bounds), do 2*MAX+1
    if I::SIGNED {
        count = count
            .and_then(|c| c.checked_mul(2))
            .and_then(|c| c.checked_add(1));
    }
    count = count.and_then(|c| c.checked_add(1));
    let count = count.expect("tried exhaustive with > u64::MAX items");
    (I::MIN..=I::MAX, count)
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::f8;

    #[test]
    fn equivalence() {
        // with a small integer type, we can easily verify that behaviour matches for all arguments
        for mask in 0..u8::MAX {
            let expect = (0..=u8::MAX).filter(|x| x & !mask == 0);
            let total = expect.clone().count();
            assert!(iter_bitmask(mask).0.eq(expect.clone()));

            // Repeat and check size hints
            let mut with_hints = Vec::new();
            let (mut iter, count) = iter_bitmask(mask);

            while let Some(item) = iter.next() {
                with_hints.push((item, iter.size_hint()));
            }

            let expected_hints = expect
                .enumerate()
                .map(|(i, v)| {
                    let remaining = total - i - 1;
                    (v, (remaining, Some(remaining)))
                })
                .collect::<Vec<_>>();

            assert_eq!(count, expected_hints.len().try_into().unwrap());
            assert_eq!(with_hints, expected_hints);
            assert_eq!(iter.size_hint(), (0, Some(0)));
        }
    }

    #[test]
    fn size_hint() {
        for mask in 0..u8::MAX {
            let (iter, count) = iter_bitmask(mask);
            assert_eq!(count, iter.clone().count().try_into().unwrap());
            assert_eq!(iter.size_hint().0, iter.clone().count());
        }

        for n in 0..128 {
            let mask = 1u128 << n;
            let (iter, count) = iter_bitmask(mask);
            assert_eq!(iter.size_hint().0, 2);
            assert_eq!(count, 2);
        }

        let (iter, count) = iter_bitmask(usize::MAX >> 1);
        let expected = (usize::MAX >> 1) + 1;
        assert_eq!(count, expected.try_into().unwrap());
        assert_eq!(iter.size_hint(), (expected, Some(expected)));

        let (iter, count) = iter_bitmask(usize::MAX - 1);
        let expected = (usize::MAX >> 1) + 1;
        assert_eq!(count, expected.try_into().unwrap());
        assert_eq!(iter.size_hint(), (expected, Some(expected)));
    }

    #[test]
    #[should_panic]
    fn reject_all_bits() {
        let _ = iter_bitmask(u32::MAX);
    }

    #[test]
    #[should_panic]
    fn reject_u64_max() {
        let _ = iter_bitmask(u64::MAX as u128);
    }

    #[test]
    fn most_wanted_float() {
        let expected8 = [
            0b0_0000_000,
            //
            0b1_0000_000,
            0b1_0000_001,
            0b1_0000_011,
            0b1_0000_111,
            //
            0b1_1001_101,
            0b1_1001_111,
            0b1_1101_111,
            0b1_1111_111,
        ];
        let expected32 = [
            0b0_00000000_00000000000000000000000,
            //
            0b1_00000000_00000000000000000000000,
            0b1_00000000_00000000000000000000001,
            0b1_00000000_00000000000000000000011,
            0b1_00000000_00000000000000000000111,
            //
            0b1_10000001_10000000000000000000001,
            0b1_10000001_10000000000000000000011,
            0b1_10000001_10000000000000000000111,
            0b1_10000001_10000000000000000001111,
            //
            0b1_11000011_11000000000000000000011,
            0b1_11000011_11000000000000000000111,
            0b1_11000011_11000000000000000001111,
            0b1_11000011_11000000000000000011111,
            //
            0b1_11100111_11100000000000000000111,
            0b1_11100111_11100000000000000001111,
            0b1_11100111_11100000000000000011111,
            0b1_11100111_11100000000000000111111,
            //
            0b1_11111111_11110000000000000001111,
            0b1_11111111_11110000000000000011111,
            0b1_11111111_11110000000000000111111,
            0b1_11111111_11110000000000001111111,
            //
            0b1_11111111_11111000000000001111111,
            0b1_11111111_11111000000000011111111,
            0b1_11111111_11111000000000111111111,
            0b1_11111111_11111000000001111111111,
            //
            0b1_11111111_11111100000001111111111,
            0b1_11111111_11111100000011111111111,
            0b1_11111111_11111100000111111111111,
            0b1_11111111_11111100001111111111111,
            //
            0b1_11111111_11111110001111111111111,
            0b1_11111111_11111110011111111111111,
            0b1_11111111_11111110111111111111111,
            0b1_11111111_11111111111111111111111,
        ];
        for k in 0..=8 {
            let mask = most_wanted_float_bitmask::<f8>(k);
            assert_eq!(mask, expected8[k as usize], "{k}");
            assert_eq!(mask.count_ones(), k);
        }
        for k in 0..=32 {
            let mask = most_wanted_float_bitmask::<f32>(k);
            assert_eq!(mask, expected32[k as usize], "{k}");
            assert_eq!(mask.count_ones(), k);
        }
    }

    #[test]
    fn most_wanted_int() {
        let expected = [
            0b0000_0000_0000_0000,
            0b0000_0000_0000_0001,
            0b0000_0000_0000_0011,
            0b0000_0000_0000_0111,
            //
            0b1000_0001_1000_0001,
            0b1000_0001_1000_0011,
            0b1000_0001_1000_0111,
            0b1000_0001_1000_1111,
            //
            0b1100_0011_1100_0011,
            0b1100_0011_1100_0111,
            0b1100_0011_1100_1111,
            0b1100_0011_1101_1111,
            //
            0b1110_0111_1110_0111,
            0b1110_0111_1110_1111,
            0b1110_0111_1111_1111,
            0b1111_0111_1111_1111,
            //
            0b1111_1111_1111_1111,
        ];
        let mut x = vec![];
        for k in 0..=16 {
            let mask = most_wanted_int_bitmask::<u16>(k);
            x.push(mask);
            assert_eq!(mask, expected[k as usize], "{k}");
            assert_eq!(mask.count_ones(), k);
        }
    }

    #[test]
    #[cfg(feature = "unstable-float")]
    #[cfg(target_has_reliable_f16)]
    fn gen_with_fillers() {
        // Filler: zeros
        let expected_zeros = [
            0b0_00000_0000000000,
            0b0_00000_0000000001,
            0b0_00000_0000000010,
            0b0_00000_0000000011,
            0b1_00000_0000000000,
            0b1_00000_0000000001,
            0b1_00000_0000000010,
            0b1_00000_0000000011,
        ];
        // Filler: ones
        let expected_ones = [
            0b1_11111_1111111111,
            0b1_11111_1111111110,
            0b1_11111_1111111101,
            0b1_11111_1111111100,
            0b0_11111_1111111111,
            0b0_11111_1111111110,
            0b0_11111_1111111101,
            0b0_11111_1111111100,
        ];
        // Filler: pattern
        let expected_pat = [
            0b1_00110_1000101011,
            0b1_00110_1000101010,
            0b1_00110_1000101001,
            0b1_00110_1000101000,
            0b0_00110_1000101011,
            0b0_00110_1000101010,
            0b0_00110_1000101001,
            0b0_00110_1000101000,
        ];
        let v = gen_pattern_exhaustive_floats::<f16>(3, 0)
            .0
            .map(|x| x.to_bits())
            .collect::<Vec<_>>();
        assert_eq!(expected_zeros.as_slice(), v);
        let v = gen_pattern_exhaustive_floats::<f16>(3, u16::MAX)
            .0
            .map(|x| x.to_bits())
            .collect::<Vec<_>>();
        assert_eq!(expected_ones.as_slice(), v);
        let v = gen_pattern_exhaustive_floats::<f16>(3, 0b1_00110_1000101011)
            .0
            .map(|x| x.to_bits())
            .collect::<Vec<_>>();
        assert_eq!(expected_pat.as_slice(), v);
    }

    #[test]
    fn gen_int_with_fillers() {
        // Filler: zeros
        let expected_zeros = [
            0b0000_0000_0000_0000,
            0b0000_0000_0000_0001,
            0b0000_0000_0000_0010,
            0b0000_0000_0000_0011,
            0b0000_0000_0000_0100,
            0b0000_0000_0000_0101,
            0b0000_0000_0000_0110,
            0b0000_0000_0000_0111,
        ];
        // Filler: ones
        let expected_ones = [
            0b1111_1111_1111_1111,
            0b1111_1111_1111_1110,
            0b1111_1111_1111_1101,
            0b1111_1111_1111_1100,
            0b1111_1111_1111_1011,
            0b1111_1111_1111_1010,
            0b1111_1111_1111_1001,
            0b1111_1111_1111_1000,
        ];
        // Filler: pattern
        let expected_pat = [
            0b1001_1010_0010_1011,
            0b1001_1010_0010_1010,
            0b1001_1010_0010_1001,
            0b1001_1010_0010_1000,
            0b1001_1010_0010_1111,
            0b1001_1010_0010_1110,
            0b1001_1010_0010_1101,
            0b1001_1010_0010_1100,
        ];
        let v = gen_pattern_exhaustive_ints::<u16>(3, 0)
            .0
            .collect::<Vec<_>>();
        assert_eq!(expected_zeros.as_slice(), v);
        let v = gen_pattern_exhaustive_ints::<u16>(3, u16::MAX)
            .0
            .collect::<Vec<_>>();
        assert_eq!(expected_ones.as_slice(), v);
        let v = gen_pattern_exhaustive_ints::<u16>(3, 0b1001_1010_0010_1011)
            .0
            .collect::<Vec<_>>();
        assert_eq!(expected_pat.as_slice(), v);
    }

    #[test]
    fn gen_includes_specials() {
        let v: Vec<_> = gen_pattern_exhaustive_floats(5, 0)
            // iter_x_floats(5, vec![0, 0x7fffff, !0x7fffff, !0])
            .0
            .chain(gen_pattern_exhaustive_floats(5, u32::MAX).0)
            .chain(gen_pattern_exhaustive_floats(5, f32::EXP_MASK).0)
            // .chain(iter_x_floats(5, 1).0)
            .map(f32::to_bits)
            .collect();
        for x in &[
            0.0,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            f32::MAX,
            f32::INFINITY,
            f32::NAN,
        ] {
            assert!(v.contains(&x.to_bits()), "{x} not found");
            assert!(v.contains(&(-x).to_bits()), "-{x} not found");
        }
    }

    #[test]
    fn count() {
        for k in 0..10 {
            let iter_x_floats = gen_pattern_exhaustive_floats::<f32>(k, 0);
            assert_eq!(iter_x_floats.0.count(), 1 << k);
            assert_eq!(iter_x_floats.1, 1 << k);
        }
    }

    #[test]
    fn specific() {
        let iter = gen_pattern_exhaustive_floats::<f32>(1, 0)
            .0
            .map(f32::to_bits);
        assert!(iter.eq([0.0_f32.to_bits(), (-0.0_f32).to_bits()]));
        let iter = gen_pattern_exhaustive_floats::<f64>(1, 0)
            .0
            .map(f64::to_bits);
        assert!(iter.eq([0.0_f64.to_bits(), (-0.0_f64).to_bits()]));

        let mut v: Vec<_> = gen_pattern_exhaustive_floats::<f32>(5, 0)
            .0
            .map(f32::to_bits)
            .collect();
        assert!(v.len() == 32);
        assert!(v.is_sorted());
        v.dedup();
        assert!(v.len() == 32);
        for bits in v {
            assert!(bits & 0xc0c0_0001 == bits);
        }

        let mut v: Vec<_> = gen_pattern_exhaustive_floats::<f64>(5, 0)
            .0
            .map(f64::to_bits)
            .collect();
        assert!(v.len() == 32);
        assert!(v.is_sorted());
        v.dedup();
        assert!(v.len() == 32);
        for bits in v {
            assert!(bits & 0xc018_0000_0000_0001 == bits);
        }
    }

    #[test]
    fn test_parallel_bit_extract() {
        for mask in 0u8..=u8::MAX {
            for src in 0u8..=u8::MAX {
                let r = parallel_bit_extract(src, mask);
                let masked = mask & src;
                assert_eq!(
                    r.count_ones(),
                    masked.count_ones(),
                    "m={mask:#010b} s={src:#010b} sm={masked:#010b} r={r:#010b}"
                );
                assert!(r.bit_width() <= mask.count_ones());
            }
        }
        assert_eq!(parallel_bit_extract(0b00000000u8, 0b00000000), 0b00000000);
        assert_eq!(parallel_bit_extract(0b01010101u8, 0b01010101), 0b00001111);
        assert_eq!(parallel_bit_extract(0b11110100u8, 0b00001111), 0b00000100);
        assert_eq!(parallel_bit_extract(0b10110000u8, 0b10010011), 0b00001100);
        assert_eq!(parallel_bit_extract(0b11111111u8, 0b11111111), 0b11111111);
    }

    #[test]
    fn test_exhaustive_floats() {
        let expected = (0u8..=u8::MAX).collect::<Vec<_>>();
        let (iter, count) = gen_exhaustive_floats::<f8>();
        let actual = iter.map(f8::to_bits).collect::<Vec<_>>();
        assert_eq!(actual, expected);
        assert_eq!(count, 256);
    }
}
