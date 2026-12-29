//! The tables of both looks around what their measurements give.
use super::{obj, t, table};
use dui_native_map::foundation::fact::FactValue as F;

/// The kinds that the host does not draw are written by hand from the documentation, with the
/// colors measured here. `known` is the recorded table, which has them.
pub(crate) fn adwaita(measured: &F, known: &F) -> Result<F, String> {
    let made = table::theme(measured, false)?;
    let mut controls = known.at("controls").clone();
    if !controls.is_object() {
        controls = obj([]);
    }
    for (kind, entry) in made.controls {
        controls.put(&kind, entry);
    }
    for (kind, entry) in controls.pairs() {
        let says = |gap: &F| gap.string("what") == Some(table::UNMEASURED);
        if entry.string("source") != Some("measured") && !entry.at("open").items().iter().any(says)
        {
            return Err(format!("{kind} does not say that it is not measured"));
        }
    }
    let mut controls = controls.pairs().to_vec();
    controls.sort_by(|(a, _), (b, _)| a.cmp(b));
    let mut text = known.at("text").clone();
    if !text.is_object() {
        text = obj([]);
    }
    for (name, style) in made.text {
        text.put(name, style);
    }
    let system = format!(
        "GTK {} with libadwaita {}",
        version(measured, "gtk")?,
        version(measured, "libadwaita")?
    );
    let fields = [
        ("schemaVersion", known.field("schemaVersion").cloned()),
        ("look", known.field("look").cloned()),
        ("system", Some(F::Text(system))),
        ("base", Some(base())),
        ("sources", known.field("sources").cloned()),
        ("colors", Some(made.colors)),
        ("text", Some(text)),
        ("glyphs", Some(table::marks(false))),
        ("controls", Some(F::Record(controls))),
    ];
    let kept = fields
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_owned(), value?)));
    Ok(F::Record(kept.collect()))
}

/// GTK's own theme, without libadwaita. It extends no other look: every color of the theme differs
/// from those of `adwaita`, so no entry of it draws the same. A kind the host does not draw is not
/// in the table.
pub(crate) fn gtk(measured: &F) -> Result<F, String> {
    let made = table::theme(measured, true)?;
    let mut base = base();
    base.put("fontMetricsRounding", t("none"));
    let sources = obj([
        (
            "measured",
            t(
                "rules/controls/measured/gtk-default.v1.json (scripts/platforms/gtk-host with DUI_GTK_THEME=gtk)",
            ),
        ),
        (
            "drawn",
            t(
                "scripts/platforms/gtk-default-look/controls.mjs: plain geometry at the ends and strokes the host measured; no icon is copied",
            ),
        ),
        (
            "palette",
            t("https://developer.gnome.org/hig/reference/palette.html"),
        ),
    ]);
    Ok(obj([
        ("schemaVersion", F::numeric(1.)),
        ("look", t("gtk")),
        (
            "system",
            F::Text(format!("GTK {}", version(measured, "gtk")?)),
        ),
        ("base", base),
        ("sources", sources),
        ("colors", made.colors),
        (
            "text",
            F::Record(
                made.text
                    .into_iter()
                    .map(|(name, style)| (name.to_owned(), style))
                    .collect(),
            ),
        ),
        ("glyphs", table::marks(true)),
        ("controls", F::Record(made.controls)),
    ]))
}

fn base() -> F {
    obj([
        ("fontFamily", t("\"Adwaita Sans\", \"Cantarell\"")),
        ("pixelSnapping", t("text-point")),
        ("textWidthRounding", t("whole")),
    ])
}
fn version<'a>(measured: &'a F, of: &str) -> Result<&'a str, String> {
    let version = measured.at("system").string(of);
    version.ok_or_else(|| format!("the measurements name no version of {of}"))
}
