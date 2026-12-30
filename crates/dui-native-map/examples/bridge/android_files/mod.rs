//! What the XML files of an Android application say: the facts of a layout or drawable with their
//! exact places, and the resources that a layout names. A view of a layout is not built here.
mod layout;
mod resources;
#[cfg(test)]
mod tests;
mod values;

use dui_native_map::FactValue as F;
use roxmltree::Node;
use serde::Deserialize;

pub use layout::read as layout;
#[cfg(test)]
pub use resources::literal;
pub use resources::read as resources;

/// One file, by its path in the project or in the folder of the resources.
#[derive(Deserialize)]
pub struct File {
    pub file: String,
    pub text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Request {
    Layout(File),
    Resources(Vec<File>),
}

impl Request {
    /// The answer, or the reason that a file cannot be read.
    pub fn reply(self) -> serde_json::Result<Vec<u8>> {
        let read = match self {
            Self::Layout(File { file, text }) => layout(&file, &text),
            Self::Resources(files) => resources(&files),
        };
        serde_json::to_vec(&match read {
            Ok(value) => F::object([("read", value)]),
            Err(error) => F::object([("error", text(error))]),
        })
    }
}

const ANDROID: &str = "http://schemas.android.com/apk/res/android";

/// The name of an element or attribute, after the address of its namespace if it has one.
fn full_name(namespace: Option<&str>, name: &str) -> String {
    namespace.map_or_else(|| name.to_owned(), |space| format!("{space} {name}"))
}

fn elements<'a, 'input>(node: Node<'a, 'input>) -> impl Iterator<Item = Node<'a, 'input>> {
    node.children().filter(Node::is_element)
}

fn text(value: impl Into<String>) -> F {
    F::Text(value.into())
}
