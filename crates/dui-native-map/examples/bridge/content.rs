// One catalog per WebAssembly instance. Only the Node caller supplies
// the concept directory, once before reading its first widget.
use dui_native_map::{
    FactValue as F,
    content::{self, arguments, bindings, masks},
};
use serde::Deserialize;
use serde_json::{Result, to_vec};
use std::sync::OnceLock;
#[path = "calendar.rs"]
mod calendar;
#[path = "theme.rs"]
mod theme;
#[path = "tree.rs"]
mod tree;

static CATALOG: OnceLock<content::Catalog> = OnceLock::new();

pub fn install(value: &F) -> Result<Vec<u8>> {
    let catalog =
        content::compile(value.items()).map_err(<serde_json::Error as serde::de::Error>::custom)?;
    let bytes = to_vec(&catalog)?;
    let _ = CATALOG.set(catalog);
    Ok(bytes)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Widget {
    Step,
    Tree(tree::Tree),
    Calendar(calendar::Calendar),
    Theme(theme::Theme),
    Plan(arguments::Pass),
    Control,
    Styled,
    Facts,
    Entry,
    Declarations,
    Dialog,
    States,
    Offered,
    Starts,
    Password(content::password::Action),
    LastLetter,
    Naming,
    Holds,
    Mask,
}

impl Widget {
    pub fn reply(self, v: &F) -> Result<Vec<u8>> {
        let catalog = || {
            CATALOG.get().ok_or_else(|| {
                <serde_json::Error as serde::de::Error>::custom("missing content tables")
            })
        };
        match self {
            Self::Tree(op) => op.reply(catalog()?, v),
            Self::Step => to_vec(&catalog()?.step(v)),
            Self::Calendar(op) => op.reply(v),
            Self::Theme(op) => op.reply(catalog()?, v),
            Self::Plan(pass) => to_vec(&catalog()?.plan(v, pass)),
            Self::Control => to_vec(&catalog()?.control(v)),
            Self::Styled => to_vec(&catalog()?.styled_kind(v)),
            Self::Facts => to_vec(&bindings::with_facts(
                v.at("control"),
                v.at("facts").items(),
            )),
            Self::Entry => to_vec(&bindings::entry(v.at("rule"), v.at("parent"))),
            Self::States => to_vec(&content::environment::states(
                v.at("env"),
                catalog()?
                    .environment(v.string("platform").unwrap_or_default())
                    .at("values"),
                v.at("control"),
            )),
            Self::Dialog => {
                let buttons = v
                    .at("buttons")
                    .items()
                    .iter()
                    .map(|v| v == &F::Bool(true))
                    .collect::<Vec<_>>();
                to_vec(&content::dialog::slots(
                    v.at("slots"),
                    v.at("rule"),
                    &buttons,
                ))
            }
            Self::Offered => to_vec(&content::sheet::offered(
                v.at("content").items(),
                v.at("rule"),
                v.at("size"),
            )),
            Self::Starts => to_vec(&content::sheet::starts(v.at("rule"), v.at("value")).as_slice()),
            Self::Password(action) => to_vec(&action.read(v)),
            Self::LastLetter => to_vec(&content::password::revealed(
                v.at("text").items(),
                v.string("mask").unwrap_or_default(),
            )),
            Self::Declarations => to_vec(&arguments::declarations(v)),
            Self::Naming => to_vec(&arguments::naming(v)),
            Self::Holds => to_vec(&arguments::holds(v.at("rule"), v.at("given"))),
            Self::Mask => to_vec(&masks::bits(v)),
        }
    }
}
