//! Finite CSS animation deadlines from computed longhands. The animation-name
//! list sets the length. Shorter timing lists repeat independently (CSS Animations §3).
use super::{VALUES, effects::playback::dui_animation_end, moments::HORIZON_MS, utf16};

fn milliseconds(text: &str) -> Option<f64> {
    if let Some(ms) = text.strip_suffix("ms") {
        ms.parse().ok()
    } else {
        Some(text.strip_suffix('s')?.parse::<f64>().ok()? * 1000.)
    }
}

// Some CSSOMs expose a multi-animation delay only in the serialized
// shorthand. Commas in easing functions do not separate tracks.
fn shorthand_delays(text: &str) -> String {
    let mut depth = 0usize;
    text.split(|ch| {
        match ch {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' => return depth == 0,
            _ => {}
        }
        false
    })
    .map(|entry| {
        entry
            .split_ascii_whitespace()
            .filter(|word| milliseconds(word).is_some())
            .nth(1)
            .unwrap_or("0s")
    })
    .collect::<Vec<_>>()
    .join(",")
}

fn deadlines(input: &str, output: &mut [f64]) -> usize {
    let mut fields = input.split('\x00');
    let Some(names) = fields.next() else { return 0 };
    let duration = fields.next().unwrap_or_default();
    let delay = fields.next().unwrap_or_default();
    let derived = delay.strip_prefix('@').map(shorthand_delays);
    let mut durations = duration.split(',').map(str::trim).cycle();
    let mut delays = derived
        .as_deref()
        .unwrap_or(delay)
        .split(',')
        .map(str::trim)
        .cycle();
    let mut counts = fields
        .next()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .cycle();
    let mut states = fields
        .next()
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .cycle();
    if fields.clone().next() == Some("contents") {
        return 0;
    }
    if fields.any(|display| display == "none") {
        return 0;
    }
    let mut kept = 0;
    for (index, name) in names.split(',').take(output.len() / 3).enumerate() {
        let time = |s: &str| {
            if s.is_empty() {
                Some(0.)
            } else {
                milliseconds(s)
            }
        };
        let duration = durations.next().and_then(time);
        let delay = delays.next().and_then(time);
        let count = counts.next().and_then(|s| {
            if s.is_empty() {
                Some(1.)
            } else {
                s.parse::<f64>().ok()
            }
        });
        let running = matches!(states.next(), Some("running" | ""));
        let (Some(duration), Some(delay), Some(count)) = (duration, delay, count) else {
            continue;
        };
        if !running
            || matches!(name.trim(), "" | "none")
            || !count.is_finite()
            || !delay.is_finite()
        {
            continue;
        }
        let end = dui_animation_end(duration, count, delay, 0.);
        if (0. ..=f64::from(HORIZON_MS)).contains(&end) {
            output[kept..kept + 3].copy_from_slice(&[index as f64, end, duration * count / 1000.]);
            kept += 3;
        }
    }
    kept
}

/// Return triples of name index, virtual delay in ms and elapsed seconds.
#[unsafe(no_mangle)]
pub extern "C" fn dui_css_animation_ends() -> usize {
    utf16::read(|units| {
        let Ok(text) = String::from_utf16(units) else {
            return 0;
        };
        VALUES.with_borrow_mut(|out| deadlines(&text, &mut out[..]))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn independent_lists_keep_positions_and_exclude_indefinite_tracks() {
        assert_eq!(
            shorthand_delays("0.2s cubic-bezier(0, 0, 1, 1) -0.1s fade, 50ms 20ms shrink"),
            "-0.1s,20ms"
        );
        let mut result = [0.; 24];
        let n = deadlines(
            "a,b,none,d,e,f\x00.2s,80ms\x00-20ms,10ms\x001.5,infinite,1\x00running,paused,running,running\x00block",
            &mut result,
        );
        assert_eq!(&result[..n], &[0., 280., 0.3, 3., 130., 0.12]);
        for facts in [
            "a\x001s\x000s\x001\x00running\x00block\x00none",
            "a\x00bad",
            "a\x0020s",
            "a\x001s\x00\x00infinite",
        ] {
            assert_eq!(deadlines(facts, &mut result), 0);
        }
    }
}
