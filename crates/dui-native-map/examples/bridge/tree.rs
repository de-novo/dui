use dui_native_map::{
    FactValue as F,
    content::{
        Catalog,
        widgets::{apple, apple::appearance, layout, panes, placement, selection},
    },
};
use serde::Deserialize;
use serde_json::{Result, to_vec};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Tree {
    Layout,
    Context,
    Implied,
    Scroll,
    Selection,
    Select,
    Settle,
    Call,
    Window,
    Arrange,
    Children,
    Overlay,
    Anchored,
    Beside,
    Standing,
    Bar,
    Top,
    TabNumbers,
    Tint,
    Label,
    Ground,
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
            Self::Layout => to_vec(&tree.layout(view)),
            Self::Context => to_vec(&tree.placed(view, v.at("outer"), v.at("lengths"))),
            Self::Implied => to_vec(&tree.implied(view)),
            Self::Scroll => to_vec(&layout::scroll(items, v.at("style"), v.at("from"))),
            Self::Selection => to_vec(&selection::read(v.at("value"), rule)),
            Self::Select => to_vec(&selection::apply(
                view,
                v.at("selected"),
                v.at("occupied") == &F::Bool(true),
            )),
            Self::Settle => to_vec(&tree.settled(v)),
            Self::Call => to_vec(&tree.call(
                v.string("type").unwrap_or_default(),
                v.string("name").unwrap_or_default(),
            )),
            Self::Window => {
                to_vec(&tree.window(view, v.at("parent"), v.at("root") == &F::Bool(true)))
            }
            Self::Arrange => to_vec(&tree.arrange(view.clone(), v.at("theme"))),
            Self::Children => to_vec(&tree.children(view, items, v.at("style"))),
            Self::Overlay => to_vec(&placement::layer(place, items)),
            Self::Anchored => to_vec(&placement::anchored(place)),
            Self::Beside => to_vec(&placement::beside(
                view,
                items,
                v.string("edge").unwrap_or_default(),
                alignment,
                v.at("gap"),
            )),
            Self::Standing => to_vec(&placement::standing(view, alignment)),
            Self::Bar => to_vec(&apple::arrange(
                v.at("slots"),
                v.string("kind").unwrap_or_default(),
                v.at("values"),
            )),
            Self::Top => to_vec(&apple::top(items, v.at("bar"))),
            Self::TabNumbers => to_vec(&appearance::numbers(v.at("bar"))),
            Self::Tint => to_vec(&appearance::tint(view)),
            Self::Label => to_vec(&appearance::label(view, rule, v.at("color"))),
            Self::Ground => to_vec(&appearance::ground(view, v.at("alignment"))),
            Self::Panes => to_vec(&panes::panes(v.at("items"), rule)),
            Self::Column => to_vec(&panes::column(v.at("width"), rule, v.at("given"))),
        }
    }
}
