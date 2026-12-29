//! Range values use a common decimal unit. The inputs are finite doubles,
//! so their shortest decimal strings need at most 309 integral and 324
//! fractional places. One extra place makes halving a sum exact. Neither
//! an attribute's exponent nor the number of steps controls an allocation.

use std::cmp::Ordering;
use std::ops::{Add, Neg, Sub};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Decimal {
    negative: bool,
    // Least significant digit first, with no redundant high zeroes.
    digits: Vec<u8>,
}

impl Decimal {
    pub(super) fn scale<const N: usize>(values: [f64; N]) -> ([Self; N], usize) {
        let strings = values.map(|value| value.to_string());
        let places = |s: &str| s.split_once('.').map_or(0, |(_, fraction)| fraction.len());
        let scale = 1 + strings.iter().map(|s| places(s)).max().unwrap_or(0);
        let decimals = strings.map(|s| {
            let mut digits = vec![0; scale - places(&s)];
            digits.extend(s.bytes().rev().filter(u8::is_ascii_digit).map(|d| d - b'0'));
            Self::new(s.starts_with('-'), digits)
        });
        (decimals, scale)
    }

    fn new(negative: bool, mut digits: Vec<u8>) -> Self {
        while digits.last() == Some(&0) {
            digits.pop();
        }
        Self {
            negative: negative && !digits.is_empty(),
            digits,
        }
    }

    pub(super) fn number(&self, scale: usize) -> f64 {
        if self.is_zero() {
            return 0.;
        }
        let mut s = String::with_capacity(self.digits.len() + 6);
        if self.negative {
            s.push('-');
        }
        s.extend(self.digits.iter().rev().map(|d| char::from(b'0' + d)));
        s.push_str("e-");
        s.push_str(&scale.to_string());
        s.parse().expect("decimal digits with a bounded exponent")
    }

    pub(super) fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    pub(super) fn half(mut self) -> Self {
        let mut carry = 0;
        for digit in self.digits.iter_mut().rev() {
            let value = carry * 10 + *digit;
            *digit = value / 2;
            carry = value % 2;
        }
        debug_assert_eq!(carry, 0);
        Self::new(self.negative, self.digits)
    }

    pub(super) fn times(mut self, count: u32) -> Self {
        let mut carry = 0;
        for digit in &mut self.digits {
            let value = u64::from(*digit) * u64::from(count) + carry;
            *digit = (value % 10) as u8;
            carry = value / 10;
        }
        while carry > 0 {
            self.digits.push((carry % 10) as u8);
            carry /= 10;
        }
        Self::new(self.negative, self.digits)
    }

    // The positive step is an original input, so after removing its powers
    // of ten the divisor has at most 17 significant digits. A running
    // remainder and the next digit fit in u64 even across the full f64 range.
    pub(super) fn remainder(self, step: &Self) -> Self {
        let split = step.digits.iter().take_while(|&&d| d == 0).count();
        let divisor = step.digits[split..]
            .iter()
            .rev()
            .fold(0, |n, &d| n * 10 + u64::from(d));
        let mut digits = self.digits;
        if digits.len() > split {
            let mut rem = digits[split..]
                .iter()
                .rev()
                .fold(0, |n, &d| (n * 10 + u64::from(d)) % divisor);
            digits.truncate(split);
            while rem > 0 {
                digits.push((rem % 10) as u8);
                rem /= 10;
            }
        }
        let magnitude = Self::new(false, digits);
        if self.negative && !magnitude.is_zero() {
            step.clone() - magnitude
        } else {
            magnitude
        }
    }

    fn compare_magnitude(&self, other: &Self) -> Ordering {
        self.digits
            .len()
            .cmp(&other.digits.len())
            .then_with(|| self.digits.iter().rev().cmp(other.digits.iter().rev()))
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        other.negative.cmp(&self.negative).then_with(|| {
            if self.negative {
                other.compare_magnitude(self)
            } else {
                self.compare_magnitude(other)
            }
        })
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Neg for Decimal {
    type Output = Self;
    fn neg(mut self) -> Self {
        self.negative = !self.negative && !self.is_zero();
        self
    }
}

impl Sub for Decimal {
    type Output = Self;
    fn sub(self, other: Self) -> Self {
        self + -other
    }
}

impl Add for Decimal {
    type Output = Self;
    fn add(mut self, mut other: Self) -> Self {
        if self.compare_magnitude(&other).is_lt() {
            std::mem::swap(&mut self, &mut other);
        }
        let sign = if self.negative == other.negative {
            1
        } else {
            -1
        };
        let mut carry = 0;
        for (i, digit) in self.digits.iter_mut().enumerate() {
            let rhs = other.digits.get(i).copied().unwrap_or(0) as i8;
            let value = *digit as i8 + sign * rhs + carry;
            *digit = value.rem_euclid(10) as u8;
            carry = value.div_euclid(10);
        }
        if carry > 0 {
            self.digits.push(carry as u8);
        }
        Self::new(self.negative, self.digits)
    }
}
