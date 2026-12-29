//! The suppression case aligns the icon and text at the leading edge.
//! The two- and three-button cases determine the two independent gaps.
use super::*;
use values::overlay;
const ID: &str = "alert-dialog";
const LOW: [&str; 4] = [
    "!slot:icon",
    "!has:app-icon",
    "!slot:content",
    "!more:actions=2",
];
const MANY: &str = "more:actions=2";

struct Layout {
    title: F,
    note: F,
    font: F,
    icon: F,
    actions: Vec<F>,
    others: Vec<F>,
}
impl Layout {
    fn read(f: &impl Measurements, id: &str) -> Read<Self> {
        let case = f.case(id, &["parts/labels", "parts/buttons", "parts/images"])?;
        let parts = case.at("parts");
        let [title, note, ..] = parts.at("labels").items() else {
            return Err(format!("missing labels in {id}"));
        };
        let icon = parts
            .at("images")
            .items()
            .first()
            .ok_or_else(|| format!("missing image in {id}"))?
            .at("frame")
            .clone();
        let mut actions = Vec::new();
        let mut others = Vec::new();
        for button in parts.at("buttons").items() {
            let group = if button.at("size").text() == Some("large") {
                &mut actions
            } else {
                &mut others
            };
            group.push(button.at("frame").clone());
        }
        if actions.len() < 2 {
            return Err(format!("missing actions in {id}"));
        }
        Ok(Self {
            title: title.at("frame").clone(),
            note: note.at("frame").clone(),
            font: title.at("font").clone(),
            icon,
            actions,
            others,
        })
    }
}
fn x(m: &F) -> Read<f64> {
    value(m, "x")
}
fn y(m: &F) -> Read<f64> {
    value(m, "y")
}
fn below(m: &F) -> Read<f64> {
    Ok(y(m)? + value(m, "height")?)
}
fn buttons(plain: &Layout, stacked: &Layout) -> Read<F> {
    let first = &plain.actions[0];
    let gap = x(&plain.actions[1])? - x(first)? - value(first, "width")?;
    let vertical = y(&stacked.actions[1])? - below(&stacked.actions[0])?;
    let style = F::object([
        ("direction", text("row-reverse")),
        ("alignSelf", text("stretch")),
        ("gap", number(gap)),
        ("marginTop", number(y(first)? - below(&plain.note)?)),
    ]);
    let stack = condition(
        &[MANY],
        F::object([("direction", text("column")), ("gap", number(vertical))]),
    );
    let shared = F::object([
        ("direction", text("column")),
        ("grow", number(1.)),
        ("flexBasis", number(0.)),
        ("minWidth", number(0.)),
    ]);
    let own = condition(
        &[MANY],
        F::object([("grow", number(0.)), ("flexBasis", text("auto"))]),
    );
    let item = F::object([
        ("name", text("action")),
        ("style", shared),
        ("when", list([own])),
        ("repeat", text("slot:actions")),
        ("slot", text("item")),
        ("stretch", F::Bool(true)),
    ]);
    Ok(F::object([
        ("name", text("actions")),
        ("only", words(&["slot:actions"])),
        ("style", style),
        ("when", list([stack])),
        ("parts", list([item])),
    ]))
}
fn pictures(layout: &Layout, critical: &F, start: F) -> Read<[F; 3]> {
    let icon = &layout.icon;
    let square = icon.at("width").clone();
    let style = F::object([
        ("square", square.clone()),
        ("marginBottom", number(y(&layout.title)? - below(icon)?)),
    ]);
    let image = F::object([
        ("position", text("absolute")),
        ("left", number(0.)),
        ("top", number(0.)),
        ("square", square),
        ("alignItems", text("center")),
        ("justifyContent", text("center")),
    ]);
    let small = F::object([
        ("left", number(nearest(x(critical)? - x(icon)?))),
        ("top", number(nearest(y(critical)? - y(icon)?))),
        ("square", number(nearest(value(critical, "width")?))),
    ]);
    let image = F::object([
        ("name", text("image")),
        ("source", text("measured")),
        ("style", image),
        ("when", list([condition(&["variant:critical"], small)])),
        ("slot", text("icon")),
    ]);
    let caution = sign::caution();
    let part = |name, tests: &[&str], parts| {
        F::object([
            ("name", text(name)),
            ("only", words(tests)),
            ("style", style.clone()),
            ("parts", parts),
        ])
    };
    let mut icon = part("icon", &["slot:icon"], list([caution.clone(), image]));
    icon.put("when", list([start]));
    let app = part(
        "app-icon",
        &["!slot:icon", "has:app-icon"],
        list([caution.clone()]),
    );
    let sign = part(
        "sign",
        &["!slot:icon", "!has:app-icon", "variant:critical"],
        list([caution]),
    );
    Ok([icon, app, sign])
}
fn open() -> F {
    let note = |s| F::object([("what", text(s))]);
    let icon = |tests: &[&str]| {
        F::object([
            ("if", words(tests)),
            (
                "what",
                text("The icon of the application, which the app's bundle holds"),
            ),
        ])
    };
    list([
        note(
            "The glass of the panel: the blurred window behind it, the light that fades over its rim, and the shadow of the window",
        ),
        note("The continuous (superellipse) corner; a round corner is drawn"),
        note(
            "The icon and the title stand at the leading side when a text is longer than one line, and long button titles stand above each other",
        ),
        icon(&["has:app-icon", "!slot:icon"]),
        icon(&["variant:critical", "!slot:icon", "!has:app-icon"]),
    ])
}
pub(in crate::builders::appkit) fn panel(f: &impl Measurements) -> Read<F> {
    let lit = |token: &str, id: &str| -> Read<F> {
        let fill = f.color(&format!("{token}Fill"), id, "fill")?;
        Ok(overlay(
            F::object([("background", F::Text(fill))]),
            &glass::lighting(f, token, id, "fill", "rim")?,
        ))
    };
    let mut lowest = LOW.to_vec();
    lowest.push("!slot:text");
    let when = list([
        condition(&["slot:content"], F::object([("maxWidth", text("none"))])),
        condition(&LOW, lit("lowAlert", "alert-dialog-swiftui")?),
        condition(
            &lowest,
            lit("lowestAlert", "alert-dialog-swiftui-destructive")?,
        ),
    ]);
    let plain = Layout::read(f, ID)?;
    let stacked = Layout::read(f, "alert-dialog-stacked")?;
    let beside = Layout::read(f, "alert-dialog-suppression")?;
    let frame = frame(&f.case(ID, &["geometry/frame"])?).clone();
    let button = &plain.actions[0];
    let side = x(button)?;
    let start = |m: &F| -> Read<F> {
        Ok(condition(
            &["slot:suppression"],
            F::object([
                ("alignSelf", text("start")),
                ("marginStart", number(x(m)? - side)),
            ]),
        ))
    };
    let style = F::object([
        ("direction", text("column")),
        ("alignItems", text("center")),
        ("minWidth", frame.at("width").clone()),
        ("maxWidth", frame.at("width").clone()),
        ("paddingTop", plain.icon.at("y").clone()),
        ("paddingX", number(side)),
        (
            "paddingBottom",
            number(value(&frame, "height")? - below(button)?),
        ),
        ("color", text("$controlText")),
        ("background", F::Text(f.color("alertFill", ID, "fill")?)),
        ("borderRadius", number(26.)),
    ]);
    let border = F::object([
        ("inset", number(0.)),
        ("border", number(0.5)),
        ("borderColor", F::Text(f.color("alertRim", ID, "rim")?)),
        ("borderRadius", number(26.)),
    ]);
    let rim = F::object([
        ("name", text("rim")),
        ("source", text("measured")),
        ("style", border),
        (
            "when",
            list([condition(&LOW, F::object([("display", text("none"))]))]),
        ),
    ]);
    let [icon, app, sign] = pictures(
        &plain,
        &sample(f, "alert-dialog.critical", "icon")?,
        start(&beside.icon)?,
    )?;
    let base = F::object([
        ("whiteSpace", text("normal")),
        ("maxWidth", plain.title.at("width").clone()),
        ("lineHeight", plain.title.at("height").clone()),
    ]);
    let title = overlay(
        base.clone(),
        &F::object([
            ("fontWeight", plain.font.at("weight").clone()),
            ("fontSize", plain.font.at("pointSize").clone()),
        ]),
    );
    let title = F::object([
        ("name", text("title")),
        ("style", title),
        ("when", list([start(&beside.title)?])),
        ("slot", text("title")),
    ]);
    let note = overlay(
        base,
        &F::object([("marginTop", number(y(&plain.note)? - below(&plain.title)?))]),
    );
    let note = F::object([
        ("name", text("text")),
        ("style", note),
        ("when", list([start(&beside.note)?])),
        ("slot", text("text")),
    ]);
    let content = slot(
        "content",
        F::object([
            ("direction", text("column")),
            ("marginTop", number(y(button)? - below(&plain.note)?)),
        ]),
    );
    let check = beside.others.first().ok_or("missing suppression button")?;
    let suppression = slot(
        "suppression",
        F::object([
            ("alignSelf", text("start")),
            ("marginStart", number(x(check)? - side)),
            ("marginTop", number(y(check)? - below(&beside.note)?)),
        ]),
    );
    let parts = list([
        rim,
        icon,
        app,
        sign,
        title,
        note,
        content,
        suppression,
        buttons(&plain, &stacked)?,
    ]);
    let root = F::object([
        ("name", text("panel")),
        ("source", text("measured")),
        ("style", style),
        ("when", when),
        ("parts", parts),
    ]);
    Ok(F::object([
        ("source", text("alert")),
        ("plain", words(&["regular"])),
        ("open", open()),
        ("root", root),
    ]))
}
