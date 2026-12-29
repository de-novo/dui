//! Unsigned integers of any size, for a few steps on each key. Primality and
//! the powers of a key stay with OpenSSL. These are not constant-time: every
//! value comes from a public seed.
use std::cmp::Ordering;

/// Limbs of 32 bits, the lowest first, without leading zeros.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Integer(Vec<u32>);

impl Integer {
    pub fn from_bytes(bytes: &[u8]) -> Self {
        let limbs = bytes.rchunks(4).map(|limb| {
            limb.iter()
                .fold(0, |value, &byte| value << 8 | u32::from(byte))
        });
        Self(limbs.collect()).trimmed()
    }

    /// Big-endian bytes, `length` of them or as many as the value needs.
    pub fn bytes(&self, length: usize) -> Vec<u8> {
        let mut bytes: Vec<u8> = self.0.iter().flat_map(|limb| limb.to_le_bytes()).collect();
        while bytes.last() == Some(&0) {
            bytes.pop();
        }
        bytes.resize(bytes.len().max(length), 0);
        bytes.reverse();
        bytes
    }

    fn trimmed(mut self) -> Self {
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
        self
    }

    pub fn is_zero(&self) -> bool {
        self.0.is_empty()
    }

    fn compare(&self, other: &Self) -> Ordering {
        self.0
            .len()
            .cmp(&other.0.len())
            .then_with(|| self.0.iter().rev().cmp(other.0.iter().rev()))
    }

    fn bit_length(&self) -> usize {
        self.0
            .last()
            .map_or(0, |top| self.0.len() * 32 - top.leading_zeros() as usize)
    }

    pub fn plus(&self, other: &Self) -> Self {
        let mut carry = 0;
        let limbs = (0..self.0.len().max(other.0.len())).map(|index| {
            let limb = |of: &Self| u64::from(of.0.get(index).copied().unwrap_or(0));
            carry += limb(self) + limb(other);
            let low = carry as u32;
            carry >>= 32;
            low
        });
        let mut limbs: Vec<u32> = limbs.collect();
        limbs.push(carry as u32);
        Self(limbs).trimmed()
    }

    /// Subtracts `other`, which is not larger.
    pub fn minus(mut self, other: &Self) -> Self {
        let mut borrow = false;
        for (index, limb) in self.0.iter_mut().enumerate() {
            let (value, first) = limb.overflowing_sub(other.0.get(index).copied().unwrap_or(0));
            let (value, second) = value.overflowing_sub(u32::from(borrow));
            *limb = value;
            borrow = first || second;
        }
        debug_assert!(!borrow);
        self.trimmed()
    }

    pub fn times(&self, other: &Self) -> Self {
        let mut limbs = vec![0; self.0.len() + other.0.len()];
        for (start, &factor) in self.0.iter().enumerate() {
            let mut carry = 0;
            for (index, &limb) in other.0.iter().enumerate() {
                carry += u64::from(limbs[start + index]) + u64::from(factor) * u64::from(limb);
                limbs[start + index] = carry as u32;
                carry >>= 32;
            }
            limbs[start + other.0.len()] = carry as u32;
        }
        Self(limbs).trimmed()
    }

    fn shifted(&self, bits: usize) -> Self {
        let (whole, part) = (bits / 32, bits % 32);
        let mut limbs = vec![0; whole];
        let mut carry = 0;
        for &limb in &self.0 {
            let wide = u64::from(limb) << part;
            limbs.push(wide as u32 | carry);
            carry = (wide >> 32) as u32;
        }
        limbs.push(carry);
        Self(limbs).trimmed()
    }

    fn halve(&mut self) {
        let mut carry = 0;
        for limb in self.0.iter_mut().rev() {
            (*limb, carry) = (*limb >> 1 | carry, *limb << 31);
        }
        while self.0.last() == Some(&0) {
            self.0.pop();
        }
    }

    /// The quotient and the remainder. The divisor is not zero.
    fn divided(self, divisor: &Self) -> (Self, Self) {
        assert!(!divisor.is_zero(), "division by zero");
        let mut rest = self;
        let Some(top) = rest.bit_length().checked_sub(divisor.bit_length()) else {
            return (Self(Vec::new()), rest);
        };
        let mut quotient = vec![0; top / 32 + 1];
        let mut part = divisor.shifted(top);
        for bit in (0..=top).rev() {
            if rest.compare(&part) != Ordering::Less {
                rest = rest.minus(&part);
                quotient[bit / 32] |= 1 << (bit % 32);
            }
            part.halve();
        }
        (Self(quotient).trimmed(), rest)
    }

    pub fn modulo(self, modulus: &Self) -> Self {
        self.divided(modulus).1
    }

    pub fn modulo_small(&self, modulus: u32) -> u32 {
        let modulus = u64::from(modulus);
        let step = |rest: u64, &limb: &u32| (rest << 32 | u64::from(limb)) % modulus;
        self.0.iter().rev().fold(0, step) as u32
    }

    /// The inverse for a modulus that shares no factor with the value.
    pub fn inverse(self, modulus: &Self) -> Self {
        let mut previous = modulus.clone();
        let mut current = self.modulo(modulus);
        let mut previous_factor = Self(Vec::new());
        let mut factor = Self(vec![1]);
        while !current.is_zero() {
            let (quotient, rest) = previous.divided(&current);
            // The factors alternate in sign. Keep both in the range of the modulus.
            let product = quotient.times(&factor).modulo(modulus);
            let next = previous_factor
                .plus(modulus)
                .minus(&product)
                .modulo(modulus);
            (previous, current) = (current, rest);
            (previous_factor, factor) = (factor, next);
        }
        previous_factor
    }
}

impl From<u32> for Integer {
    fn from(value: u32) -> Self {
        Self(vec![value]).trimmed()
    }
}
