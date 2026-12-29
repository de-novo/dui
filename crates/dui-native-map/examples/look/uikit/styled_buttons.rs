//! The button styles of SwiftUI that no configuration of UIButton has, and the toggle that looks
//! like a button. They have the sizes of the configurations; their colors do not change with the
//! window.
use super::*;

/// The styles that are a title and nothing around it.
const BARE: [&str; 2] = ["borderless", "undecorated"];
const WORDS: &str = "words.label";
/// The sizes other than the medium one.
const SIZES: [&str; 2] = ["small", "large"];

/// The color of the words of a case that stand on the window.
fn bare(f: &Facts, token: &str, id: &str) -> Read<F> {
    Ok(obj! { color: f.color_of(token, id, WORDS)? })
}
/// The same for words in the tint.
fn accent(f: &Facts, token: &str, id: &str) -> Read<F> {
    Ok(obj! { color: tinted_of(f, token, id, WORDS)? })
}

/// The corner of the rounded rectangle an application can ask for. What a corner cuts off grows
/// with the square of its radius, and one case has a radius that is given.
fn rectangles(f: &Facts) -> Read<Vec<F>> {
    let cut = |example: &str| {
        let shape = f.probe(&format!("button.bordered-accent.{example}"), "shape")?;
        Ok::<_, String>(shape.n("width")? * shape.n("height")? - shape.n("area")?)
    };
    let radius = f
        .of("button.bordered-accent.radius")?
        .at("numbers")
        .n("radius")?;
    let given = cut("radius")?;
    let corner = |size: &str| {
        Ok::<_, String>(nearest(
            radius * (cut(&format!("rectangle-{size}"))? / given).sqrt(),
        ))
    };
    let mut out = vec![rule(
        ["has:rectangle"],
        obj! { borderRadius: corner("medium")?, _: continuous() },
    )];
    for size in SIZES {
        out.push(rule(
            arr!["has:rectangle", format!("size:{size}")],
            obj! { borderRadius: corner(size)? },
        ));
    }
    out.push(rule(
        ["has:rectangle", "has:radius"],
        obj! { borderRadius: obj! { times: "radius", dp: 1 } },
    ));
    Ok(out)
}

/// The box of a style that is only a title: the line of its words. Its font is the one of the
/// size, or stays the medium one where a size changes nothing.
fn titles(f: &Facts) -> Read<Vec<F>> {
    let at = |variant: &str, size: &str| {
        if size == "medium" {
            format!("button.{variant}")
        } else {
            format!("button.{variant}.{size}")
        }
    };
    let line = |variant: &str, size: &str| {
        let own = f.frame(&at(variant, size))?;
        let same = own.width == f.frame(&at(variant, "medium"))?.width;
        let font = buttons::box_of(f, if same { "medium" } else { size })?.n("fontSize")?;
        Ok::<_, String>(obj! { minHeight: own.height, fontSize: font })
    };
    let none =
        obj! { paddingTop: 0, paddingBottom: 0, paddingStart: 0, paddingEnd: 0, borderRadius: 0 };
    let medium = obj! { _: line("borderless", "medium")?, _: none };
    let mut out = vec![rule([format!("variant:{}", BARE.join("|"))], medium)];
    for variant in BARE {
        for size in SIZES {
            out.push(rule(
                [format!("variant:{variant}"), format!("size:{size}")],
                line(variant, size)?,
            ));
        }
    }
    Ok(out)
}

/// The rows of the button's bezel for these styles.
pub(super) fn rows(f: &Facts) -> Read<Vec<F>> {
    let (bordered, prominent) = ("button.bordered-accent", "button.prominent");
    let gray = f.color("styledFill", bordered, "fill")?;
    let mut out = titles(f)?;
    out.push(rule(["variant:undecorated"], obj! { color: "$label" }));
    out.push(rule(
        ["variant:undecorated", "disabled"],
        bare(f, "undecoratedTitleDisabled", "button.undecorated-disabled")?,
    ));
    out.push(rule(
        ["variant:borderless"],
        accent(f, "borderlessTitle", "button.borderless")?,
    ));
    let fill = apart(f, "borderedAccentFill", bordered, "fill")?;
    out.push(rule(
        ["variant:bordered-accent"],
        obj! { background: fill, _: accent(f, "borderedAccentTitle", bordered)? },
    ));
    out.push(rule(
        ["variant:prominent"],
        obj! { background: tinted(f, "prominentFill", prominent, "fill")?, color: "#ffffff" },
    ));
    out.push(rule(
        ["variant:borderless|bordered-accent", "has:destructive"],
        bare(f, "destructiveTitle", "button.borderless.destructive")?,
    ));
    let destructive = f.color("destructiveFill", "button.prominent.destructive", "fill")?;
    out.push(rule(
        ["variant:prominent", "has:destructive"],
        obj! { background: destructive },
    ));
    out.push(rule(
        ["variant:borderless", "disabled"],
        bare(f, "borderlessTitleDisabled", "button.borderless-disabled")?,
    ));
    let off = &format!("{bordered}-disabled");
    let words = f.color_over("styledTitleDisabled", off, WORDS, &pair(f, off, "fill")?)?;
    out.push(rule(
        ["variant:bordered-accent|prominent", "disabled"],
        obj! { background: gray, color: words },
    ));
    out.extend(rectangles(f)?);
    Ok(out)
}
pub(super) fn open() -> F {
    unmeasured(
        "A button of SwiftUI while it is touched",
        &[
            "variant:borderless|undecorated|bordered-accent|prominent",
            "pressed",
        ],
    )
}

/// A toggle that looks like a button: filled with a pale tint while it is on.
pub(super) fn toggle(f: &Facts) -> Read<F> {
    let title = accent(f, "toggleTitle", "toggle-button")?;
    let mut when = Vec::new();
    for size in SIZES {
        when.push(rule([format!("size:{size}")], buttons::box_of(f, size)?));
    }
    when.push(rule(
        ["checked"],
        obj! { background: tinted(f, "toggleFill", "toggle-button-checked", "fill")? },
    ));
    when.push(rule(
        ["disabled"],
        bare(f, "toggleTitleDisabled", "toggle-button-disabled")?,
    ));
    let root = obj! {
        name: "bezel",
        source: "catalyst",
        style: obj! { alignItems: "center", justifyContent: "center", _: buttons::box_of(f, "medium")?, _: title },
        when: when,
        parts: [obj! { name: "icon", slot: "icon" }, line("label", obj! {})],
    };
    Ok(
        obj! { source: "toggleButton", open: [unmeasured("A toggle button while it is touched", &["pressed"])], root: root },
    )
}
