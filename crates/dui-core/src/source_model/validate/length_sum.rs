//! Checks of lengths that may be the sum of several units.

use super::check::Check;
use super::features::scan::FeatureScan;
use crate::source_model::length::LengthUnit;
use crate::source_model::length_sum::LengthSum;
use crate::source_model::reader::ReaderFeature;

impl Check<'_> {
    /// A sum may have negative parts; only its reader knows the whole.
    pub(super) fn length_sum(&mut self, pointer: &str, length: &LengthSum, non_negative: bool) {
        match length {
            LengthSum::Length(length) => {
                if !length.value.is_finite() {
                    self.error(format!("{pointer}/value"), "must be a finite number");
                }
                if non_negative && length.value < 0.0 {
                    self.error(format!("{pointer}/value"), "must not be negative");
                }
            }
            LengthSum::Sum(terms) => {
                let repeated = (terms.sum.iter().enumerate())
                    .any(|(at, term)| terms.sum[..at].iter().any(|one| one.unit == term.unit));
                if terms.sum.len() < 2 || repeated {
                    self.error(
                        format!("{pointer}/sum"),
                        "must have at least two lengths, each of its own unit",
                    );
                }
                if terms.sum.iter().any(|term| !term.value.is_finite()) {
                    self.error(format!("{pointer}/sum"), "must have finite numbers");
                }
            }
        }
    }

    /// A length of a shadow or a blur, which has no base for a percentage.
    pub(super) fn absolute_length_sum(
        &mut self,
        pointer: &str,
        length: &LengthSum,
        non_negative: bool,
    ) {
        self.length_sum(pointer, length, non_negative);
        if (length.terms().iter()).any(|term| term.unit == LengthUnit::Percent) {
            self.error(pointer.to_owned(), "must not be a percentage");
        }
    }
}

impl FeatureScan {
    pub(super) fn length_sum(&mut self, pointer: &str, length: &LengthSum) {
        if length.single().is_none() {
            self.mark(ReaderFeature::LengthSum, pointer);
        }
        for term in length.terms() {
            self.length(pointer, term);
        }
    }
}
