//! Serve the isolated build only while the base CLI is capturing its routes.
use super::static_files::{directory_file, serve_connection};
use std::{
    net::{Ipv4Addr, TcpListener},
    path::Path,
};

pub(super) fn serve(copy: &Path, port: u16) -> Result<(), String> {
    if port == 0 {
        return Err("Expected a nonzero PORT".into());
    }
    let root = directory(copy)?;
    let server = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| e.to_string())?;
    for incoming in server.incoming() {
        let stream = incoming.map_err(|e| e.to_string())?;
        serve_connection(stream, |method, target, _| {
            directory_file(&root, true, method, target)
        });
    }
    Ok(())
}

fn directory(copy: &Path) -> Result<std::path::PathBuf, String> {
    let copy = copy.canonicalize().map_err(|e| e.to_string())?;
    let root = copy
        .join("dist")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let index = root
        .join("index.html")
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if !root.starts_with(&copy) || root == copy || !index.starts_with(&root) || !index.is_file() {
        return Err("Expected the staged app's dist/index.html".into());
    }
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::directory;
    use crate::static_files::resolve_static_file;
    use std::fs;

    #[test]
    fn serve_only_the_build_with_history_fallback() {
        let copy = tempfile::tempdir().expect("copy");
        assert!(directory(copy.path()).is_err());
        let dist = copy.path().join("dist");
        fs::create_dir_all(dist.join("assets")).expect("assets");
        fs::write(dist.join("index.html"), "workspace").expect("html");
        fs::write(dist.join("assets/app.js"), "built").expect("script");
        let root = directory(copy.path()).expect("stage");
        for url in ["/overview", "/orders", "/orders/detail?x=1", "/settings"] {
            assert_eq!(
                resolve_static_file(&root, url, true),
                Some(root.join("index.html"))
            );
        }
        assert_eq!(
            resolve_static_file(&root, "/assets/app.js", true),
            Some(root.join("assets/app.js"))
        );
        assert_eq!(resolve_static_file(&root, "/../input", true), None);
    }
}
