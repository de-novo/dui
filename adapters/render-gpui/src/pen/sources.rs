//! Only the pen draws: a paint call that goes to the window directly would be missing from a
//! recording.

use std::{fs, path::Path};

const DIRECT: [&str; 4] = [
    ".paint_quad(",
    ".paint_path(",
    ".paint_image(bounds",
    ".with_content_mask(",
];

fn files(folder: &Path, found: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(folder).expect("a source folder").flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else {
            found.push(path);
        }
    }
}

#[test]
fn the_painter_draws_with_the_pen() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for folder in ["shared", "transform"] {
        files(&root.join(folder), &mut found);
    }
    let single = fs::read_dir(&root).expect("the sources").flatten();
    found.extend(
        single.map(|entry| entry.path()).filter(|path| {
            path.is_file() && !path.ends_with("main.rs") && !path.ends_with("pen.rs")
        }),
    );
    // The element that shows a whole card or tree is around the recording, not in it.
    let around = ["card.rs", "paint_tree.rs"];
    for path in found {
        let text = fs::read_to_string(&path).expect("a source file");
        let direct = DIRECT
            .iter()
            .map(|call| text.matches(call).count())
            .sum::<usize>();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default();
        let allowed = usize::from(around.contains(&name));
        assert!(
            direct <= allowed,
            "{} draws without the pen",
            path.display()
        );
    }
}
