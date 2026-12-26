//! AppKit measurements on macOS 26.5. A plain table includes a trailing
//! gap. Other styles reserve space at the sides instead.
use super::{F, Failure, Read, args, get, named, present, word};

pub(super) struct Column<'a> {
    pub index: usize,
    pub view: &'a F,
    pub width: f64,
    pub initial: f64,
}

impl Column<'_> {
    fn limited(&self, wanted: f64) -> f64 {
        let given = args(self.view);
        wanted
            .max(given.at("minWidth").number().unwrap_or(10.))
            .min(given.at("maxWidth").number().unwrap_or(f64::INFINITY))
    }
    fn take(&mut self, share: f64, left: &mut f64) {
        let next = self.limited(self.width + share);
        *left -= next - self.width;
        self.width = next;
    }
}

fn half(n: f64) -> f64 {
    (2. * n + 0.5).floor() / 2.
}

// Saturate columns at their limits before rounding the remaining shares.
// The last open column receives only what rounding has left.
fn uniform(columns: &mut [Column<'_>], mut left: f64) {
    let mut open = columns.iter_mut().collect::<Vec<_>>();
    while !open.is_empty() {
        let share = left / open.len() as f64;
        let count = open.len();
        open.retain_mut(|col| {
            let wanted = col.width + share;
            if col.limited(wanted) == wanted {
                return true;
            }
            col.take(share, &mut left);
            false
        });
        if open.len() != count {
            continue;
        }
        let step = half(share);
        for col in open {
            let width = half(col.width + if step.abs() < left.abs() { step } else { left });
            left -= width - col.width;
            col.width = width;
        }
        break;
    }
}

pub(super) fn resize(cols: &mut [Column<'_>], given: &F, rule: &F) -> Read {
    let Some(frame) = named(given, rule, "frame").filter(|_| !cols.is_empty()) else {
        return Ok(());
    };
    let table = frame
        .items()
        .iter()
        .rev()
        .nth(1)
        .unwrap_or(frame.at("width"))
        .number()
        .ok_or(Failure::Width)?;
    let style = get(given, rule, "style");
    let sides = match word(style) {
        "automatic" | "inset" | "sourceList" => 32.,
        "fullWidth" => 12.,
        "plain" => 0.,
        _ if !present(style) => 32.,
        _ => return Err(Failure::Width),
    };
    let gap = get(given, rule, "spacing");
    let spacing = gap
        .at("width")
        .number()
        .or_else(|| gap.items().first()?.number())
        .unwrap_or(17.);
    let gaps = if word(style) == "plain" {
        cols.len()
    } else {
        cols.len() - 1
    };
    let mut left =
        table - sides - gaps as f64 * spacing - cols.iter().map(|c| c.width).sum::<f64>();
    let by = get(given, rule, "by");
    match word(by) {
        "noColumnAutoresizing" => (),
        "uniformColumnAutoresizingStyle" => uniform(cols, left),
        "sequentialColumnAutoresizingStyle" => {
            for c in cols.iter_mut().rev() {
                c.take(left, &mut left)
            }
        }
        "reverseSequentialColumnAutoresizingStyle" => {
            for c in cols.iter_mut() {
                c.take(left, &mut left)
            }
        }
        "firstColumnOnlyAutoresizingStyle" => cols[0].take(left, &mut left),
        "lastColumnOnlyAutoresizingStyle" => cols[cols.len() - 1].take(left, &mut left),
        _ if !present(by) => cols[cols.len() - 1].take(left, &mut left),
        _ => return Err(Failure::Width),
    }
    Ok(())
}
