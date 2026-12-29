//! Size deltas follow the variant's regular rule. Ordinary AppKit button
//! geometry is inherited unless the hosted bezel changes its height.
use super::*;
const HOSTED: &str = "variant:swiftui";
fn variants(flag: &str, style: impl FnMut(&'static str) -> Read<F>) -> Read<F> {
    let styles = sized(style)?;
    let mut rules = vec![condition(&[flag], styles.regular)];
    for (size, entry) in styles.changed.iter().zip(styles.entries) {
        rules.push(condition(
            &[flag, &format!("size:{}", crate::marks::size_name(size))],
            entry.at("style").clone(),
        ));
    }
    Ok(F::List(rules))
}
pub(crate) fn capsule(f: &impl Measurements) -> Read<F> {
    variants("has:capsule", |size| {
        let case = f.case(
            &format!("button-capsule-{size}"),
            &["geometry/frame", "cell"],
        )?;
        let height = value(frame(&case), "height")?;
        let title = case.at("cell").at("titleRect");
        let below = height - 2. * value(title, "y")? - value(title, "height")?;
        let usual = f.case(&format!("button-{size}"), &["geometry/frame"])?;
        let mut style = F::object([("borderRadius", number(height / 2.))]);
        if height != value(frame(&usual), "height")? {
            style.put("height", number(height));
            let padding =
                (value(case.at("cell").at("cellSize"), "width")? - value(title, "width")?) / 2.;
            style.put("paddingX", number(round(padding)));
            style.put("paddingTop", number((-below).max(0.)));
            style.put("paddingBottom", number(below.max(0.)));
        }
        Ok(style)
    })
}
pub(crate) fn arrowless(f: &impl Measurements) -> Read<F> {
    variants("has:no-arrow", |size| {
        let case = f.case(
            &format!("drop-down-list-no-arrow-{size}"),
            &["geometry/frame", "cell"],
        )?;
        let title = case.at("cell").at("titleRect");
        let space = value(case.at("cell").at("cellSize"), "width")?
            - value(title, "x")?
            - value(title, "width")?;
        Ok(F::object([
            ("height", frame(&case).at("height").clone()),
            ("paddingEnd", number(round(space))),
        ]))
    })
}
fn fitting(f: &impl Measurements, id: &str, axis: &str) -> Read<f64> {
    let case = f.case(id, &["geometry/fittingSize"])?;
    value(case.at("geometry").at("fittingSize"), axis)
}
fn toggle_id(size: &str) -> String {
    format!("toggle-button.swiftui-off-swiftui-{size}")
}
pub(crate) fn heights(f: &impl Measurements) -> Read<F> {
    variants(HOSTED, |size| {
        Ok(F::object([(
            "height",
            number(fitting(f, &toggle_id(size), "height")?),
        )]))
    })
}
pub(crate) fn gap(f: &impl Measurements, id: &str, size: &str, width: f64) -> Read<f64> {
    let room = fitting(f, id, "width")?;
    let button = f.case(&format!("toggle-button-{size}"), &["cell"])?;
    let cell = button.at("cell");
    let padding = value(cell.at("cellSize"), "width")? - value(cell.at("titleRect"), "width")?;
    let words = fitting(f, &toggle_id(size), "width")? - padding;
    Ok(round(room - words - width))
}
pub(crate) fn checkbox(f: &impl Measurements) -> Read<F> {
    let id = |size: &str| format!("checkbox.swiftui-swiftui-{size}-checked");
    let rows = variants(HOSTED, |size| {
        let height = fitting(f, &id(size), "height")?;
        let base = f.case(&format!("checkbox-{size}"), &["cell/imageRect"])?;
        let width = value(base.at("cell").at("imageRect"), "width")?;
        Ok(F::object([
            ("height", number(height)),
            ("gap", number(gap(f, &id(size), size, width)?)),
        ]))
    })?;
    let boxes = variants(HOSTED, |size| {
        let id = id(size);
        let case = f.case(&id, &["scenes/light/measured/shape"])?;
        Ok(F::object([(
            "marginTop",
            number(round(value(probe(&case, &id, "shape")?, "y")?)),
        )]))
    })?;
    Ok(F::object([("row", rows), ("box", boxes)]))
}
fn paint(fill: &str, ink: &str) -> F {
    F::object([("background", text(fill)), ("color", text(ink))])
}
pub(crate) fn tinted(f: &impl Measurements) -> Read<F> {
    let mut rules = Vec::new();
    for (state, suffix, usual, ink) in [
        ("", "", "$buttonFill", "$controlText"),
        ("pressed", "Pressed", "$buttonPressed", "$controlText"),
        (
            "disabled",
            "Disabled",
            "$buttonDisabled",
            "$disabledControlText",
        ),
    ] {
        let mut flags = vec!["variant:tinted"];
        let mut id = String::from("button.tinted-regular");
        if !state.is_empty() {
            flags.push(state);
            id.push('-');
            id.push_str(state);
        }
        let color = |token: &str, key: &str| {
            f.panel_color(&format!("tinted{token}{suffix}"), &id, key, None, false)
        };
        rules.push(condition(
            &flags,
            paint(&color("Fill", "fill")?, &color("Ink", "wordColor")?),
        ));
        flags.push("inactive");
        rules.push(condition(&flags, paint(usual, ink)));
    }
    Ok(F::List(rules))
}
pub(crate) fn hover() -> F {
    list([
        condition(
            &["has:hover-border", "!pressed", "!hovered"],
            paint("#00000000", "$secondaryLabel"),
        ),
        condition(
            &["has:hover-border", "disabled"],
            paint("#00000000", "$tertiaryLabel"),
        ),
    ])
}
