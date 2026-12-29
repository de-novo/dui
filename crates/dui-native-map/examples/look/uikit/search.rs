//! The search field of iOS 26 and what a search bar shows with it: tokens before the words, the
//! scope bar under the field, and the list of suggestions while the search is active. The
//! places of the words are UIKit's answers; fills, corners and marks come from the host's
//! pictures.
use super::*;

const FIELD: &str = "search-field";
const TOKENS: &str = "search-field.tokens";
const SCOPES: &str = "search-field.bar.scopes";
const ICONS: &str = "search-field.bar.icons";
const LIST: &str = "search-field.bar.suggestions-focused";
const ON_PICTURE: &str = "slot:scopes-background";

fn token_icon(f: &Facts) -> Read<Rect> {
    f.parts(TOKENS)?.at("pictures").last()?.rect()
}

/// A token: `UISearchToken`, a filled box around its picture and words.
pub(super) fn token(f: &Facts) -> Read<F> {
    let height = f.place(TOKENS, "token.Two")?.height;
    let start = f.place(TOKENS, "token.One")?.x;
    let (one, two) = (label(f, TOKENS, "One")?, label(f, TOKENS, "Two")?);
    let style = obj! {
        alignItems: "center", height: height, paddingX: round(one.frame.x - start), borderRadius: f.parts(TOKENS)?.n("cornerRadius")?,
        whiteSpace: "nowrap", _: one.font()?, color: &one.color()?[0], background: f.color_of("searchToken", TOKENS, "token.One")?,
    };
    let gap = round(two.frame.x - token_icon(f)?.right());
    let root = obj! {
        name: "token",
        source: "measured",
        style: style,
        parts: [
            obj! { name: "icon", style: obj! { marginEnd: gap }, slot: "icon" },
            line("label", obj! {}),
            line("content", obj! {}),
        ],
    };
    Ok(obj! { source: "search", open: [unmeasured("A chosen token", &["selected"])], root: root })
}

/// The tokens before the words: where the first starts and the space after each.
fn tokens(f: &Facts, words: Rect) -> Read<F> {
    let (one, two) = (
        label(f, TOKENS, "One")?.frame,
        label(f, TOKENS, "Two")?.frame,
    );
    let start = f.place(TOKENS, "token.One")?.x;
    let pad = one.x - start;
    if two.right() > words.right() {
        return Err("the measured tokens leave the field".to_owned());
    }
    Ok(obj! {
        name: "token",
        repeat: "slot:tokens",
        style: obj! { marginEnd: round(token_icon(f)?.x - one.right() - 2. * pad) },
        when: [rule(["first"], obj! { marginStart: round(start - words.x) })],
        slot: "item",
    })
}

/// The light along the edge of the field and of the scope bar.
fn light(f: &Facts) -> Read<F> {
    glass_edge(
        f,
        "searchLight",
        &pair(f, FIELD, "edge")?,
        &pair(f, FIELD, "fill")?,
    )
}

/// The black or white that turns the scope bar into the capsule on it.
fn scope_over(f: &Facts) -> Read<Pair> {
    let [seen, ground] = [
        colors(f, SCOPES, "scopeSelected")?,
        pair(f, SCOPES, "scopeFill")?,
    ];
    Ok([0, 1].map(|i| {
        let (seen, ground) = (hex_at(&seen[i], 1), hex_at(&ground[i], 1));
        if seen < ground {
            format!("#000000{}", marks::byte(255. * (1. - seen / ground)))
        } else {
            format!(
                "#ffffff{}",
                marks::byte(255. * ((seen - ground) / (255. - ground)))
            )
        }
    }))
}

/// The scope bar: a glass capsule in the middle under the field, with a capsule behind the
/// chosen scope.
fn scope_bar(f: &Facts, field: Rect) -> Read<F> {
    let bar = f.parts(SCOPES)?.at("scopesFrame").rect()?;
    let selected = f.place(SCOPES, "scopeSelected")?;
    let inset = round(selected.y - bar.y);
    let one = label(f, SCOPES, "One")?;
    let weight = |words: &str| {
        Ok::<_, String>(weight_of(
            &f.probe(SCOPES, &format!("scopeWeight.{words}"))?,
        ))
    };
    let edge = light(f)?;
    f.add_pair("searchScopeOver", &scope_over(f)?, "measured")?;
    let [style, dark] = search_bars::over_ground(f)?;
    let capsule = obj! {
        position: "absolute", top: inset, bottom: inset, left: inset, right: inset, borderRadius: selected.height / 2.,
        background: f.color_of("searchScope", SCOPES, "scopeSelected")?,
    };
    let words = obj! {
        position: "relative", minWidth: 0, lineHeight: one.frame.height,
        marginTop: round(2. * (one.frame.y - bar.y) + one.frame.height - bar.height),
    };
    let scope = obj! {
        name: "scope",
        repeat: "slot:scopes",
        style: obj! {
            position: "relative", width: bar.width / 2., shrink: 1, minWidth: 0, alignItems: "center", justifyContent: "center",
            whiteSpace: "nowrap", _: one.font()?, fontWeight: weight("Two")?, color: f.color_of("searchScopeInk", SCOPES, "scopeInk")?,
        },
        when: [rule(["current:scope"], obj! { fontWeight: weight("One")? })],
        parts: [
            // A picture that the application gives the scopes is not drawn, and the capsule is gone.
            obj! {
                name: "scope-chosen",
                only: ["current:scope", "!has:bare-scopes"],
                when: [rule([ON_PICTURE], obj! { background: "$searchScopeOver" })],
                style: capsule,
            },
            obj! { name: "scope-label", style: words, slot: "item" },
        ],
    };
    let track = obj! {
        name: "scope-track",
        style: obj! { height: bar.height, maxWidth: "100%", borderRadius: bar.height / 2., _: edge, background: f.color("searchScopes", SCOPES, "scopeFill")? },
        when: [
            // The application's dividers are not drawn; UIKit only keeps their room.
            rule(["has:scope-divider"], obj! { gap: obj! { times: "scope-divider" } }),
            rule([ON_PICTURE], style),
            rule([ON_PICTURE, "scheme:dark"], dark),
        ],
        parts: [scope],
    };
    Ok(obj! {
        name: "scope-bar",
        only: ["slot:scopes"],
        style: obj! { position: "absolute", top: round(bar.y - field.y), left: 0, right: 0, justifyContent: "center" },
        parts: [track],
    })
}

/// The list of suggestions of an active search, as wide as the screen: rows between lines, the
/// first and the last of which cross the whole width.
fn suggestions(f: &Facts, field: Rect) -> Read<F> {
    let width = f.frame(LIST)?.width;
    let (top, between) = (f.place(LIST, "rowTop")?, f.place(LIST, "rowLine")?);
    let own = f.parts(SCOPES)?.at("fieldFrame").n("width")? + width - f.frame(SCOPES)?.width;
    let outside = round((width - own) / 2.);
    let color = f.color_of("searchLine", LIST, "rowTop")?;
    let edge =
        |style: F| obj! { position: "absolute", height: top.height, background: &color, _: style };
    let list = obj! {
        position: "absolute", top: round(top.y - field.y), left: -(field.x + outside), right: -(field.x + outside), direction: "column",
        background: f.color("searchList", LIST, "rowFill")?,
    };
    let row = obj! {
        name: "suggestion",
        repeat: "slot:suggestions",
        style: obj! { position: "relative", direction: "column" },
        parts: [
            obj! { name: "suggestion-row", slot: "item" },
            obj! { name: "suggestion-line", only: ["!last"], style: edge(obj! { bottom: 0, left: between.x, right: between.x }) },
        ],
    };
    Ok(obj! {
        name: "suggestions",
        only: ["slot:suggestions", "focused"],
        style: list,
        parts: [
            row,
            obj! { name: "suggestions-start", style: edge(obj! { top: 0, left: 0, right: 0 }) },
            obj! { name: "suggestions-end", style: edge(obj! { bottom: 0, left: 0, right: 0 }) },
        ],
    })
}

/// The pictures an application puts in a search bar: one in place of the magnifier, and one for
/// the bookmark button at the end. Each stands at its own size around the measured middle.
fn pictures(f: &Facts, field: Rect, start: f64) -> Read<[F; 2]> {
    let found = f.parts(ICONS)?.at("pictures");
    let (icon, button) = (found.nth(0)?.rect()?, found.nth(1)?.rect()?);
    let middle = |one: Rect| round(2. * (one.y - field.y) + one.height - field.height);
    let color = f.color_of("searchIcon", ICONS, "magnifier")?;
    let words = label(f, ICONS, "Search")?.frame.x;
    let first = obj! {
        marginStart: round(icon.x - field.x - start), marginTop: middle(icon), marginEnd: round(words - icon.right()), color: &color,
    };
    let last = obj! { position: "absolute", top: 0, bottom: 0, right: round(field.right() - button.right()), alignItems: "center", marginTop: middle(button), color: &color };
    Ok([
        obj! { name: "icon", style: first, slot: "icon" },
        obj! { name: "trailing", only: ["slot:trailing"], style: last, slot: "trailing" },
    ])
}

/// The words of a field, with the color of what is selected in them.
fn selectable(f: &Facts, part: F) -> Read<F> {
    f.add(
        "selectionTint",
        obj! { light: "#0054a6", dark: "#0054a6", source: "selection", author: "accentColor" },
    )?;
    f.add_pair(
        "selectedText",
        &["$selectionTint/0.2".into(), "$selectionTint/0.35".into()],
        "selection",
    )?;
    let selected = obj! { if: ["focused"], selection: obj! { background: "$selectedText" } };
    Ok(obj! { _: part, when: arr![Each(part.at("when")), selected] })
}

/// A search field: a glass capsule, the magnifier, and the words where the
/// text rect starts. As a `bar`, a UISearchBar, it is taller and stands inside its bar; the
/// scope bar and, while the search is active, the suggestions stand under it.
pub(super) fn search(f: &Facts) -> Read<F> {
    let edge = light(f)?;
    let Rect { width, height, .. } = f.frame(FIELD)?;
    let (lens, heavy) = (f.probe(FIELD, "magnifier")?, f.probe(SCOPES, "magnifier")?);
    f.draw("magnifier", mark(&lens, "magnifier", "")?)?;
    f.draw("magnifierBar", mark(&heavy, "magnifier", "")?)?;
    let (lens, heavy) = (lens.rect()?, heavy.rect()?);
    let words = f.parts(FIELD)?.at("textRect").rect()?;
    let field = f.parts(SCOPES)?.at("fieldFrame").rect()?;
    let placeholder = label(f, SCOPES, "Search")?;
    let color = f.color_over("magnifier", FIELD, "magnifier", &pair(f, FIELD, "fill")?)?;
    // Both marks stand a little above the middle of the field.
    let glyph = |name: &str, only: &str, one: Rect, space: Rect, next: f64| {
        let style = obj! {
            _: size_of(one), marginTop: round(2. * (one.y - space.y) + one.height - space.height), marginEnd: round(next - one.right()), color: &color,
        };
        obj! { name: name, only: [only, "!slot:icon"], glyph: name, style: style }
    };
    let [icon, trailing] = pictures(f, field, lens.x)?;
    let grounded = search_bars::grounded_field(f, field, &edge)?;
    let style = obj! {
        position: "relative", alignItems: "center", width: "fill", height: height, paddingStart: lens.x, paddingEnd: round(width - words.right()),
        borderRadius: height / 2., _: edge, background: f.color("searchFill", FIELD, "fill")?, color: "$label",
    };
    let bar = obj! {
        height: field.height, borderRadius: field.height / 2., width: obj! { percent: 100, plus: -2. * field.x }, marginStart: field.x,
    };
    let below = round(f.frame(SCOPES)?.height - field.bottom());
    let hint = obj! {
        _: line("placeholder", obj! { color: "$placeholderText" }),
        when: [rule(["variant:bar"], placeholder.font()?), search_bars::dark_placeholder(f)?],
    };
    let parts = arr![
        search_bars::bar_ground(f, field)?,
        search_bars::scope_ground(f, field)?,
        Each(grounded.parts),
        glyph(
            "magnifier",
            "!variant:bar",
            lens,
            Rect {
                height,
                ..Rect::ZERO
            },
            words.x
        ),
        glyph(
            "magnifierBar",
            "variant:bar",
            heavy,
            field,
            placeholder.frame.x
        ),
        icon,
        tokens(f, words)?,
        selectable(f, line("text", obj! {}))?,
        hint,
        line("content", obj! {}),
        trailing,
        scope_bar(f, field)?,
        suggestions(f, field)?,
    ];
    let root = obj! {
        name: "field",
        source: "measured",
        style: style,
        when: arr![rule(["variant:bar"], bar), rule(["slot:scopes"], obj! { marginBottom: below }), Each(grounded.when)],
        parts: parts,
    };
    Ok(obj! {
        source: "search",
        open: arr![
            note(GLASS),
            note("The magnifier is our own drawing from plain geometry at the measured box and stroke; the symbol UIKit draws has its own curves"),
            note("The clear button, which UIKit does not draw in a window off the screen"),
            obj! { if: ["slot:scopes"], what: "The width of a scope bar with long titles; two short titles are measured" },
            Each(search_bars::open()),
            obj! { if: ["slot:suggestions"], what: "The lines of SwiftUI's own list of suggestions, which all start 16 points from the edge; UIKit's are drawn" },
        ],
        root: root,
    })
}
