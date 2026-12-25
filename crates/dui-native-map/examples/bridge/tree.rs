use dui_native_map::{
    FactValue as F,
    content::{
        Catalog,
        widgets::{panes, placement, tips},
    },
};
use serde::Deserialize;
use serde_json::{Result, to_vec};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tree {
    Settle,
    Call,
    Tip,
    Overlay,
    Anchored,
    Menu,
    Beside,
    Standing,
    Aligned,
    Panes,
    Column,
}

impl Tree {
    pub fn reply(self, catalog: &Catalog, v: &F) -> Result<Vec<u8>> {
        let tree = catalog.tree(v.string("platform").unwrap_or_default());
        let view = v.at("view");
        let items = v.at("items").items();
        let alignment = v.string("alignment").unwrap_or("center");
        let place = v.string("place").unwrap_or_default();
        let rule = v.at("rule");
        match self {
            Self::Settle => to_vec(&tree.settled(v)),
            Self::Call => to_vec(&tree.call(
                v.string("type").unwrap_or_default(),
                v.string("name").unwrap_or_default(),
            )),
            Self::Tip => to_vec(&tips::beside(view, rule)),
            Self::Overlay => to_vec(&placement::layer(place, items)),
            Self::Anchored => to_vec(&placement::anchored(place)),
            Self::Menu => to_vec(&placement::menu(rule)),
            Self::Beside => to_vec(&placement::beside(
                view,
                items,
                v.string("edge").unwrap_or_default(),
                alignment,
                v.at("gap"),
            )),
            Self::Standing => to_vec(&placement::standing(view, alignment)),
            Self::Aligned => to_vec(&placement::aligned(items, alignment, false, &F::Null)),
            Self::Panes => to_vec(&panes::panes(v.at("items"), rule)),
            Self::Column => to_vec(&panes::column(v.at("width"), rule, v.at("given"))),
        }
    }
}
