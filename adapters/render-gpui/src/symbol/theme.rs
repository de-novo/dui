//! Icons by name from the installed icon theme, as GTK and Qt look them up (freedesktop
//! Icon Theme Specification). The renderer reads the scalable files and no size directory.

/// The SVG file of a name, or `None` where no theme is installed.
#[cfg(not(target_family = "wasm"))]
pub(super) fn file(name: &str) -> Option<String> {
    use std::path::PathBuf;
    // A name from the model is one file name, not a path.
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return None;
    }
    let data = std::env::var("XDG_DATA_DIRS")
        .ok()
        .filter(|dirs| !dirs.is_empty())
        .unwrap_or_else(|| "/usr/local/share:/usr/share:/opt/homebrew/share".to_owned());
    let mut roots: Vec<PathBuf> = std::env::split_paths(&data).collect();
    if let Some(home) = std::env::var_os("HOME") {
        roots.insert(0, PathBuf::from(home).join(".local/share"));
    }
    let places = [
        "actions",
        "status",
        "places",
        "devices",
        "mimetypes",
        "categories",
        "emblems",
        "emotes",
        "legacy",
        "ui",
        "apps",
    ];
    roots.iter().find_map(|root| {
        ["Adwaita", "hicolor"].iter().find_map(|theme| {
            ["symbolic", "scalable"].iter().find_map(|size| {
                places.iter().find_map(|place| {
                    let path = root
                        .join("icons")
                        .join(theme)
                        .join(size)
                        .join(place)
                        .join(format!("{name}.svg"));
                    std::fs::read_to_string(path).ok()
                })
            })
        })
    })
}

#[cfg(target_family = "wasm")]
pub(super) fn file(_: &str) -> Option<String> {
    None
}

/// A symbolic icon in one color. GTK replaces the fill of every shape of a `-symbolic` file
/// with the text color, except in the classes for warnings, errors and success. Those are
/// Tango colors when a theme sets none.
pub(super) fn inked(svg: &str, name: &str, ink: u32) -> String {
    let symbolic = name.trim_end_matches("-rtl").trim_end_matches("-ltr");
    let document = symbolic
        .ends_with("-symbolic")
        .then(|| usvg::roxmltree::Document::parse(svg).ok())
        .flatten();
    let Some(document) = document else {
        return svg.to_owned();
    };
    let ink = format!("#{:06x}", ink >> 8);
    let mut inked = String::with_capacity(svg.len());
    let mut copied = 0;
    for shape in document.descendants().filter(|node| {
        ["path", "rect", "circle", "ellipse", "polygon"].contains(&node.tag_name().name())
    }) {
        let classes = shape.attribute("class").unwrap_or_default();
        let fill = match classes
            .split_ascii_whitespace()
            .find_map(|class| match class {
                "warning" => Some("#f57900"),
                "error" => Some("#cc0000"),
                "success" => Some("#4e9a06"),
                _ => None,
            }) {
            Some(color) => color,
            None => &ink,
        };
        let style = shape.attribute("style").unwrap_or_default();
        let kept: Vec<&str> = style
            .split(';')
            .filter(|item| item.split(':').next().map(str::trim) != Some("fill"))
            .collect();
        let style = format!(
            "style=\"fill:{fill};{}\"",
            crate::xml_escape(&kept.join(";"))
        );
        let old = shape.attributes().find(|item| item.name() == "style");
        // Without a style of its own the shape gets one before its first attribute.
        let (start, end, space) = match (old, shape.attributes().next()) {
            (Some(old), _) => (old.range().start, old.range().end, ""),
            (None, Some(first)) => (first.range().start, first.range().start, " "),
            (None, None) => continue,
        };
        inked += &svg[copied..start];
        inked += &style;
        inked += space;
        copied = end;
    }
    inked + &svg[copied..]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_symbolic_icon_takes_the_text_color() {
        let file = "<svg xmlns='http://www.w3.org/2000/svg' width='16' height='16'>\
                    <path d='M0 0H16V16H0Z' fill='#2e3436'/>\
                    <path class='error' style='opacity:1;fill:#2e3436' d='M0 12H16V16H0Z'/></svg>";
        let blue = |name: &str| {
            let svg = inked(file, name, 0x0000ffff);
            let vector = crate::vector_image::Vector::read(svg.as_bytes()).expect("svg");
            let pixels = vector.pixels(4, 4).expect("pixels");
            [pixels[..4].to_vec(), pixels[60..].to_vec()]
        };
        // Pixels are blue, green, red, alpha.
        assert_eq!(
            blue("go-home-symbolic"),
            [[255, 0, 0, 255], [0, 0, 0xcc, 255]]
        );
        assert_eq!(blue("folder"), [[0x36, 0x34, 0x2e, 255]; 2]);
    }

    #[test]
    fn a_name_is_never_a_path() {
        assert_eq!(file("../../etc/passwd"), None);
        assert_eq!(file(""), None);
    }
}
