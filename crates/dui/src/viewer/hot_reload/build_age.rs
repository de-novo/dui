//! Whether the pictures of a run may be older than the sources of its app. Without a running
//! server they come from the build output, which only a new build and a new map renew.

use super::{
    source_scan::{SourceScan, compiled_source, generated_output, scan_sources},
    watcher::watch_source_root,
};
use std::path::Path;

/// How many files are named.
const NAMED: usize = 3;

/// What was saved or built after the pictures of `project`, which were made at `pictured`, in
/// nanoseconds since 1970.
pub(in crate::viewer) fn newer_than_pictures(project: &Path, pictured: u128) -> Option<String> {
    let root = watch_source_root(project);
    let app = project.strip_prefix(&root).ok().and_then(Path::to_str);
    let app = app.unwrap_or_default().replace('\\', "/");
    newer(&scan_sources(&root), &app, pictured)
}

/// The same for the files of a scan, with the build output of the folder `app`. It cannot tell
/// which sources a build read, only that a file is newer.
fn newer(scan: &SourceScan, app: &str, pictured: u128) -> Option<String> {
    let of_app = |path: &str| app.is_empty() || Path::new(path).starts_with(app);
    let outputs = scan
        .iter()
        .filter(|(path, _)| generated_output(path) && of_app(path));
    let built = outputs.map(|(_, (_, time))| *time).max();
    let read = built.unwrap_or(pictured);
    // A local document can change the selected route and its module entry even
    // when none of the compiled scripts changed. Leave the server watcher alone.
    let document = |path: &str| {
        of_app(path)
            && !generated_output(path)
            && (path.ends_with(".html") || path.ends_with(".htm"))
    };
    let saved = scan
        .iter()
        .filter(|(path, (_, time))| *time > read && (compiled_source(path) || document(path)));
    let mut saved: Vec<_> = saved.map(|(path, (_, time))| (*time, path)).collect();
    if saved.is_empty() {
        let again = built.is_some_and(|built| built > pictured);
        return again.then(|| {
            "The app was built after the picture was made. Run `dui map` again.".to_owned()
        });
    }
    // The last save first.
    saved.sort_by(|a, b| b.cmp(a));
    let names = saved.iter().take(NAMED).map(|(_, path)| path.as_str());
    let mut reason: Vec<_> = names
        .map(|path| match built {
            Some(_) => format!("{path} was saved after the last build"),
            None => format!("{path} was saved after the picture was made"),
        })
        .collect();
    if saved.len() > NAMED {
        reason.push(format!("and {} more", saved.len() - NAMED));
    }
    Some(reason.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(files: &[(&str, u128)], app: &str) -> Option<String> {
        let files = files
            .iter()
            .map(|(path, time)| ((*path).into(), (1, *time)));
        newer(&files.collect(), app, 10)
    }

    #[test]
    fn a_source_saved_after_the_build_is_named() {
        let built = ("dist/assets/app.js", 9);
        assert_eq!(said(&[("src/app.tsx", 8), built], ""), None);
        // Also when the map was made after the save: it drew the old build.
        assert_eq!(
            said(&[("src/app.css", 10), ("src/app.tsx", 8), built], "").as_deref(),
            Some("src/app.css was saved after the last build")
        );
        let many = [
            ("a.ts", 11),
            ("b.ts", 14),
            ("c.ts", 13),
            ("d.ts", 12),
            built,
        ];
        assert_eq!(
            said(&many, "").as_deref(),
            Some(
                "b.ts was saved after the last build\nc.ts was saved after the last build\n\
                 d.ts was saved after the last build\nand 1 more"
            )
        );
        // What no build reads says nothing.
        assert_eq!(said(&[("README.md", 20), built], ""), None);
    }

    #[test]
    fn documents_belong_to_their_app_and_generated_documents_are_outputs() {
        let output = ("app/dist/index.html", 9);
        assert_eq!(said(&[("elsewhere/index.html", 12), output], "app"), None);
        assert_eq!(
            said(&[("app/index.html", 11), output], "app").as_deref(),
            Some("app/index.html was saved after the last build")
        );
        assert_eq!(
            said(&[("index.htm", 11)], "").as_deref(),
            Some("index.htm was saved after the picture was made")
        );
    }

    #[test]
    fn a_build_after_the_map_asks_for_a_new_map() {
        let files = [("src/app.tsx", 11), ("dist/assets/app.js", 12)];
        assert!(said(&files, "").is_some_and(|reason| reason.contains("dui map")));
    }

    #[test]
    fn an_app_without_build_output_is_compared_with_its_pictures() {
        assert_eq!(said(&[("app.tsx", 10)], ""), None);
        assert_eq!(
            said(&[("app.tsx", 11)], "").as_deref(),
            Some("app.tsx was saved after the picture was made")
        );
    }

    #[test]
    fn only_the_build_output_of_the_app_counts_in_a_workspace() {
        let files = [
            ("packages/ui/src/button.tsx", 9),
            ("packages/other/dist/index.js", 20),
            ("apps/web/dist/index.js", 8),
        ];
        assert_eq!(
            said(&files, "apps/web").as_deref(),
            Some("packages/ui/src/button.tsx was saved after the last build")
        );
    }
}
