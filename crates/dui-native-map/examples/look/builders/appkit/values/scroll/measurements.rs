use super::*;

pub(super) fn check(f: &impl Measurements) -> Read<(f64, f64)> {
    let id = "scrollbar.legacy-least-regular";
    let least = metric(
        probe(&f.case(id, &["scenes/light/measured/knob"])?, id, "knob")?,
        "height",
    )?;
    let case = f.case(REGULAR, &["parts/knob", "parts/knobSlot", "numbers"])?;
    let knob = case.at("parts").at("knob");
    let slot = case.at("parts").at("knobSlot");
    let numbers = case.at("numbers");
    let y = value(slot, "y")?;
    let height = value(slot, "height")?;
    let length = value(knob, "height")?;
    if (value(numbers, "extent")? * height).floor() != length
        || round(value(knob, "y")? - y) != round((height - length) * value(numbers, "value")?)
    {
        return Err("the knob is not where its share and value put it".into());
    }
    for style in ["legacy", "overlay"] {
        let read = |suffix: &str| {
            f.case(
                &format!("scrollbar.{style}-{suffix}regular"),
                &["parts/knobSlot"],
            )
            .map(|case| case.at("parts").at("knobSlot").clone())
        };
        let down = read("")?;
        let across = read("across-")?;
        if value(&across, "y")? != value(&down, "x")?
            || value(&across, "height")? != value(&down, "width")?
        {
            return Err(format!(
                "the {style} scroller that runs across is no turned one"
            ));
        }
    }
    Ok((y, least))
}

fn seen(f: &impl Measurements, id: &str, part: &str, scheme: &str) -> Read<f64> {
    let case = f.case(id, &[&format!("scenes/{scheme}/measured/{part}")])?;
    let color = case
        .at("scenes")
        .at(scheme)
        .at("measured")
        .at(part)
        .at("color")
        .text()
        .ok_or_else(|| format!("{id} has no {part} in {scheme}"))?;
    Ok(f64::from(channels(color)[0]))
}

pub(super) fn colors(f: &impl Measurements, window: [String; 2]) -> Read<()> {
    let [light, dark] = window.map(|c| f64::from(channels(&c)[0]));
    let share = |part: &str, scheme: &str| -> Read<f64> {
        let (ground, ink) = if scheme == "light" {
            (light, 0.)
        } else {
            (dark, 255.)
        };
        Ok((seen(f, REGULAR, part, scheme)? - ground) / (ink - ground))
    };
    let on = seen(f, "scrollbar.legacy-dark-knob-regular", "knob", "dark")?;
    if (dark * (1. - share("knob", "light")?) - on).abs() > 1. {
        return Err("the dark knob is another one on a dark ground".into());
    }
    for (part, token) in [("knob", "scrollKnob"), ("slot", "scrollSlot")] {
        let light = format!("#000000{}", crate::paint::hex_byte(share(part, "light")?));
        let dark = format!("#ffffff{}", crate::paint::hex_byte(share(part, "dark")?));
        for (suffix, a, b) in [
            ("", &light, &dark),
            ("Dark", &light, &light),
            ("Light", &dark, &dark),
        ] {
            f.add(
                &format!("{token}{suffix}"),
                F::object([
                    ("light", text(a)),
                    ("dark", text(b)),
                    ("source", text("measured")),
                ]),
            )?;
        }
    }
    Ok(())
}
