//! A row of a UIKit list: UIListContentConfiguration in a cell, with the arrow of a disclosure
//! accessory. The places, fonts and colors of the texts are the labels' answers. A row of a
//! UITableView also has the ground and the line that its table gives it, by the table's style.
use super::*;

const PLAIN: &str = "list-row";
const BADGE_AFTER_ARROW: i32 = 10;
const VALUE_BEFORE_ARROW: i32 = 12;

/// The badge of SwiftUI at the end of a row, after the arrow: a text, or one on a capsule.
fn badge(f: &Facts) -> Read<F> {
    let id = "list.inset-grouped.badges";
    let plain = f.probe(id, "words.badge.3")?;
    let (written, capsule) = (f.place(id, "badge.3")?, f.place(id, "badge.2")?);
    let room = capsule.right() - plain.n("x")? + plain.n("bearing")?;
    if written.width != plain.n("width")? {
        return Err("the badge has more than its text".to_owned());
    }
    let color = f.color_of("listBadgeText", id, "words.badge.3")?;
    let prominent = obj! {
        height: capsule.height, borderRadius: capsule.height / 2., alignItems: "center", paddingX: round((capsule.width - room) / 2.),
        background: f.color_of("listBadge", id, "badge.2")?, color: "#ffffff",
    };
    Ok(obj! {
        name: "badge",
        only: ["slot:badge"],
        style: obj! { fontSize: plain.n("fontSize")?, color: color, whiteSpace: "nowrap", shrink: 0 },
        when: [rule(["has:chevron"], obj! { marginStart: BADGE_AFTER_ARROW }), rule(["has:prominentBadge"], prominent)],
        slot: "badge",
    })
}

pub(super) fn list_row(f: &Facts) -> Read<F> {
    let frame = f.frame(PLAIN)?;
    let title = label(f, PLAIN, "Title")?;
    let (detail, above) = (
        label(f, "list-row.subtitle", "Detail")?,
        label(f, "list-row.subtitle", "Title")?,
    );
    let value = label(f, "list-row.value", "Detail")?;
    let picture = f.parts("list-row.image")?.at("pictures").nth(0)?.rect()?;
    let beside = label(f, "list-row.image", "Title")?;
    let arrow = f.probe("list-row.chevron", "chevron")?;
    f.draw("listChevron", mark(&arrow, "sideChevron", "right")?)?;
    let arrow = arrow.rect()?;
    let side = round(frame.width - value.frame.right());
    let below = f.parts(PLAIN)?.at("margins").n("top")?;
    let chosen = tables::chosen_ground(f)?;
    let content = list_content::contents(f)?;
    let [under, over] = list_content::backgrounds(f)?;
    let leading = |name: &str, first: Option<F>| {
        let color = tinted(f, "listIcon", "list-row.image", "icon")?;
        let style = obj! { marginEnd: round(beside.frame.x - picture.right()), color: color };
        Ok::<_, String>(
            obj! { name: name, style: style, slot: name, when: arr![first, Each(content.leading.clone())] },
        )
    };
    let style = obj! {
        alignItems: "center", width: "fill", minHeight: frame.height, paddingStart: title.frame.x, paddingEnd: side, paddingY: below,
        _: title.typed(f, "listTitle")?,
    };
    let selected = |id: &str| {
        Ok::<_, String>(obj! { background: f.color_of("listSelected", id, "background")? })
    };
    let when = arr![
        Each(tables::row_grounds(f)?),
        sections::sectioned_row(f)?,
        Each(under),
        rule(
            ["selected", "!has:unmarked", "!slot:background"],
            selected("list-row-selected")?
        ),
        rule(["pressed", "!has:unmarked"], selected("list-row-pressed")?),
        Each(over),
        Each(content.root.clone()),
    ];
    let supporting = obj! {
        _: detail.typed(f, "listDetail")?, lineHeight: detail.frame.height,
        marginTop: round(detail.frame.y - above.frame.y - above.frame.height),
    };
    let start = title.frame.x;
    let before = arr![
        obj! { name: "background", only: ["slot:background"], style: cover(), when: [chosen.own], slot: "background" },
        chosen.above,
        Each(tables::row_edges(f, start)?),
        tables::row_inset_line(f, start)?,
        tables::edit_sign(f, start)?,
        // An accessory of a cell stays where it is when the content is indented.
        leading("leading-accessory", None)?,
        outline::indentation(f)?,
        leading(
            "leading",
            Some(rule(["variant:suggestion"], obj! { color: "$label" }))
        )?,
    ];
    let texts = obj! {
        name: "texts",
        style: obj! { direction: "column", grow: 1, shrink: 1, minWidth: 0 },
        when: content.texts,
        parts: [
            obj! { _: line("title", obj! { lineHeight: title.frame.height }), when: content.title },
            obj! { name: "content", slot: "content" },
            obj! { name: "supporting-text", style: supporting, when: content.supporting, slot: "supporting-text" },
        ],
    };
    let chevron = obj! {
        width: arrow.width, height: arrow.height, marginEnd: round(frame.width - side - arrow.right()),
        color: f.color_of("listChevronColor", "list-row.chevron", "chevron")?,
    };
    let rest = arr![
        texts,
        obj! { _: line("value", value.typed(f, "listDetail")?), when: [rule(["has:chevron"], obj! { marginEnd: VALUE_BEFORE_ARROW })] },
        obj! { name: "trailing", slot: "trailing" },
        obj! { name: "chevron", only: ["has:chevron"], glyph: "listChevron", style: chevron },
        badge(f)?,
        Each(outline::row_arrows(f)?),
        tables::row_line(f, side, below)?,
    ];
    let whole = obj! { position: "relative", alignItems: "center", alignSelf: "stretch", grow: 1, shrink: 1, minWidth: 0 };
    let root = obj! {
        name: "row",
        source: "measured",
        style: style,
        when: when,
        parts: arr![Each(before), obj! { name: "rest", style: whole, parts: rest }],
    };
    Ok(obj! {
        source: "listCell",
        // The controls of a form fill their row: the label at its start, the control at its end.
        hands: ["number:inRow=1", "number:monochrome"],
        open: [
            obj! { if: ["has:chevron"], what: outline::OWN_DRAWING },
            unmeasured("The space before accessories other than the arrow", &["slot:trailing"]),
            unmeasured("A disabled row", &["disabled"]),
            outline::open_arrows(),
        ],
        root: root,
    })
}
