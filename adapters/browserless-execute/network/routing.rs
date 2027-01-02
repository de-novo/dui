//! Decide what answers a preload link without resolving its address. The page can
//! observe those operations, so a lower-priority source is never probed speculatively.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    LocalFile,
    Wait(&'static str),
}

/// The host reads the as attribute only after link-kind and href checks.
pub fn link_destination(module: bool, attribute: &str) -> String {
    if module {
        "script".into()
    } else {
        attribute.to_ascii_lowercase()
    }
}

pub fn link(
    served: bool,
    allowed: impl FnOnce() -> bool,
    is_file: impl FnOnce() -> bool,
    cross_origin: impl FnOnce() -> bool,
) -> Route {
    if (!served || allowed()) && is_file() {
        Route::LocalFile
    } else if cross_origin() {
        Route::Wait("no recorded remote response")
    } else {
        Route::Wait("no file in the served build answers this path")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unexpected<T>() -> T {
        panic!("unexpected host access")
    }

    #[test]
    fn links_skip_unnecessary_attribute_and_file_reads() {
        assert_eq!(link_destination(true, "ignored"), "script");
        assert_eq!(link_destination(false, "İMAGE"), "İmage");
        assert_eq!(
            link(false, unexpected, || true, unexpected),
            Route::LocalFile
        );
        assert_eq!(
            link(true, || false, unexpected, || false),
            Route::Wait("no file in the served build answers this path")
        );
        assert_eq!(
            link(true, || true, || false, || true),
            Route::Wait("no recorded remote response")
        );
    }
}
