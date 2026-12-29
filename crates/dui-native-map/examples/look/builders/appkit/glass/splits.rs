use super::*;
const STACKED: &str = "has:stacked";
const BAR: &str = "variant:pane-splitter";
const SPLITTER: &str = "split-view.pane-splitter";

fn gradient(f: &impl Measurements, stacked: bool) -> Read<F> {
    let (id, token, angle) = if stacked {
        ("split-view.pane-splitter-stacked", "lyingSplitter", 180.)
    } else {
        (SPLITTER, "splitter", 90.)
    };
    let mut colors = Vec::new();
    for (key, suffix) in [
        ("start", "Start"),
        ("afterStart", "AfterStart"),
        ("innerStart", "InnerStart"),
        ("innerEnd", "InnerEnd"),
        ("beforeEnd", "BeforeEnd"),
        ("end", "End"),
    ] {
        colors.push(F::Text(f.color(&format!("{token}{suffix}"), id, key)?));
    }
    // Repeated positions give the thin edges a sharp transition on both sides.
    let stops = list(
        [
            (0, 0.),
            (0, 5.),
            (1, 5.),
            (1, 10.),
            (2, 10.),
            (3, 90.),
            (4, 90.),
            (4, 95.),
            (5, 95.),
            (5, 100.),
        ]
        .map(|(i, at)| {
            F::object([
                ("color", colors[i].clone()),
                (
                    "start",
                    F::object([("value", number(at)), ("unit", text("percent"))]),
                ),
            ])
        }),
    );
    let paint = F::object([
        ("kind", text("linearGradient")),
        ("angle", number(angle)),
        ("stops", stops),
    ]);
    Ok(F::object([
        ("kind", text("fillLayers")),
        ("layers", list([F::object([("paint", paint)])])),
    ]))
}
fn divider(f: &impl Measurements) -> Read<F> {
    let id = "split-view.thick";
    let width = value(&sample(f, id, "divider")?, "width")?;
    let upright = gradient(f, false)?;
    let lying = gradient(f, true)?;
    let style = F::object([
        ("alignSelf", text("stretch")),
        ("shrink", number(0.)),
        ("width", number(1.)),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
        (
            "background",
            ink(f, "paneDivider", "split-view.thin", "divider")?,
        ),
    ]);
    let across = |n| F::object([("width", text("auto")), ("height", number(n))]);
    let wide = |n| F::object([("width", number(n)), ("background", text("#00000000"))]);
    let when = list([
        condition(&[STACKED], across(1.)),
        condition(&["variant:thick"], wide(9.)),
        condition(&["variant:thick", STACKED], across(9.)),
        condition(
            &[BAR],
            overlay(wide(10.), &F::object([("fillLayers", upright)])),
        ),
        condition(
            &[BAR, STACKED],
            overlay(across(10.), &F::object([("fillLayers", lying)])),
        ),
    ]);
    let dot = F::object([
        ("square", number(width)),
        ("borderRadius", number(width / 2.)),
        ("background", ink(f, "dimple", id, "divider")?),
    ]);
    let bar = condition(
        &[BAR],
        F::object([("background", ink(f, "splitterDimple", SPLITTER, "divider")?)]),
    );
    let dot = F::object([
        ("name", text("dimple")),
        ("source", text("measured")),
        ("only", words(&["variant:thick|pane-splitter"])),
        ("style", dot),
        ("when", list([bar])),
    ]);
    Ok(F::object([
        ("name", text("divider")),
        ("source", text("measured")),
        ("only", words(&["!first"])),
        ("style", style),
        ("when", when),
        ("parts", list([dot])),
    ]))
}
fn inspector(f: &impl Measurements) -> Read<F> {
    let id = "split-view-inspector";
    let fixed = F::object([("alignSelf", text("stretch")), ("shrink", number(0.))]);
    let stroke = F::object([
        ("width", number(1.)),
        (
            "background",
            F::Text(f.color("inspectorLine", id, "paneLine")?),
        ),
    ]);
    let line = F::object([
        ("name", text("line")),
        ("source", text("measured")),
        ("style", stroke),
    ]);
    let radius = corner(f, id, "paneCorner", 1., "dark-inactive")?;
    let fill = ink(f, "inspectorFill", id, "pane")?;
    let outer = f.color("inspectorRim", id, "paneRim")?;
    let inner = f.color("inspectorRimInner", id, "paneRimInner")?;
    let shadow = format!("inset 0px 0px 0px 0.5px {outer}, inset 0px 0px 0px 1px {inner}");
    let style = F::object([
        ("direction", text("column")),
        ("overflow", text("hidden")),
        ("borderTopRightRadius", radius),
        ("background", fill),
        ("boxShadow", F::Text(shadow)),
    ]);
    let pane = F::object([
        ("name", text("pane")),
        ("source", text("measured")),
        ("style", style),
        ("slot", text("inspector")),
        ("stretch", F::Bool(true)),
    ]);
    Ok(F::object([
        ("name", text("inspector")),
        ("source", text("measured")),
        ("only", words(&["slot:inspector"])),
        ("style", fixed),
        ("parts", list([line, pane])),
    ]))
}
pub(super) fn view(f: &impl Measurements) -> Read<F> {
    let glass = sheet(f, shadow(f)?)?;
    let padding = number(glass.inset);
    let style = F::object([
        ("alignSelf", text("stretch")),
        ("shrink", number(0.)),
        ("paddingTop", padding.clone()),
        ("paddingBottom", padding.clone()),
        ("paddingStart", padding),
        ("position", text("relative")),
        ("zIndex", number(1.)),
    ]);
    let surface = overlay(
        F::object([("direction", text("column")), ("overflow", text("hidden"))]),
        &glass.style,
    );
    let panel = F::object([
        ("name", text("glass")),
        ("source", text("measured")),
        ("style", surface),
        ("when", glass.when),
        ("slot", text("pane")),
        ("stretch", F::Bool(true)),
    ]);
    let sidebar = F::object([
        ("name", text("sidebar")),
        ("source", text("measured")),
        ("only", words(&["slot:pane"])),
        ("style", style),
        ("parts", list([panel])),
    ]);
    let pane = F::object([
        ("name", text("pane")),
        (
            "style",
            F::object([
                ("direction", text("column")),
                ("grow", number(1.)),
                ("alignSelf", text("stretch")),
            ]),
        ),
        ("slot", text("item")),
        ("stretch", F::Bool(true)),
    ]);
    let stacked = condition(&[STACKED], column());
    let place = F::object([
        ("name", text("place")),
        ("repeat", text("slot:content")),
        (
            "style",
            F::object([("alignSelf", text("stretch")), ("shrink", number(1.))]),
        ),
        (
            "when",
            list([
                stacked.clone(),
                condition(&["last"], F::object([("grow", number(1.))])),
            ]),
        ),
        ("parts", list([divider(f)?, pane])),
    ]);
    let panes = F::object([
        ("name", text("panes")),
        (
            "style",
            F::object([
                ("grow", number(1.)),
                ("flexBasis", number(0.)),
                ("minWidth", number(0.)),
                ("alignSelf", text("stretch")),
            ]),
        ),
        ("when", list([stacked])),
        ("parts", list([place])),
    ]);
    let style = F::object([
        ("width", text("fill")),
        ("height", text("fill")),
        ("color", text("$label")),
    ]);
    let root = F::object([
        ("name", text("view")),
        ("style", style),
        ("parts", list([sidebar, panes, inspector(f)?])),
    ]);
    let open = list([F::object([
        ("if", words(&["slot:pane|inspector"])),
        (
            "what",
            text(
                "The glass of the sidebar and the inspector: the content behind it that shows through, and the light that grows along its rim",
            ),
        ),
    ])]);
    Ok(F::object([
        ("source", text("splitView")),
        ("plain", words(&["thin"])),
        ("open", open),
        ("root", root),
    ]))
}
