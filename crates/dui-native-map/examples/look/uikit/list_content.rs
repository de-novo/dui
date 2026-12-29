//! The looks that UIKit names for the content of a row (UIListContentConfiguration) and for its
//! ground (UIBackgroundConfiguration). The converter says each as a number of the row:
//! `content-header` for `header()`, `background-clear` for `clear()`. The host draws each content
//! alone and with a picture and a second text. UIKit answers for the room around and between the
//! parts, the labels for their fonts and colors.
use super::*;

const FAMILIES: [&str; 16] = [
    "cell",
    "subtitle-cell",
    "value-cell",
    "sidebar-cell",
    "sidebar-subtitle-cell",
    "accompanied-sidebar-cell",
    "accompanied-sidebar-subtitle-cell",
    "sidebar-header",
    "header",
    "footer",
    "plain-header",
    "plain-footer",
    "grouped-header",
    "grouped-footer",
    "prominent-inset-grouped-header",
    "extra-prominent-inset-grouped-header",
];
/// The rows with one text beside the other: a value, unless the application says otherwise.
const BESIDE: [&[&str]; 2] = [
    &["has:side-by-side"],
    &["has:content-value-cell", "!has:stacked"],
];

/// The cases that show a content alone, and with the second text under the first. The plain
/// contents had names before the others.
fn cases_of(family: &str) -> (String, String) {
    let own = format!("list-row.{family}");
    match family {
        "cell" => ("list-row".into(), format!("{own}-full")),
        "subtitle-cell" => ("list-row".into(), "list-row.subtitle-full".into()),
        "value-cell" => ("list-row".into(), "list-row.value-below".into()),
        _ => (own.clone(), format!("{own}-full")),
    }
}

/// The entries that the contents add to each part of a row.
#[derive(Default)]
pub(super) struct Contents {
    pub root: Vec<F>,
    pub leading: Vec<F>,
    pub title: Vec<F>,
    pub texts: Vec<F>,
    pub supporting: Vec<F>,
}

/// The color of the picture before a content, where it is not the tint: in a sidebar on an iPhone
/// it has the color of the title. Mac Catalyst writes the title in a see-through black and the
/// picture in a full one.
fn picture_color(f: &Facts, id: &str, title: &Label) -> Read<Option<&'static str>> {
    let seen = |one: &str| f.seen(one, "icon", "light");
    if *seen(id)? == F::Null || seen(id)? == seen("list-row.image")? {
        return Ok(None);
    }
    if seen(id)?.text() != title.color()?[0].get(..7) {
        return Err(format!(
            "{id}: the picture has neither the tint nor the title's color"
        ));
    }
    Ok(Some("$label"))
}

/// What one content has of its own, by the part of the row that it belongs to.
fn content_of(f: &Facts, family: &str, out: &mut Contents) -> Read<()> {
    let (alone, stacked) = cases_of(family);
    let (title, detail) = (label(f, &alone, "Title")?, label(f, &stacked, "Detail")?);
    let parts = f.parts(&stacked)?;
    let margins = parts.at("margins");
    let is = format!("has:content-{family}");
    let token = format!("list{}", capital(&camel(family)));
    // A cell leaves at least 8 points at its sides, whatever margins its content asks for.
    let start = title.frame.x;
    // UIKit adds up the heights of the texts in whole points and centers them in the sum.
    let root = obj! {
        minHeight: f.frame(&alone)?.height, paddingStart: start, paddingEnd: round(margins.n("trailing")? + start - margins.n("leading")?),
        paddingTop: margins.n("top")?, paddingBottom: margins.n("bottom")?, _: title.typed(f, &format!("{token}Title"))?,
    };
    out.root.push(rule([&is], root));
    out.root.push(rule(
        arr![&is, "slot:supporting-text"],
        obj! { minHeight: f.frame(&stacked)?.height },
    ));
    let icon =
        obj! { marginEnd: parts.n("imageToText")?, color: picture_color(f, &stacked, &title)? };
    out.leading.push(rule([&is], icon));
    out.title
        .push(rule([&is], obj! { lineHeight: title.frame.height }));
    let under = obj! { _: detail.typed(f, &format!("{token}Detail"))?, lineHeight: detail.frame.height, marginTop: parts.n("textBelow")? };
    out.supporting.push(rule([&is], under));
    Ok(())
}

pub(super) fn contents(f: &Facts) -> Read<Contents> {
    let mut out = Contents::default();
    for family in FAMILIES {
        content_of(f, family, &mut out)?;
    }
    let beside = |style: F| BESIDE.map(|conditions| rule(conditions.to_vec(), style.clone()));
    let id = "list-row.value-full";
    out.root
        .extend(beside(obj! { minHeight: f.frame(id)?.height }));
    out.texts.extend(beside(
        obj! { direction: "row", alignItems: "baseline", justifyContent: "spaceBetween" },
    ));
    out.supporting.extend(beside(
        obj! { marginTop: 0, marginStart: f.parts(id)?.n("textBeside")? },
    ));
    Ok(out)
}

/// The entries that the grounds add to a row: a ground of the table's own comes before the color of
/// a chosen row, a ground without a color of its own after it.
pub(super) fn backgrounds(f: &Facts) -> Read<[[F; 2]; 2]> {
    let selected = "list-row.background-sidebar-selected";
    // The capsule of a chosen row in a sidebar: its corners are circles, or as round as the row allows.
    let corner = f.probe(selected, "corner")?;
    let ground = |token: &str, name: &str| {
        let color = f.color_of(token, &format!("list-row.background-{name}"), "background")?;
        Ok::<_, String>(rule(
            [format!("has:background-{name}")],
            obj! { background: color },
        ))
    };
    let under = [
        ground("tableRow", "plain")?,
        ground("groupedTableRow", "grouped")?,
    ];
    let capsule = obj! {
        background: f.color_of("sidebarRowChosen", selected, "background")?,
        borderRadius: corner_at(corner.n("x")?, corner.at("at").n("y")?),
    };
    let over = [
        rule(
            ["has:background-clear|background-sidebar"],
            obj! { background: "#00000000" },
        ),
        rule(["has:background-sidebar", "selected"], capsule),
    ];
    Ok([under, over])
}
