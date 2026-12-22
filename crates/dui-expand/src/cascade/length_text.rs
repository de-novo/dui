//! CSS text of a length that may add several units, and of the position that uses one.

use dui_core::source_model as sm;

use super::css_length_text;

/// One length as it is; several added up in one `calc()`.
pub(super) fn length_sum(length: &sm::LengthSum) -> String {
    match length.single() {
        Some(only) => css_length_text(only),
        None => calculation(length.terms()),
    }
}

/// One axis of a `<position>`: its share of the free space, and the offset from there.
pub(super) fn position_axis(axis: &sm::FillAxisPosition) -> String {
    let share = sm::Length {
        value: axis.alignment * 100.0,
        unit: sm::LengthUnit::Percent,
    };
    match &axis.offset {
        None => css_length_text(&share),
        Some(offset) if axis.alignment == 0.0 => length_sum(offset),
        Some(offset) => {
            let mut terms = vec![share];
            terms.extend(offset.terms().iter().cloned());
            calculation(&terms)
        }
    }
}

fn calculation(terms: &[sm::Length]) -> String {
    let mut text = String::new();
    for term in terms {
        if text.is_empty() {
            text.push_str(&css_length_text(term));
            continue;
        }
        text.push_str(if term.value < 0.0 { " - " } else { " + " });
        text.push_str(&css_length_text(&sm::Length {
            value: term.value.abs(),
            unit: term.unit,
        }));
    }
    format!("calc({text})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn length(value: f64, unit: sm::LengthUnit) -> sm::Length {
        sm::Length { value, unit }
    }

    #[test]
    fn a_sum_is_a_calculation_and_one_length_is_not() {
        let px = length(-4.0, sm::LengthUnit::Px);
        assert_eq!(length_sum(&px.clone().into()), "-4px");
        let sum = sm::LengthSum::of([length(50.0, sm::LengthUnit::Percent), px]);
        assert_eq!(length_sum(&sum), "calc(50% - 4px)");
        let axis = |alignment| sm::FillAxisPosition {
            alignment,
            offset: Some(sum.clone()),
        };
        assert_eq!(position_axis(&axis(0.0)), "calc(50% - 4px)");
        assert_eq!(position_axis(&axis(1.0)), "calc(100% + 50% - 4px)");
    }
}
