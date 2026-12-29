//! The document picker, browser and launch screen reuse one recents page.
use super::*;
use page::Page;
use sheets::typography;
pub(super) mod launch;
mod marks;
mod page;
const PANEL: &str = "file-picker";
const BROWSER: &str = "file-browser";
const LAUNCH: &str = "document-launch-screen";
const FLOAT: &str = "0px 8px 32px 0px #00000014";
const FILES: &str = "The files of the user: the simulated iPhone has none, and no API gives what another device shows";
const DRAWN: &str = "Every mark is our own drawing from plain geometry at the measured box and stroke; the symbol AppKit draws has its own curves";

fn icon(name: &str, glyph: &str, mark: &F, scale: f64) -> Read<F> {
    let style = F::object([
        ("width", number(round(n(mark, "width")? * scale))),
        ("height", number(round(n(mark, "height")? * scale))),
        ("shrink", number(0.)),
    ]);
    Ok(F::object([
        ("name", text(name)),
        ("glyph", text(glyph)),
        ("style", style),
    ]))
}

fn more(f: &impl Measurements, scale: f64) -> Read<F> {
    let m = sample(f, PANEL, "more")?;
    f.glyph("files-more", marks::draw(&m, "more")?)?;
    icon("more", "files-more", &m, scale)
}
fn tools(f: &impl Measurements, browser: bool) -> Read<F> {
    let (id, name, top) = if browser {
        (BROWSER, "plus", 0.)
    } else {
        (PANEL, "cross", 16.)
    };
    let mark = sample(f, id, name)?;
    let glyph = format!("files-{name}");
    f.glyph(&glyph, shape(&mark, name)?)?;
    let cell_style = |key| {
        F::object([
            (key, number(53.33)),
            ("height", text("fill")),
            ("shrink", number(0.)),
            ("alignItems", text("center")),
            ("justifyContent", text("center")),
        ])
    };
    let cell = |part| {
        F::object([
            ("name", text("tool")),
            ("style", cell_style("width")),
            ("parts", list([part])),
        ])
    };
    let slots = F::object([
        ("name", text("tool")),
        ("repeat", text("slot:trailing")),
        ("style", cell_style("minWidth")),
        ("slot", text("item")),
    ]);
    let parts = list([
        slots,
        cell(icon(name, &glyph, &mark, 1.)?),
        cell(more(f, 1.)?),
    ]);
    let mut style = extend(
        F::object([
            ("position", text("absolute")),
            ("right", number(16.)),
            ("top", number(top)),
            ("height", number(44.)),
            ("minWidth", number(44.)),
        ]),
        corners(22., 22.),
    );
    style = extend(
        style,
        F::object([
            ("background", text("$filesTools")),
            ("boxShadow", text(FLOAT)),
            ("color", text("$filesMark")),
            ("alignItems", text("center")),
            ("paddingX", number(-4.)),
        ]),
    );
    Ok(F::object([
        ("name", text("tools")),
        ("source", text("measured")),
        ("style", style),
        ("parts", parts),
    ]))
}
fn field(f: &impl Measurements, browser: bool) -> Read<F> {
    let (id, token, top, fill) = if browser {
        (
            BROWSER,
            "browserPrompt",
            107.,
            own(f, "browserField", BROWSER, "field")?,
        )
    } else {
        (PANEL, "filesPrompt", 71., text("$filesTools"))
    };
    let lens = sample(f, PANEL, "magnifier")?;
    let mut style = extend(
        F::object([
            ("position", text("absolute")),
            ("left", number(16.)),
            ("right", number(16.)),
            ("top", number(top)),
            ("height", number(44.)),
        ]),
        corners(22., 22.),
    );
    style.put("background", fill);
    if !browser {
        style.put("boxShadow", text("0px 8px 32px 0px #00000010"));
    }
    style.put("alignItems", text("center"));
    style.put("color", text("$filesTitle"));
    let glass = placed(
        f,
        "files-magnifier",
        &lens,
        shape(&lens, "magnifier")?,
        16.,
        71.,
    )?;
    let font = typography(F::object([
        ("letterSpacing", number(0.2)),
        ("marginStart", number(39.8)),
        ("marginTop", number(0.33)),
        ("color", paint(f, token, id, "words.search", Some("color"))?),
    ]));
    let prompt = F::object([
        ("name", text("prompt")),
        ("text", text("Search")),
        ("style", font),
    ]);
    Ok(F::object([
        ("name", text("search")),
        ("source", text("measured")),
        ("style", style),
        ("parts", list([glass, prompt])),
    ]))
}
fn own(f: &impl Measurements, token: &str, id: &str, key: &str) -> Read<F> {
    f.panel_color(token, id, key, None, true).map(|s| text(&s))
}
fn title(browser: bool, custom: bool) -> F {
    let mut style = typography(if browser {
        F::object([
            ("fontSize", number(34.)),
            ("lineHeight", number(41.)),
            ("fontWeight", number(700.)),
            ("left", number(16.)),
            ("top", number(57.)),
        ])
    } else {
        F::object([
            ("fontWeight", number(600.)),
            ("left", number(60.)),
            ("right", number(60.)),
            ("top", number(27.5)),
            ("justifyContent", text("center")),
        ])
    });
    style.put("position", text("absolute"));
    let shown = if custom {
        ("slot", text("title"))
    } else {
        ("text", text("Recents"))
    };
    let mut heading = F::object([
        ("name", text("title")),
        shown,
        ("source", text("measured")),
        ("style", style),
    ]);
    if browser {
        heading.put(
            "only",
            words(&[if custom { "slot:title" } else { "!slot:title" }]),
        );
    }
    heading
}
fn content(f: &impl Measurements, browser: bool) -> Read<F> {
    let mut parts = Vec::new();
    let (name, id, prefix, only, top) = if browser {
        parts.extend([title(true, true), title(true, false)]);
        let style = F::object([
            ("position", text("absolute")),
            ("left", number(16.)),
            ("top", number(0.)),
            ("height", number(44.)),
            ("gap", number(12.)),
            ("alignItems", text("center")),
            ("color", text("$filesMark")),
        ]);
        parts.push(F::object([
            ("name", text("leading")),
            ("only", words(&["slot:leading"])),
            ("style", style),
            ("slot", text("leading")),
        ]));
        ("browser", BROWSER, "browser", "variant:browser", 392.33)
    } else {
        parts.push(title(false, false));
        ("picker", PANEL, "files", "!variant:browser", 369.33)
    };
    parts.push(tools(f, browser)?);
    parts.push(field(f, browser)?);
    parts.extend(
        Page {
            id,
            prefix,
            scale: 1.,
        }
        .parts(f, F::object([("top", number(top))]))?,
    );
    Ok(F::object([
        ("name", text(name)),
        ("only", words(&[only])),
        (
            "style",
            F::object([("position", text("absolute")), ("inset", number(0.))]),
        ),
        ("parts", F::List(parts)),
    ]))
}
pub(super) fn panel(f: &impl Measurements) -> Read<F> {
    apart(f, "filesTitle", PANEL, "words.title")?;
    apart(f, "filesMark", PANEL, "more")?;
    own(f, "filesTools", PANEL, "tools")?;
    let mut style = sheets::wide(dimension(f, PANEL, "height")?, true);
    style.put("background", own(f, "filesSheet", PANEL, "sheet")?);
    style.put("color", text("$filesTitle"));
    let browser = F::object([
        ("height", number(dimension(f, BROWSER, "height")?)),
        ("background", own(f, "browserPage", BROWSER, "page")?),
        ("borderTopLeftRadius", number(0.)),
        ("borderTopRightRadius", number(0.)),
    ]);
    let parts = list([content(f, false)?, content(f, true)?]);
    let root = F::object([
        ("name", text("panel")),
        ("source", text("measured")),
        ("style", style),
        ("when", list([condition(&["variant:browser"], browser)])),
        ("parts", parts),
    ]);
    let open = list([
        gap(&[], FILES),
        gap(
            &["variant:browser", "!slot:title"],
            "The name of the application, which iOS writes before the title",
        ),
        gap(&[], DRAWN),
        gap(
            &["slot:leading"],
            "Several buttons at the start of the screen of files, which would share their glass; one is measured",
        ),
        gap(
            &[],
            "The glass material: its blur and its shadow; one measured fill is drawn",
        ),
    ]);
    Ok(F::object([
        ("source", text("filePanel")),
        ("open", open),
        ("root", root),
    ]))
}
