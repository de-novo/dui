use super::*;
const APPKIT: &str = "appkit-values-stripes";

fn model_check(model: &Value, state: &str) -> Result<()> {
    let table = &model["components"][0]["root"]["children"][0]["children"][0];
    resolved(table)?;
    let values: Vec<_> = array(&table["style"])?
        .iter()
        .filter(|d| d["property"] == "rowStripeColor")
        .map(|d| &d["value"])
        .collect();
    let on = json!({"kind":"keyword","value":"auto"});
    let off = json!({"kind":"keyword","value":"none"});
    let expected = match state {
        "on" => vec![&on],
        "reset" => vec![&on, &off],
        _ => vec![&off],
    };
    require(
        values == expected,
        format!("{state}: unexpected stripe declarations"),
    )
}

struct Bands {
    width: f64,
    height: f64,
    rows: Vec<(f64, f64)>,
}

impl Bands {
    fn read(sample: &Value) -> Result<Self> {
        let mut rows = vec![];
        for child in array(&sample["root"]["children"])? {
            let frame = &child["facts"][0][1];
            rows.push((
                number(&frame["y"]["value"])?,
                number(&frame["height"]["value"])?,
            ));
        }
        require(!rows.is_empty(), "missing measured rows")?;
        Ok(Self {
            width: number(&sample["size"][0])?,
            height: number(&sample["size"][1])?,
            rows,
        })
    }

    fn check(&self, mask: &[u8], width: usize, scale: usize, full: bool) -> Result<()> {
        for (index, (y, h)) in self.rows.iter().enumerate() {
            let middle = ((8. + y + h / 2.) * scale as f64).floor() as usize;
            require(
                mask.get(middle * width + width / 2) == Some(&((index % 2) as u8)),
                format!("wrong stripe at row {index}"),
            )?;
        }
        if !full {
            return Ok(());
        }
        let pitch = self.rows[0].1;
        require(
            self.rows.len() >= 3
                && pitch > 0.
                && self
                    .rows
                    .iter()
                    .enumerate()
                    .all(|(i, &(y, h))| y == i as f64 * pitch && h == pitch),
            "invalid stripe pitch",
        )?;
        let mut wrong = 0;
        for (y, row) in mask.chunks_exact(width).enumerate() {
            let top = y as f64 / scale as f64 - 8.;
            let stripe = top >= 0. && top < self.height && (top / pitch).floor() % 2. == 1.;
            for (x, &mark) in row.iter().enumerate() {
                let inside = x >= 8 * scale && (x as f64) < (8. + self.width) * scale as f64;
                wrong += usize::from(mark != u8::from(stripe && inside));
            }
        }
        require(
            wrong == 0,
            format!("{wrong} pixels outside the expected band pattern"),
        )
    }
}

fn scene(s: &Scene, host: &str, width: usize, cases: &Value, rows: &Value) -> Result<bool> {
    let scale = s.scale;
    let theme = s.theme;
    let id = |state: &str| format!("{width}-{theme}-{state}");
    let bands = Bands::read(&cases[id("on")])?;
    let &(y, h) = bands.rows.last().ok_or("missing row")?;
    let end = (8. + y + h) * scale as f64;
    let compare = |label: &str, a: &Image, b: &Image, verdict: &str| -> Result<Vec<u8>> {
        let mask = a.changes(b)?;
        let rgb = picture::count(&mask);
        let beyond = picture::count(
            mask.get((end * a.width as f64) as usize..)
                .unwrap_or_default(),
        );
        let alpha = a.alpha_changes(b);
        println!("{host}\t{width}\t{theme}\t{scale}\t{label}\t{rgb}\t{alpha}\t{beyond}\t{verdict}");
        require(alpha == 0, "stripe alpha mismatch")?;
        Ok(mask)
    };
    let appkit = host == APPKIT;
    let mut different = false;
    let mut pairs = vec![];
    for state in ["on", "off", "reset"]
        .into_iter()
        .take(if appkit { 3 } else { 2 })
    {
        let name = id(state);
        let r = row(rows, &name)?;
        let native = Image::read(s.native(&name))?;
        let drawn = Image::read(s.drawn(&name))?;
        native.dimensions(width * scale, if width == 390 { 844 } else { 920 } * scale)?;
        require(
            cases[&name]["alternating"] == (state == "on"),
            format!("{name}: alternating"),
        )?;
        model_check(&s.model(&name)?, state)?;
        let verdict = string(&r["verdict"])?;
        let mask = compare(&format!("{state} GPUI vs host"), &drawn, &native, verdict)?;
        require(
            picture::count(&mask) as f64 == number(&r["pixels"])?,
            format!("{name}: pixel count mismatch"),
        )?;
        different |= verdict != "equal";
        pairs.push([native, drawn]);
    }
    for (i, label) in ["host", "GPUI"].iter().enumerate() {
        let mask = compare(
            &format!("on vs off {label}"),
            &pairs[0][i],
            &pairs[1][i],
            "control",
        )?;
        require(picture::count(&mask) > 8, "no stripe effect")?;
        bands.check(&mask, width * scale, scale, appkit)?;
    }
    if appkit {
        for (i, label) in ["host", "GPUI"].iter().enumerate() {
            require(
                picture::count(&compare(
                    &format!("reset vs off {label}"),
                    &pairs[2][i],
                    &pairs[1][i],
                    "control",
                )?) == 0,
                "reset differs from off",
            )?;
        }
        let expected = without(&s.model(&id("reset"))?, "style.rowStripeColor=none")?;
        let other = Image::read(redraw(s.dir, &expected)?)?;
        require(
            picture::count(&compare(
                "without reset vs on host",
                &other,
                &pairs[0][0],
                "control",
            )?) == 0,
            "reset omission differs from on",
        )?;
        require(
            picture::count(&compare(
                "without reset vs reset host",
                &other,
                &pairs[2][0],
                "control",
            )?) > 8,
            "reset has no effect",
        )?;
    }
    Ok(different)
}

pub(super) fn check(runs: &Path, host: &str) -> Result<bool> {
    require(
        matches!(host, APPKIT | "swiftui-stripes"),
        "expected a table host",
    )?;
    let source = runs.join(host);
    let actual = measured(&source, host)?;
    println!("host\twidth\tscene\tscale\tcomparison\tRGB>2\talpha\tRGB>2 after rows\tverdict");
    let mut different = false;
    for width in [390, 1440] {
        for theme in ["light", "dark"] {
            for scale in [1, 2] {
                let dir = runs.join(format!("{host}-{scale}x"));
                let rows = read(runs.join(format!("{host}-{scale}.json")))?;
                different |= scene(
                    &Scene {
                        source: &source,
                        dir: &dir,
                        theme,
                        scale,
                    },
                    host,
                    width,
                    &actual["cases"],
                    &rows,
                )?;
            }
        }
    }
    Ok(different)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn row_centers_do_not_prove_margins_or_continuation() -> Result<()> {
        let bands = Bands {
            width: 4.,
            height: 8.,
            rows: vec![(0., 2.), (2., 2.), (4., 2.)],
        };
        let mut mask = vec![0; 20 * 24];
        for y in [10, 11, 14, 15] {
            mask[y * 20 + 8..y * 20 + 12].fill(1)
        }
        bands.check(&mask, 20, 1, true)?;
        for pixel in [10 * 20 + 7, 14 * 20 + 9] {
            mask[pixel] ^= 1;
            bands.check(&mask, 20, 1, false)?;
            assert!(bands.check(&mask, 20, 1, true).is_err());
            mask[pixel] ^= 1;
        }
        mask[11 * 20 + 10] = 0;
        assert!(bands.check(&mask, 20, 1, false).is_err());
        Ok(())
    }
}
