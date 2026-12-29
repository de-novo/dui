//! The host records text frames four points below the row top and two above its bottom.
use super::*;

pub(super) struct Place {
    pub variant: &'static str,
    pub id: &'static str,
    pub border: f64,
    pub above: f64,
    pub row: f64,
    pub header: f64,
    pub gap: f64,
    pub after_first: f64,
}
impl Place {
    fn read(f: &impl Measurements, variant: &'static str, id: &'static str) -> Read<Self> {
        let border = if id == "list.bordered" {
            metric(&sample(f, id, "border")?, "height")?
        } else {
            0.
        };
        let rows = f.case(id, &["parts/labels"])?;
        let headers = f.case(&format!("{id}-headers"), &["parts/labels"])?;
        let get = |case: &F, i: usize| -> Read<(f64, f64)> {
            let frame = case
                .at("parts")
                .at("labels")
                .items()
                .get(i)
                .ok_or_else(|| format!("missing label {i} in {id}"))?
                .at("frame");
            Ok((value(frame, "y")? - 4., value(frame, "height")? + 6.))
        };
        let (top, row) = get(&rows, 0)?;
        let (first, height) = get(&headers, 0)?;
        let (end, last) = get(&headers, 2)?;
        let (next, header) = get(&headers, 3)?;
        Ok(Self {
            variant,
            id,
            border,
            above: top - border,
            row,
            header,
            gap: next - end - last,
            after_first: get(&headers, 1)?.0 - first - height,
        })
    }
    pub fn sides(&self, f: &impl Measurements, header: bool) -> Read<(f64, f64)> {
        let line = if header {
            sample(f, &format!("{}-headers", self.id), "headerLine")?
        } else {
            sample(f, self.id, "line")?
        };
        let x = metric(&line, "x")?;
        Ok((
            x - self.border,
            round(width(f, self.id)? - x - metric(&line, "width")? - self.border),
        ))
    }
}
fn width(f: &impl Measurements, id: &str) -> Read<f64> {
    value(frame(&f.case(id, &["geometry/frame"])?), "width")
}

pub(super) struct Layout {
    pub places: [Place; 4],
}
impl Layout {
    pub fn read(f: &impl Measurements) -> Read<Self> {
        Ok(Self {
            places: [
                Place::read(f, "variant:inset", "list")?,
                Place::read(f, "variant:plain", "list.plain")?,
                Place::read(f, SIDEBAR, "list.sidebar")?,
                Place::read(f, "variant:bordered", "list.bordered")?,
            ],
        })
    }
    pub fn row_end(&self, f: &impl Measurements, place: &Place) -> Read<f64> {
        let room = |id: &str| -> Read<f64> {
            let m = sample(f, &format!("{id}-ends"), "end")?;
            Ok(width(f, id)? - metric(&m, "x")? - metric(&m, "width")?)
        };
        Ok(
            nearest(room(place.id)? - room("list")?) + self.places[0].sides(f, false)?.1
                - place.border,
        )
    }
    // Omit unchanged overrides without collapsing the order of the remaining variants.
    pub fn styles(&self, skip_sidebar: bool, of: impl Fn(&Place) -> Read<F>) -> Read<Styles> {
        let base = of(&self.places[0])?;
        let mut when = Vec::new();
        for place in &self.places[1..] {
            if skip_sidebar && place.variant == SIDEBAR {
                continue;
            }
            let style = of(place)?;
            if style != base {
                when.push(condition(&[place.variant], style));
            }
        }
        Ok(Styles { base, when })
    }
    pub fn margin(&self, tests: &[&str], of: impl Fn(&Place) -> f64) -> Read<Vec<F>> {
        Ok(self
            .styles(false, |p| Ok(F::object([("marginTop", number(of(p)))])))?
            .under(tests))
    }
}
pub(super) struct Styles {
    pub base: F,
    pub when: Vec<F>,
}
impl Styles {
    pub fn under(self, tests: &[&str]) -> Vec<F> {
        let mut out = vec![condition(tests, self.base)];
        for mut entry in self.when {
            let mut flags = words(tests).items().to_vec();
            flags.extend_from_slice(entry.at("if").items());
            entry.put("if", F::List(flags));
            out.push(entry);
        }
        out
    }
}
