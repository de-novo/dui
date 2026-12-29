//! Independent short-step reference for the offline edge-stretch test.
//! Do not use the production solver or its sample reduction here.
use super::playback::platform_exp;
use std::cell::RefCell;
use std::f64::consts::E;

const SAMPLES: usize = 20_000;
const STRIDE: usize = 10;
const STEP: f64 = 1e-5;
const FREQUENCY: f64 = 24.657;
const RATIO: f64 = 0.98;

thread_local! {
    static REFERENCE: RefCell<Vec<f64>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn stretch_reference(mut distance: f64, mut speed: f64, length: f64) -> *const f64 {
    REFERENCE.with_borrow_mut(|samples| {
        samples.clear();
        for step in 0..SAMPLES * STRIDE {
            if step % STRIDE == 0 {
                samples.push(0.016 * (distance + 1. - platform_exp(-distance * E / 0.33)));
            }
            if speed < 0. && speed * length >= -200. && distance * length < 8. {
                distance = (distance - 200. / length * STEP).max(0.);
            } else {
                speed -= (FREQUENCY * FREQUENCY * distance + 2. * RATIO * FREQUENCY * speed) * STEP;
                distance += speed * STEP;
                if distance > 1. {
                    distance = 1.;
                    speed = 0.;
                }
            }
        }
        samples.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn stretch_index(time: f64) -> usize {
    let sample = time * 10000.;
    let base = sample.floor();
    let index = if sample - base >= 0.5 {
        base + 1.
    } else {
        base
    };
    if (0.0..SAMPLES as f64).contains(&index) {
        index as usize
    } else {
        SAMPLES
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn step_reference_reaches_rest_and_does_not_wrap() {
        stretch_reference(0., 26., 2000.);
        REFERENCE.with_borrow(|samples| {
            assert_eq!(samples.len(), SAMPLES);
            assert_eq!(samples[0], 0.);
            assert!(samples[100] > 0.);
            assert_eq!(samples[SAMPLES - 1], 0.);
        });
        assert_eq!(stretch_index(0.00005), 1);
        assert_eq!(stretch_index(-0.1), SAMPLES);
        assert_eq!(stretch_index(2.), SAMPLES);
    }
}
