/* SPDX-License-Identifier: MIT */
/* origin: core-math/src/binary64/log2p1/dint_log2p1.h
 * Copyright (c) 2022-2025 CERN. Author: Tom Hubrecht.
 * CORE-MATH commit: a971c788df744321ca8fb0d38e1b51a96e43b444
 */

use core::cmp::Ordering;
use core::mem;
use core::ops::Add;

use super::{CastFrom, DInt};

/// The `dint64_t` type used in the second iteration of Ziv's method. It is
/// composed of two `u64` values for the significand, an `i64` exponent and
/// a sign.
#[derive(Clone, Copy, Debug)]
pub struct DSigFloat {
    pub hi: u64,
    pub lo: u64,
    pub ex: i64,
    pub sgn: u64,
}

impl DSigFloat {
    pub const ONE: DSigFloat = DSigFloat {
        hi: 0x8000000000000000,
        lo: 0,
        ex: 0,
        sgn: 0,
    };

    pub const M_ONE: DSigFloat = DSigFloat {
        sgn: 1,
        ..Self::ONE
    };

    /// The following is an approximation of log(2), with absolute error less
    /// than 2^-129.97: |(hi/2^63+lo/2^127)*2^-1 - log(2)| < 2^-129.97
    pub const LOG2: DSigFloat = DSigFloat {
        hi: 0xb17217f7d1cf79ab,
        lo: 0xc9e3b39803f2f6af,
        ex: -1,
        sgn: 0,
    };

    /// The following is an approximation of 2^12/log(2), with absolute error less
    /// than 2^-118.63: |(hi/2^63+lo/2^127)*2^12 - 2^12/log(2)| < 2^-118.63
    pub const LOG2_INV: DSigFloat = DSigFloat {
        hi: 0xb8aa3b295c17f0bb,
        lo: 0xbe87fed0691d3e89,
        ex: 12,
        sgn: 0,
    };

    pub const ZERO: DSigFloat = DSigFloat {
        hi: 0,
        lo: 0,
        ex: 0,
        sgn: 0,
    };

    /// Multiply an integer with a dint64_t variable
    #[inline]
    pub fn mul_i64(self, b: i64) -> DSigFloat {
        if b == 0 {
            return Self::ZERO;
        }

        let c = b.unsigned_abs();
        let sgn = if b < 0 {
            u64::from(self.sgn == 0)
        } else {
            self.sgn
        };
        let mut t = u128::from(self.hi) * u128::from(c);
        let mut m = u64::cast_from(t >> 64).leading_zeros();
        t <<= m;

        // m >= 1 since hi * |b| < 2^64 * 2^63 = 2^127, and with hi normalized no
        // bits of lo * |b| are lost in the shift below, so any b works
        debug_assert!(self.hi >> 63 == 1, "self must be normalized");
        let l = ((u128::from(self.lo) * u128::from(c)) << (m - 1)) >> 63;
        let (sum, overflow) = l.overflowing_add(t);
        t = sum;
        if overflow {
            t += t & 1;
            t = (1 << 127) | (t >> 1);
            m -= 1;
        }

        let (lo, hi) = t.lo_hi();
        DSigFloat {
            hi,
            lo,
            ex: self.ex + 64 - i64::from(m),
            sgn,
        }
    }

    /// Convert a double to the corresponding dint64_t value
    #[inline]
    pub fn from_f64(b: f64) -> DSigFloat {
        // Extract both the significand and exponent of a double
        let bits = b.to_bits();
        let mut ex = i64::cast_from((bits >> 52) & 0x7ff);
        let mut hi = (bits & (u64::MAX >> 12)) + if ex != 0 { 1 << 52 } else { 0 };
        ex -= 0x3ff;

        let t = if hi != 0 { hi.leading_zeros() } else { 0 };
        hi <<= t;
        ex -= i64::from(if t > 11 { t - 12 } else { 0 });
        DSigFloat {
            ex,
            hi,
            lo: 0,
            sgn: u64::from(b < 0.0),
        }
    }

    /// Convert a dint64_t value to a double
    /// assuming the input is not in the subnormal range
    #[inline]
    pub fn to_f64(self) -> f64 {
        let bits = (self.hi >> 11) | (0x3ff << 52) | (self.sgn << 63);
        // r contains the upper 53 bits of a->hi, 1 <= r < 2

        let mut rd = 0.0;
        // if round bit is 1, add 2^-53
        if (self.hi >> 10) & 1 != 0 {
            rd += hf64!("0x1p-53");
        }
        // if trailing bits after the rounding bit are non zero, add 2^-54
        if self.hi & 0x3ff != 0 || self.lo != 0 {
            rd += hf64!("0x1p-54");
        }

        let r = f64::from_bits(bits) + if self.sgn == 0 { rd } else { -rd };
        // For log, the result is always in the normal range,
        // thus a->ex > -1023. Similarly, we cannot have a->ex > 1023.
        let e = f64::from_bits(u64::cast_from((self.ex + 1023) & 0x7ff) << 52);
        r * e
    }

    /// Put in r an approximation of `1/a`, assuming `a` is not zero.
    #[inline]
    fn from_reciprocal(a: f64) -> DSigFloat {
        // we convert 4/a and divide by 4 to avoid a spurious underflow
        let mut r = DSigFloat::from_f64(4.0 / a); // accurate to about 53 bits
        r.ex -= 2;
        // we use Newton's iteration: r -> r + r*(1-a*r)
        let a = DSigFloat::from_f64(-a);
        let q = a.mul_126bit(r); // -a*r
        let q = DSigFloat::ONE + q; // 1-a*r
        let q = r.mul_126bit(q); // r*(1-a*r)
        r + q
    }

    /// Put in r an approximation of `b/a`, assuming `a` is not zero.
    #[inline]
    pub fn from_ratio(b: f64, a: f64) -> DSigFloat {
        Self::from_reciprocal(a).mul_126bit(DSigFloat::from_f64(b))
    }

    /// Multiply two dint64_t numbers, with 126 bits of accuracy
    #[inline]
    pub fn mul_126bit(self, b: DSigFloat) -> DSigFloat {
        let mut t = u128::from(self.hi) * u128::from(b.hi);
        let m1 = u128::from(self.hi) * u128::from(b.lo);
        let m2 = u128::from(self.lo) * u128::from(b.hi);

        // If we only guarantee 127 bits of accuracy, we improve the simplicity of the
        // code uint64_t l = ((u128)(a->lo) * (u128)(b->lo)) >> 64; m.l += l; m.h +=
        // (m.l < l);
        let (m, overflow) = m1.overflowing_add(m2);
        t += u128::from(overflow) << 64;
        t += m >> 64;

        // Ensure that r->hi starts with a 1
        let ex = u32::from(t >> 127 == 0);
        t <<= ex;
        t += (m >> 63) & 1;

        let (lo, hi) = t.lo_hi();
        DSigFloat {
            hi,
            lo,
            // Exponent and sign
            ex: self.ex + b.ex - i64::from(ex) + 1,
            sgn: self.sgn ^ b.sgn,
        }
    }
}

impl Add for DSigFloat {
    type Output = DSigFloat;

    /// Add two dint64_t values
    #[inline]
    fn add(mut self, mut b: DSigFloat) -> DSigFloat {
        if self.hi | self.lo == 0 {
            return b;
        }
        if b.hi | b.lo == 0 {
            return self;
        }

        match (self.ex, self.hi, self.lo).cmp(&(b.ex, b.hi, b.lo)) {
            Ordering::Equal => {
                if self.sgn ^ b.sgn != 0 {
                    return Self::ZERO;
                }
                self.ex += 1;
                return self;
            }
            Ordering::Less => mem::swap(&mut self, &mut b),
            Ordering::Greater => {}
        }

        // From now on, |A| > |B|
        let a_sig = u128::from_lo_hi(self.lo, self.hi);
        let mut b_sig = u128::from_lo_hi(b.lo, b.hi);
        let mut m_ex = self.ex;

        if self.ex > b.ex {
            let sh = self.ex - b.ex;
            // round to nearest
            if sh <= 128 {
                b_sig = b_sig.wrapping_add(0x1 & (b_sig >> (sh - 1)));
            }

            if sh < 128 {
                b_sig >>= sh
            } else {
                b_sig = 0;
            };
        }

        let mut c;
        let sgn = self.sgn;
        if self.sgn ^ b.sgn != 0 {
            // a and b have different signs C = A + (-B)
            c = a_sig - b_sig;
        } else {
            // Add two 128 bit integers and return 1 if an overflow occured
            // Return the overflow
            let (sum, overflow) = a_sig.overflowing_add(b_sig);
            c = sum;
            if overflow {
                c += c & 1;
                c = (1 << 127) | (c >> 1);
                m_ex += 1;
            }
        }

        let ex = c.leading_zeros();
        c = c << ex;
        let (lo, hi) = c.lo_hi();
        DSigFloat {
            sgn,
            hi,
            lo,
            ex: m_ex - i64::from(ex),
        }
    }
}
