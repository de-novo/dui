// The tools supply look tables on first use. A theme, its copied parts and
// its adaptive descendants are resolved without leaving WebAssembly.
use dui_native_map::{
    FactValue as F,
    content::{
        Catalog,
        widgets::theme::{annotated, colors, look::Looks, tint, tonal},
    },
};
use serde::Deserialize;
use serde_json::{Result, to_vec};
use std::sync::OnceLock;

static LOOKS: OnceLock<Looks> = OnceLock::new();

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Theme {
    Install,
    Ready,
    Used,
    Color,
    Apply,
    Seed,
    Tint,
    Shade,
    Text,
    Annotated,
    Dressed,
    Icons,
    Lightness,
}

impl Theme {
    pub fn reply(self, catalog: &Catalog, v: &F) -> Result<Vec<u8>> {
        let str_at = |key: &str| v.string(key).unwrap_or_default();
        let platform = str_at("platform");
        let tree = catalog.tree(platform);
        let view = v.at("view");
        let looks = || {
            LOOKS.get().ok_or_else(|| {
                <serde_json::Error as serde::de::Error>::custom("missing look tables")
            })
        };
        match self {
            Self::Install => to_vec(&LOOKS.set(Looks(v.clone())).is_ok()),
            Self::Ready => {
                let settled = tree.settled(view);
                let empty = Looks(F::Null);
                let tables = if colors::rules(platform).has("beside") {
                    looks()?
                } else {
                    &empty
                };
                to_vec(&(tree.themed(platform, &settled, tables), tree.usual_icons()))
            }
            Self::Used => {
                to_vec(&looks()?.used(str_at("look"), str_at("kind"), v.field("variant")))
            }
            Self::Color => {
                to_vec(&looks()?.color(str_at("look"), str_at("token"), str_at("scheme")))
            }
            Self::Apply => to_vec(&looks()?.apply(v.at("control"), v.at("theme"))),
            Self::Seed => to_vec(&colors::seed_colors(platform, v.at("seed"))),
            Self::Tint => to_vec(&tint::at(platform, view, v.at("around"))),
            Self::Shade => to_vec(&tint::shade(v.at("shade"), str_at("tint"))),
            Self::Text => to_vec(&tree.text_call(v.at("value"))),
            Self::Annotated => to_vec(&annotated::annotated(
                v.at("rule"),
                v.at("value"),
                v.at("args"),
            )),
            Self::Dressed => {
                let dressed = tree.dressed(
                    view.clone(),
                    v.at("theme"),
                    v.at("texts").items(),
                    v.at("icons"),
                );
                let (kind, prepared) = catalog.prepare_widget(dressed.at("node"));
                to_vec(&(dressed, kind, prepared))
            }
            Self::Icons => to_vec(&tree.icons_inside(
                view,
                v.at("around"),
                v.at("control"),
                str_at("slot"),
                v.at("location"),
            )),
            Self::Lightness => {
                let rgb = v.at("color").items();
                let channels =
                    std::array::from_fn(|i| rgb.get(i).and_then(F::number).unwrap_or_default());
                let tone = v.at("tone").number().unwrap_or_default().clamp(0., 100.);
                to_vec(&tonal::Palette::from_rgb(channels).rgb(tone))
            }
        }
    }
}
