//! What to save in which app, and what must show it.

use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct Plan {
    /// Where `dui serve` listens; its first run is the one to check. Not in a plan that the
    /// check itself sets up ([`crate::start`]).
    #[serde(default)]
    pub viewer: String,
    pub width: u32,
    pub height: u32,
    /// The folder of the app.
    #[serde(default)]
    pub app: PathBuf,
    /// The command that starts the local server of the app at `{port}`, for a set-up.
    #[serde(default)]
    pub server: Vec<String>,
    /// What `dui map` gets beside the folder, for a set-up.
    #[serde(default)]
    pub map: Vec<String>,
    /// The screen that the developer looks at.
    pub shown: String,
    /// A text of the shown screen.
    pub text: Change,
    /// A color of the shown screen, as the class or value of the source.
    pub color: Change,
    /// A text of a component that several screens use.
    pub shared: Change,
    /// A change that the page cannot take while it runs.
    pub reload: Change,
    /// Changes of a stylesheet, and another dui to compare the pictures after them with.
    pub fresh: Option<Fresh>,
    pub seen: Option<Seen>,
    /// Only plans that exercise startup need a known source inventory.
    pub cold: Option<Cold>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Cold {
    pub screens: Vec<String>,
    pub text: String,
    pub heading_px: f64,
    /// A single output directory under the disposable copy.
    pub build: String,
    #[serde(skip)]
    pub started: Option<std::time::Instant>,
}

/// The viewer measurement is opt-in. Existing delivery-only plans need no Chrome.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Seen {
    pub shown_ms: u64,
    pub last_ms: u64,
    pub calm_load: f64,
    pub heading: String,
    pub size: Change,
    pub runtime: Change,
    pub other: Change,
}

#[derive(Deserialize)]
pub struct Fresh {
    /// Starts a second `dui serve` of the same run and server.
    #[serde(default)]
    pub command: Vec<String>,
    /// Where it listens.
    #[serde(default)]
    pub viewer: String,
    /// They are saved one after another, each on top of the others.
    pub styles: Vec<Change>,
}

/// A place in a source file whose value is saved anew.
#[derive(Deserialize)]
pub struct Change {
    /// Relative to the folder of the app.
    pub file: PathBuf,
    /// The place as the file has it; it must be there once.
    pub find: String,
    /// The place with `{}` for the new value.
    pub replace: String,
    /// The values to save, one after another and then from the start. `{n}` in one is the number
    /// of the save in two hexadecimal digits, for values that the page never had before. The
    /// model shows a text as it is, and a color as `shows` says.
    pub values: Vec<String>,
    /// What the model of a changed picture holds for each value, when that is not the value.
    #[serde(default)]
    pub shows: Vec<String>,
    /// The screens that show the place.
    #[serde(default)]
    pub screens: Vec<String>,
}

impl Change {
    pub fn value(&self, save: usize) -> String {
        numbered(&self.values[save % self.values.len()], save)
    }

    pub fn shown(&self, save: usize) -> String {
        let index = save % self.values.len();
        let shown = self.shows.get(index).unwrap_or(&self.values[index]);
        numbered(shown, save)
    }
}

fn numbered(value: &str, save: usize) -> String {
    value.replace("{n}", &format!("{save:02x}"))
}
