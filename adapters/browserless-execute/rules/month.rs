//! HTML Month state. Numeric values count whole months from January 1970.
//! https://html.spec.whatwg.org/multipage/input.html#month-state-(type=month)
//! https://html.spec.whatwg.org/multipage/input.html#dom-input-valueasnumber

const EPOCH: i32 = 1970;
const FIRST: i32 = (1 - EPOCH) * 12;
// September 275760 is the last month whose first day fits in a JS Date.
const LAST: i32 = (275_760 - EPOCH) * 12 + 8;

// HTML specifies whole months. Chromium first rounds the shortest decimal
// to 15 significant digits, then rounds half months away from zero. Only a
// fraction starting with 4 can cross the half-month boundary in that step.
fn rounded_offset(value: f64) -> i32 {
    let nearest = value.round() as i32;
    if !(FIRST..=LAST).contains(&nearest) || !(0.4..0.5).contains(&value.fract().abs()) {
        return nearest;
    }
    let decimal = value.abs().to_string();
    let (whole, fraction) = decimal.split_once('.').expect("fractional month");
    let places = 15 - whole.trim_start_matches('0').len();
    // Compare decimal digits directly. Converting the cutoff to a double
    // would move it for values such as 64.49999999999994.
    let cutoff = format!("4{}5", "9".repeat(places - 1));
    if fraction >= cutoff.as_str() {
        nearest + value.signum() as i32
    } else {
        nearest
    }
}

/// None requests a TypeError before any mutation. An empty string clears
/// the control, including when a finite offset has no representable month.
pub fn serialize(value: f64) -> Option<String> {
    if value.is_infinite() {
        return None;
    }
    if value.is_nan() {
        return Some(String::new());
    }
    let offset = rounded_offset(value);
    if !(FIRST..=LAST).contains(&offset) {
        return Some(String::new());
    }
    let year = EPOCH + offset.div_euclid(12);
    let month = 1 + offset.rem_euclid(12);
    Some(format!("{year:04}-{month:02}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_month_across_both_sides_of_the_epoch_round_trips() {
        for year in 1966..=1974 {
            for month in 1..=12 {
                let count = (year - 1970) * 12 + (month - 1);
                assert_eq!(
                    serialize(f64::from(count)),
                    Some(format!("{year}-{month:02}"))
                );
            }
        }
    }

    #[test]
    fn fractional_offsets_round_before_checking_the_year_and_month() {
        for (value, expected) in [
            (-23_628.5, ""),
            (-23_628.49, "0001-01"),
            (-22_441., "0099-12"),
            (-12.5, "1968-12"),
            (-12.49, "1969-01"),
            (-9.499_999_999_999_995, "1969-03"),
            ((-0.5_f64).next_up(), "1969-12"),
            (-0.499_999_999_999_999, "1970-01"),
            (-0., "1970-01"),
            (f64::from_bits(1), "1970-01"),
            (0.5, "1970-02"),
            (11.5, "1971-01"),
            (64.499_999_999_999_94, "1975-05"),
            (96_360., "10000-01"),
            (3_285_488.49, "275760-09"),
            (3_285_488.5, ""),
        ] {
            assert_eq!(serialize(value).as_deref(), Some(expected), "{value}");
        }
    }

    #[test]
    fn only_infinite_values_throw() {
        for value in [f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(serialize(value), None);
        }
        for value in [f64::NAN, f64::MIN, -23_629., 3_285_489., f64::MAX] {
            assert_eq!(serialize(value).as_deref(), Some(""));
        }
    }
}
