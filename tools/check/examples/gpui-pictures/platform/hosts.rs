//! The hosts whose pictures dui is compared with: where each keeps what it measured and drew,
//! and how its cases stand in their pictures.
use super::{Result, json::Json};
use std::{
    env,
    path::{Path, PathBuf},
};

/// How a host gives the tree of a case that sets style values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tree {
    /// Elements with the facts of this toolkit.
    Facts(&'static str),
    /// A layout file of the Android host's application.
    Layout,
}

/// Which look a case is drawn in.
#[derive(Clone, Copy, Debug)]
pub enum Look {
    Named(&'static str),
    /// The one that the case names.
    Own,
    /// The same, but Flutter's material widgets draw in the flutter look, which extends
    /// material3.
    Flutter,
}

/// Which controls size themselves in the room that their frame gives.
#[derive(Clone, Copy, Debug)]
pub enum Room {
    None,
    All,
    /// A control with more than its own box, such as the list under a search bar.
    Inset,
    /// A bubble has a size of its own beside its arrow.
    Width,
    /// A material widget sizes itself in the loose constraints of a column, and its frame holds
    /// the minimum interactive size around it. Cupertino text draws in the test's placeholder
    /// font, whose widths no look knows, so a Cupertino widget takes the frame the host measured.
    /// The overlay of a picker has no text, and keeps a margin of its own in that frame.
    Flutter,
}

/// Which cases are compared with the host.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Compared {
    All,
    /// Not those whose kind has another shape on an iPhone.
    Catalyst,
    /// Not those that only a Mac shows.
    Phone,
}

/// Where the faces are that the host drew with.
#[derive(Clone, Copy, Debug)]
pub enum Fonts {
    Folder(&'static str),
    /// The Roboto faces of the Flutter SDK that the host test loads.
    Flutter,
    /// The Roboto faces the desktop Compose host loaded.
    Compose,
}

/// The size of the window that our picture is drawn in. The light of a shadow stands above the
/// middle of its top edge.
#[derive(Clone, Copy, Debug)]
pub enum Screen {
    Picture,
    /// The screen each picture is cut from (`Host.kt`).
    Compose,
    /// The one that the host names for all its pictures.
    Measured,
}

#[derive(Clone, Copy, Debug)]
pub struct Host {
    /// The platform whose rules give the tint of an app with a color of its own.
    pub platform: Option<&'static str>,
    pub measured: &'static str,
    pub pictures: &'static str,
    pub margin: f64,
    /// The measured color of the window. A Cupertino case of Flutter stands on its own.
    pub window: &'static str,
    /// How many pixels of the compared pictures one point has.
    pub scale: usize,
    /// AppKit lays its views out for the screen of the Mac, also for the pictures at 1x.
    pub screen_scale: Option<usize>,
    /// Whether both sides draw the same faces, so that the shapes of the glyphs tell a word.
    pub has_same_faces: bool,
    /// macOS thickens glyphs for its own screens; the systems of these hosts do not.
    pub has_plain_glyphs: bool,
    /// The host of small trees that show one native value each.
    pub values: Option<&'static str>,
    pub tree: Option<Tree>,
    /// Whose converter reads a case that names a composable with what the app gave it.
    pub toolkit: Option<&'static str>,
    /// Whether a case with a scroll bar draws it all the time.
    pub has_environment: bool,
    pub has_selection: bool,
    pub compared: Compared,
    pub room: Room,
    pub look: Option<Look>,
    /// The function that says what a picture of the host cannot show.
    pub limit: Option<&'static str>,
    /// Whether the host has a table of its own in place of the one with an iPhone's values.
    pub has_own_look: bool,
    /// The engine behind `flutter test` has a view of 3 device pixels per dp, whatever ratio the
    /// test asks for, and `Canvas.drawShadow` takes the light in device pixels. So a shadow in a
    /// 1x picture is that of a box three times as high.
    pub raised: Option<f64>,
    pub fonts: Option<Fonts>,
    pub screen: Screen,
}

const BASE: Host = Host {
    platform: None,
    measured: "",
    pictures: "",
    margin: 8.0,
    window: "window",
    scale: 1,
    screen_scale: None,
    has_same_faces: false,
    has_plain_glyphs: false,
    values: None,
    tree: None,
    toolkit: None,
    has_environment: false,
    has_selection: false,
    compared: Compared::All,
    room: Room::None,
    look: None,
    limit: None,
    has_own_look: false,
    raised: None,
    fonts: None,
    screen: Screen::Picture,
};

const UIKIT: Host = Host {
    platform: Some("ios"),
    has_same_faces: true,
    measured: "rules/controls/measured/uikit.v1.json",
    pictures: "target/uikit-host/pictures",
    window: "systemBackground",
    compared: Compared::Catalyst,
    room: Room::Inset,
    limit: Some("limitOfMac"),
    has_own_look: true,
    ..BASE
};
const FLUTTER: Host = Host {
    measured: "rules/controls/measured/flutter.v1.json",
    pictures: "target/flutter-host/pictures",
    window: "surface",
    look: Some(Look::Flutter),
    room: Room::Flutter,
    raised: Some(3.0),
    fonts: Some(Fonts::Flutter),
    ..BASE
};
/// GTK 4 with libadwaita, drawn by scripts/platforms/gtk-host on Linux; its output folder is
/// copied here with the fonts it drew with.
const GTK: Host = Host {
    measured: "rules/controls/measured/gtk.v1.json",
    pictures: "target/gtk-host/pictures",
    look: Some(Look::Named("adwaita")),
    fonts: Some(Fonts::Folder("target/gtk-host/fonts")),
    has_plain_glyphs: true,
    ..BASE
};
/// Android's own views, drawn by layoutlib in the device's own theme.
const ANDROID: Host = Host {
    measured: "rules/controls/measured/android.v1.json",
    pictures: "target/android-host/pictures",
    scale: 2,
    look: Some(Look::Named("android-views")),
    room: Room::All,
    fonts: Some(Fonts::Folder("target/android-host/fonts")),
    screen: Screen::Measured,
    has_plain_glyphs: true,
    ..BASE
};
const FLUTTER_STYLES: Host = Host {
    measured: "rules/controls/measured/flutter-styles.v1.json",
    pictures: "target/flutter-host/styles/pictures",
    tree: Some(Tree::Facts("Flutter")),
    has_environment: true,
    has_selection: true,
    ..FLUTTER
};

pub const HOSTS: [(&str, Host); 24] = [
    (
        "appkit",
        Host {
            platform: Some("macos"),
            measured: "rules/controls/measured/appkit.v1.json",
            pictures: "target/appkit-host/pictures",
            window: "windowBackgroundColor",
            has_same_faces: true,
            screen_scale: Some(2),
            ..BASE
        },
    ),
    // The values that only AppKit has.
    (
        "appkit-values",
        Host {
            measured: "rules/controls/measured/appkit-values.v1.json",
            pictures: "target/appkit-values/pictures",
            scale: 2,
            values: Some("appkit"),
            ..BASE
        },
    ),
    // Ordered truncation settings on a macOS CATextLayer.
    (
        "appkit-values-truncation",
        Host {
            measured: "target/appkit-values-truncation/measured.v1.json",
            pictures: "target/appkit-values-truncation/pictures",
            margin: 0.0,
            values: Some("appkit"),
            ..BASE
        },
    ),
    // Both hosts of stripes record their table's actual row frames on macOS.
    (
        "appkit-values-stripes",
        Host {
            measured: "target/appkit-values-stripes/measured.v1.json",
            pictures: "target/appkit-values-stripes/pictures",
            values: Some("appkit"),
            ..BASE
        },
    ),
    (
        "swiftui-stripes",
        Host {
            measured: "target/swiftui-stripes/measured.v1.json",
            pictures: "target/swiftui-stripes/pictures",
            values: Some("appkit"),
            ..BASE
        },
    ),
    // SwiftUI ImageRenderer and the same SDK calls as facts, from
    // scripts/platforms/swiftui-corners.swift.
    (
        "swiftui-corners",
        Host {
            measured: "target/swiftui-corners/measured.v1.json",
            pictures: "target/swiftui-corners/pictures",
            margin: 20.0,
            tree: Some(Tree::Facts("macOS")),
            ..BASE
        },
    ),
    ("uikit", UIKIT),
    // The cases of the UIKit host that the runtime of an iPhone draws (uikit-phone.mjs).
    (
        "uikit-phone",
        Host {
            measured: "rules/controls/measured/uikit-phone.v1.json",
            pictures: "target/uikit-phone/pictures",
            look: Some(Look::Named("uikit")),
            scale: 3,
            compared: Compared::Phone,
            has_own_look: false,
            limit: Some("limitOfPhone"),
            has_plain_glyphs: true,
            ..UIKIT
        },
    ),
    // Small trees of UIKit's own objects that show one native value each, for the values that
    // no browser can show. Catalyst draws every layer with two pixels for a point and shrinks a
    // picture at 1x.
    (
        "uikit-values",
        Host {
            measured: "rules/controls/measured/uikit-values.v1.json",
            pictures: "target/uikit-values/pictures",
            scale: 2,
            values: Some("uikit"),
            has_own_look: true,
            ..BASE
        },
    ),
    // The same cases and the materials on a simulated iPhone.
    (
        "iphone-values",
        Host {
            measured: "rules/controls/measured/iphone-values.v1.json",
            pictures: "target/iphone-values/pictures",
            scale: 2,
            values: Some("iphone"),
            has_plain_glyphs: true,
            ..BASE
        },
    ),
    // The panels that iOS lays out itself, cut from pictures of a simulated iPhone. A panel
    // reaches to the sides of the screen.
    (
        "ios-panels",
        Host {
            measured: "rules/controls/measured/ios-panels.v1.json",
            pictures: "target/ios-panels/pictures",
            scale: 3,
            margin: 0.0,
            window: "",
            room: Room::Width,
            look: Some(Look::Named("uikit")),
            ..BASE
        },
    ),
    // The same of an iPad, whose window is wide enough for columns.
    (
        "ipad-panels",
        Host {
            measured: "rules/controls/measured/ipad-panels.v1.json",
            pictures: "target/ipad-panels/pictures",
            scale: 2,
            margin: 0.0,
            window: "",
            look: Some(Look::Named("uikit")),
            ..BASE
        },
    ),
    ("flutter", FLUTTER),
    ("flutter-styles", FLUTTER_STYLES),
    // Unfocused EditableText with explicit custom masks and a plain control.
    (
        "flutter-text-mask",
        Host {
            measured: "target/flutter-text-mask/measured.v1.json",
            pictures: "target/flutter-text-mask/pictures",
            ..FLUTTER_STYLES
        },
    ),
    // Desktop Compose draws Material 3 with Skia on the JVM. Each composable sizes itself, and
    // its frame holds the 48dp minimum interactive size.
    (
        "compose",
        Host {
            has_same_faces: true,
            toolkit: Some("Compose"),
            measured: "rules/controls/measured/compose.v1.json",
            pictures: "target/compose-host/pictures",
            window: "surface",
            look: Some(Look::Own),
            screen: Screen::Compose,
            room: Room::All,
            fonts: Some(Fonts::Compose),
            ..BASE
        },
    ),
    // The composables of the Android host that set style values (android-controls.mjs --compose).
    (
        "compose-styles",
        Host {
            measured: "rules/controls/measured/compose-styles.v1.json",
            pictures: "target/android-host/compose/drawn/pictures",
            tree: Some(Tree::Facts("Compose")),
            fonts: Some(Fonts::Folder("target/android-host/compose/drawn/fonts")),
            ..ANDROID
        },
    ),
    ("gtk", GTK),
    // The same host with GTK's own theme (DUI_GTK_THEME=gtk).
    (
        "gtk-default",
        Host {
            measured: "rules/controls/measured/gtk-default.v1.json",
            pictures: "target/gtk-default-host/pictures",
            look: Some(Look::Named("gtk")),
            fonts: Some(Fonts::Folder("target/gtk-default-host/fonts")),
            ..GTK
        },
    ),
    // The cases of the GTK host that set style values (DUI_GTK_RUN=styles).
    (
        "gtk-styles",
        Host {
            measured: "rules/controls/measured/gtk-styles.v1.json",
            pictures: "target/gtk-host/styles/pictures",
            tree: Some(Tree::Facts("GTK")),
            has_environment: true,
            fonts: Some(Fonts::Folder("target/gtk-host/styles/fonts")),
            ..GTK
        },
    ),
    ("android", ANDROID),
    // Material Components for Android, drawn by the same host (android-controls.mjs --material).
    (
        "android-material",
        Host {
            measured: "rules/controls/measured/android-material.v1.json",
            pictures: "target/android-host/material/drawn/pictures",
            look: Some(Look::Named("android-material")),
            ..ANDROID
        },
    ),
    // The same library in its design before Material 3 (--material --older).
    (
        "android-material2",
        Host {
            measured: "rules/controls/measured/android-material2.v1.json",
            pictures: "target/android-host/material/older/pictures",
            look: Some(Look::Named("android-material2")),
            ..ANDROID
        },
    ),
    // The layouts of the same host's small application (android-controls.mjs --layouts), each
    // with a style value of its own; the model is what the converter makes of the layout.
    (
        "android-layouts",
        Host {
            measured: "rules/controls/measured/android-layouts.v1.json",
            pictures: "target/android-host/layouts/pictures",
            tree: Some(Tree::Layout),
            has_environment: true,
            ..ANDROID
        },
    ),
];

impl Host {
    pub fn named(name: &str) -> Result<Host> {
        let known = HOSTS.iter().find(|(known, _)| *known == name);
        let names = || HOSTS.map(|(name, _)| name).join("|");
        let unknown = || format!("unknown host {name}, expected {}", names());
        Ok(known.ok_or_else(unknown)?.1)
    }

    /// The look of the host's own cases.
    pub fn look_of<'a>(&self, name: &'a str, one: &'a Json) -> &'a str {
        let own = one["look"].str();
        match self.look {
            Some(Look::Named(look)) => look,
            Some(Look::Flutter) if own == Some("material3") => "flutter",
            Some(Look::Flutter | Look::Own) => own.unwrap_or(name),
            None => name,
        }
    }

    pub fn window_of(&self, one: &Json) -> &'static str {
        let is_flutter = matches!(self.look, Some(Look::Flutter));
        if is_flutter && one["look"].is("cupertino") {
            "systemBackground"
        } else {
            self.window
        }
    }

    pub fn frames_room(&self, one: &Json) -> bool {
        match self.room {
            Room::None => false,
            Room::All => true,
            Room::Inset => one["given"].has("inset"),
            Room::Width => one["given"].has("width"),
            Room::Flutter => one["look"].is("material3") || one["kind"].is("picker-overlay"),
        }
    }

    /// Whether the texts of a case are in San Francisco.
    pub fn is_in_san_francisco(&self, one: &Json) -> bool {
        matches!(self.look, Some(Look::Flutter)) && one["look"].is("cupertino")
    }

    pub fn fonts(&self, repo: &Path) -> Result<Option<PathBuf>> {
        Ok(match self.fonts {
            Some(Fonts::Folder(folder)) => Some(repo.join(folder)),
            Some(Fonts::Flutter) => {
                let flutter = env::var_os("DUI_FLUTTER").filter(|name| !name.is_empty());
                let flutter = PathBuf::from(flutter.ok_or("DUI_FLUTTER must name the flutter command of an installed SDK, whose fonts the host drew with")?);
                let sdk = flutter.parent().ok_or("DUI_FLUTTER names no file")?;
                Some(sdk.join("cache/artifacts/material_fonts"))
            }
            Some(Fonts::Compose) => Some(compose_fonts(repo)?),
            None => None,
        })
    }
}

/// The folder of the Roboto files dui draws with: the damascene-fonts-roboto crate in Cargo's
/// registry, unless DUI_COMPOSE_FONTS names another.
fn compose_fonts(repo: &Path) -> Result<PathBuf> {
    let given = |name: &str| env::var_os(name).filter(|value| !value.is_empty());
    if let Some(fonts) = given("DUI_COMPOSE_FONTS") {
        return Ok(fonts.into());
    }
    let lock = std::fs::read_to_string(repo.join("adapters/render-gpui/Cargo.lock"))?;
    let version = lock
        .split_once("name = \"damascene-fonts-roboto\"\nversion = \"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map_or("undefined", |(version, _)| version);
    let home = env::home_dir().unwrap_or_default();
    let cargo = given("CARGO_HOME").map_or_else(|| home.join(".cargo"), PathBuf::from);
    let mut found = Vec::new();
    for index in std::fs::read_dir(cargo.join("registry/src"))? {
        let name = format!("damascene-fonts-roboto-{version}");
        let fonts = index?.path().join(name).join("fonts");
        if fonts.join("Roboto-Regular.ttf").exists() {
            found.push(fonts);
        }
    }
    found.into_iter().min().ok_or_else(|| "no damascene-fonts-roboto in Cargo's registry; build render-gpui or set DUI_COMPOSE_FONTS".into())
}
