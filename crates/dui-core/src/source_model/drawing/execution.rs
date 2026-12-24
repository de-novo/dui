//! How a picture was made by running a program of the app, such as a shader.
//!
//! A shader is code: its picture is known only after it ran. A host of the platform's own
//! toolchain runs it and writes the picture as an archive file. This record holds all that
//! went into it, so that another run with the same record gives the same picture, and any
//! difference (another size, argument or state) means that the program has to run again.
//! A renderer paints the picture and does not look at the record.

use super::check::rgba;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The run that made a picture.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PictureExecution {
    /// The host that ran the programs, such as `SwiftUI ImageRenderer`.
    pub host: String,
    /// The versions of the system and the tools that decide the picture.
    pub tools: Vec<ExecutionTool>,
    /// The platform the app is built for, such as `iOS`.
    pub app_platform: String,
    /// Why the picture may differ from the one of the app's own platform: the host is another
    /// platform and nobody compared the two. Absent when they are the same or were compared.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unverified: Option<String>,
    /// The programs in the order they ran, each on the picture of the one before. A `filter`
    /// names the pictures it reads instead, so that the filters can be any graph.
    pub programs: Vec<ExecutedProgram>,
    /// Whether the picture starts at the origin of the filters' space instead of where their
    /// result starts, as AppKit draws an `NSImage` of a Core Image recipe.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub from_origin: bool,
    /// The pictures the first program read, in painting order: one for each thing the content
    /// paints when the platform runs the program on each alone, as SwiftUI does, or one for
    /// all of it. None when no program reads content.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub content_sha256: Vec<String>,
    /// The size of the content in points, and the pixels in a point.
    pub width: f64,
    pub height: f64,
    pub scale: f64,
    /// The time the programs were given, when the app gives them one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ms: Option<f64>,
    /// The picture the run wrote.
    pub sha256: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutionTool {
    pub name: String,
    pub version: String,
}

/// One program with its inputs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ExecutedProgram {
    pub effect: ProgramEffect,
    pub function: String,
    /// The source or library file that holds the function. A `filter` is part of the system,
    /// whose version the tools say, and has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub library_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<ProgramArgument>,
    /// The inputs of a `filter` that the app sets, by their keys.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub inputs: BTreeMap<String, ProgramArgument>,
    /// How far from its own place the program may read, in points across and down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_sample_offset: Option<[f64; 2]>,
    /// Whether the platform spreads the rounding of the colors over the pixels (SwiftUI
    /// `Shader.dithersColor`).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub dithers_color: bool,
}

/// What a program gives for each point: a color from the one there (`color`), the place to
/// read from (`distortion`), a color from any part of the content (`layer`), or a color
/// without any content (`paint`). A `filter` is one of the system's own, such as Core Image's
/// `CIGaussianBlur`, and gives a picture from its `inputs`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProgramEffect {
    Color,
    Distortion,
    Layer,
    Paint,
    Filter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ProgramArgument {
    /// One to four numbers that are one value of the program.
    Float {
        values: Vec<f64>,
    },
    FloatArray {
        values: Vec<f64>,
    },
    /// `#rrggbbaa`
    Color {
        color: String,
    },
    ColorArray {
        colors: Vec<String>,
    },
    /// The rectangle of the content.
    BoundingRect,
    /// A picture or other bytes.
    Image {
        sha256: String,
    },
    Data {
        sha256: String,
    },
    Text {
        text: String,
    },
    /// The picture of an earlier program, by its place in the list.
    Result {
        program: usize,
    },
    /// The rectangle `x y width height` that a picture takes, one of a file or a result.
    Extent {
        of: Box<ProgramArgument>,
    },
}

impl ProgramArgument {
    fn first_invalid(&self) -> Option<&'static str> {
        match self {
            Self::Float { values } => (!(1..=4).contains(&values.len()))
                .then_some("a float argument of a program has one to four numbers"),
            Self::FloatArray { .. } | Self::BoundingRect => None,
            Self::Color { color } => rgba(color),
            Self::ColorArray { colors } => colors.iter().find_map(|color| rgba(color)),
            Self::Image { sha256: hash } | Self::Data { sha256: hash } => sha256(hash),
            Self::Text { .. } | Self::Result { .. } => None,
            Self::Extent { of } => match **of {
                Self::Image { .. } | Self::Result { .. } => of.first_invalid(),
                Self::Float { .. }
                | Self::FloatArray { .. }
                | Self::Color { .. }
                | Self::ColorArray { .. }
                | Self::BoundingRect
                | Self::Data { .. }
                | Self::Text { .. }
                | Self::Extent { .. } => Some("an extent is one of a picture"),
            },
        }
    }

    /// The program whose picture the argument reads.
    fn result(&self) -> Option<usize> {
        match self {
            Self::Result { program } => Some(*program),
            Self::Extent { of } => of.result(),
            Self::Float { .. }
            | Self::FloatArray { .. }
            | Self::Color { .. }
            | Self::ColorArray { .. }
            | Self::BoundingRect
            | Self::Image { .. }
            | Self::Data { .. }
            | Self::Text { .. } => None,
        }
    }
}

impl PictureExecution {
    /// The first problem of the record of the picture `asset`.
    pub(super) fn first_invalid(&self, asset: &str) -> Option<&'static str> {
        let blank = |text: &String| text.trim().is_empty();
        if blank(&self.host)
            || blank(&self.app_platform)
            || self.unverified.as_ref().is_some_and(blank)
            || self
                .tools
                .iter()
                .any(|tool| blank(&tool.name) || blank(&tool.version))
        {
            return Some("the host, tools and platform of an execution have names");
        }
        if self.tools.is_empty() || self.programs.is_empty() {
            return Some("an execution names its tools and its programs");
        }
        if [self.width, self.height, self.scale]
            .iter()
            .any(|side| *side <= 0.0)
        {
            return Some("an execution has a positive size and scale");
        }
        if self.time_ms.is_some_and(|time| time < 0.0) {
            return Some("the time of an execution cannot be negative");
        }
        if asset != format!("asset-{}.png", self.sha256) {
            return Some("an executed picture is the file asset-<sha256>.png of its record");
        }
        sha256(&self.sha256)
            .or_else(|| self.content_sha256.iter().find_map(|hash| sha256(hash)))
            .or_else(|| {
                self.programs
                    .iter()
                    .enumerate()
                    .find_map(|(at, program)| program.first_invalid(at))
            })
            .or_else(|| {
                (self.content_sha256.is_empty()
                    && self
                        .programs
                        .first()
                        .is_some_and(|one| one.effect.reads_content()))
                .then_some("a program that reads content needs the hash of that content")
            })
    }
}

impl ProgramEffect {
    fn reads_content(self) -> bool {
        match self {
            Self::Color | Self::Distortion | Self::Layer => true,
            Self::Paint | Self::Filter => false,
        }
    }
}

impl ExecutedProgram {
    /// The first problem of the program at `place` in the list.
    fn first_invalid(&self, place: usize) -> Option<&'static str> {
        if self.function.trim().is_empty() {
            return Some("an executed program names its function");
        }
        if self
            .max_sample_offset
            .is_some_and(|offset| offset.iter().any(|side| *side < 0.0))
        {
            return Some("a sample offset cannot be negative");
        }
        let is_filter = self.effect == ProgramEffect::Filter;
        if is_filter == self.library_sha256.is_some() {
            return Some("a program names its library, and a filter of the system has none");
        }
        if is_filter && !self.arguments.is_empty() || !is_filter && !self.inputs.is_empty() {
            return Some("a filter has inputs and any other program arguments");
        }
        let mut given = self.arguments.iter().chain(self.inputs.values());
        if given
            .clone()
            .filter_map(ProgramArgument::result)
            .any(|program| !is_filter || program >= place)
        {
            return Some("a filter reads the result of an earlier program");
        }
        self.library_sha256
            .as_deref()
            .and_then(sha256)
            .or_else(|| given.find_map(ProgramArgument::first_invalid))
    }
}

fn sha256(hash: &str) -> Option<&'static str> {
    (hash.len() != 64
        || !hash
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f')))
    .then_some("a hash of an execution is lowercase hex SHA-256")
}

#[cfg(test)]
mod tests {
    use super::super::Drawing;
    use serde_json::{Value, json};

    fn drawing() -> Value {
        let hash = "a".repeat(64);
        json!({
            "source": "swiftui-graphics-context", "width": 92.0, "height": 40.0,
            "replacesElement": {"x": -6.0, "y": 0.0, "width": 80.0, "height": 40.0},
            "commands": [{"op": "image", "x": 0.0, "y": 0.0, "width": 92.0, "height": 40.0,
                "opacity": 1.0, "blend": "source-over",
                "image": {"kind": "asset", "asset": format!("asset-{hash}.png"), "execution": {
                    "host": "SwiftUI ImageRenderer",
                    "tools": [{"name": "macOS", "version": "26.5"}],
                    "appPlatform": "macOS",
                    "programs": [{"effect": "distortion", "function": "wave",
                        "librarySha256": hash, "maxSampleOffset": [6.0, 0.0],
                        "arguments": [{"kind": "float", "values": [1.0, 2.0]},
                            {"kind": "boundingRect"}]}],
                    "contentSha256": [hash], "width": 80.0, "height": 40.0, "scale": 2.0,
                    "timeMs": 0.0, "sha256": hash
                }}}]
        })
    }

    fn problem(value: Value) -> Option<String> {
        let read: Result<Drawing, _> = serde_json::from_value(value);
        match read {
            Ok(drawing) => drawing.first_invalid().map(|(at, _)| at),
            Err(error) => Some(error.to_string()),
        }
    }

    #[test]
    fn an_executed_picture_keeps_all_that_decides_it() {
        assert_eq!(problem(drawing()), None);
        let read: Drawing = serde_json::from_value(drawing()).expect("drawing");
        assert_eq!(serde_json::to_value(&read).expect("json"), drawing());
        for (at, value) in [
            ("/sha256", json!("b".repeat(64))),
            ("/contentSha256", json!([])),
            ("/programs", json!([])),
            ("/programs/0/librarySha256", json!("abc")),
            ("/programs/0/arguments/0/values", json!([])),
            ("/tools", json!([])),
            ("/scale", json!(0.0)),
            ("/unverified", json!(" ")),
        ] {
            let mut bad = drawing();
            bad["commands"][0]["image"]["execution"]["unverified"] = json!("not compared");
            let record = &mut bad["commands"][0]["image"]["execution"];
            *record.pointer_mut(at).expect("pointer") = value;
            assert_eq!(problem(bad).as_deref(), Some("/commands/0"), "{at}");
        }
    }

    #[test]
    fn the_pictures_of_the_shader_host_are_valid_drawings() {
        let text = include_str!("../../../../../fixtures/native-shaders/drawings.json");
        let recorded: Value = serde_json::from_str(text).expect("fixture");
        let cases = recorded["cases"].as_object().expect("cases");
        assert_eq!(cases.len(), 13);
        for (name, case) in cases {
            assert_eq!(problem(case.clone()), None, "{name}");
        }
    }

    #[test]
    fn the_pictures_of_the_core_image_host_are_valid_drawings() {
        let text = include_str!("../../../../../fixtures/native-core-image/drawings.json");
        let recorded: Value = serde_json::from_str(text).expect("fixture");
        let cases = recorded["cases"].as_object().expect("cases");
        assert_eq!(cases.len(), 11);
        for (name, case) in cases {
            assert_eq!(problem(case.clone()), None, "{name}");
        }
    }

    #[test]
    fn a_filter_reads_only_what_was_made_before_it() {
        let hash = "a".repeat(64);
        let filters = |second: Value| {
            let mut made = drawing();
            let record = &mut made["commands"][0]["image"]["execution"];
            record["contentSha256"] = json!([]);
            record["programs"] = json!([
                {"effect": "filter", "function": "CIGaussianBlur", "inputs": {
                    "inputImage": {"kind": "image", "sha256": hash},
                    "inputRadius": {"kind": "float", "values": [2.0]}}},
                second
            ]);
            made
        };
        let crop = |of: Value| {
            json!({"effect": "filter", "function": "CICrop", "inputs": {
                "inputImage": {"kind": "result", "program": 0},
                "inputRectangle": {"kind": "extent", "of": of}}})
        };
        let earlier = json!({"kind": "result", "program": 0});
        let mut good = filters(crop(earlier.clone()));
        good["commands"][0]["image"]["execution"]["fromOrigin"] = json!(true);
        assert_eq!(problem(good.clone()), None);
        good["commands"][0]["image"]["execution"]
            .as_object_mut()
            .expect("record")
            .remove("contentSha256");
        let read: Drawing = serde_json::from_value(good.clone()).expect("drawing");
        assert_eq!(serde_json::to_value(&read).expect("json"), good);
        let mut library = crop(earlier.clone());
        library["librarySha256"] = json!(hash);
        let mut arguments = crop(earlier);
        arguments["arguments"] = json!([{"kind": "boundingRect"}]);
        for bad in [
            crop(json!({"kind": "result", "program": 1})),
            crop(json!({"kind": "text", "text": "Q"})),
            library,
            arguments,
        ] {
            assert_eq!(problem(filters(bad)).as_deref(), Some("/commands/0"));
        }
    }

    #[test]
    fn a_drawing_that_replaces_its_element_has_a_box_and_no_content() {
        let mut empty = drawing();
        empty["replacesElement"]["width"] = json!(0.0);
        assert_eq!(problem(empty).as_deref(), Some("/replacesElement"));
        let mut content = drawing();
        content["commands"] = json!([{"op": "content"}]);
        assert_eq!(problem(content).as_deref(), Some("/replacesElement"));
    }
}
