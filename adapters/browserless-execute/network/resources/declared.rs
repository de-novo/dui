//! The URL parser supplies href, pathname and search separately. The input
//! spelling remains available when parsing fails. Missing and ambiguous
//! answers both advance to the next key.
use super::address::recorded_key;

#[derive(Clone, Copy)]
pub struct Parsed<'a> {
    pub protocol: &'a str,
    pub href: &'a str,
    pub pathname: &'a str,
    pub search: &'a str,
    pub same_origin: bool,
}

/// Lookups must use own entries only. The caller supplies indices that
/// passed the existing method and GraphQL predicate for that key.
pub fn select<T, I: IntoIterator<Item = T>>(
    raw: &str,
    parsed: Option<Parsed<'_>>,
    mut matches: impl FnMut(&str) -> I,
) -> Option<T> {
    let mut unique = |key: &str| {
        if key.is_empty() {
            return None;
        }
        let mut candidates = matches(key).into_iter();
        let first = candidates.next()?;
        candidates.next().is_none().then_some(first)
    };
    if let Some(url) = parsed {
        if url.protocol == "blob:" {
            return None;
        }
        if let Some(answer) = unique(url.href) {
            return Some(answer);
        }
        if url.same_origin {
            if !url.search.is_empty()
                && let Some(answer) = unique(&format!("{}{}", url.pathname, url.search))
            {
                return Some(answer);
            }
            if let Some(answer) = unique(url.pathname) {
                return Some(answer);
            }
        }
        if raw == url.href {
            return None;
        }
    }
    unique(raw)
}

/// A remote recording has a single fragment-free absolute key. It never
/// falls back to a path or the raw source spelling.
pub fn recording<T>(parsed: Option<Parsed<'_>>, own: impl FnOnce(&str) -> Option<T>) -> Option<T> {
    let url = parsed?;
    own(recorded_key(url.protocol, url.href)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    const URL: Parsed<'static> = Parsed {
        protocol: "https:",
        href: "https://a.test/data?v=1#x",
        pathname: "/data",
        search: "?v=1",
        same_origin: true,
    };
    #[test]
    fn ambiguous_keys_do_not_hide_a_unique_lower_priority_answer() {
        let mut seen = Vec::new();
        let picked = select("data", Some(URL), |key| {
            seen.push(key.to_owned());
            match key {
                "/data?v=1" => vec![2, 3],
                "/data" => vec![4],
                "data" => vec![5],
                _ => vec![],
            }
        });
        assert_eq!(picked, Some(4));
        assert_eq!(seen, [URL.href, "/data?v=1", "/data"]);
        assert_eq!(
            select("data", Some(URL), |key| [key.to_owned()]),
            Some(URL.href.to_owned())
        );
    }
    #[test]
    fn cross_origin_does_not_consult_path_keys() {
        let foreign = Parsed {
            same_origin: false,
            ..URL
        };
        let mut seen = vec![];
        assert_eq!(
            select("raw", Some(foreign), |key| {
                seen.push(key.to_owned());
                (key == "raw").then_some(3)
            }),
            Some(3)
        );
        assert_eq!(seen, [URL.href, "raw"]);
        assert_eq!(
            select("bad", None, |key| [key.to_owned()]),
            Some("bad".into())
        );
        assert_eq!(select("", None, |_| [0]), None);
    }
    #[test]
    fn recordings_and_declared_resources_use_distinct_keys() {
        assert_eq!(
            recording(Some(URL), |key| Some(key.to_owned())),
            Some("https://a.test/data?v=1".into())
        );
        let blob = Parsed {
            protocol: "blob:",
            ..URL
        };
        assert_eq!(
            select("raw", Some(blob), |_| -> Vec<u8> { panic!("blob lookup") }),
            None
        );
        assert_eq!(recording::<u8>(Some(blob), |_| panic!("blob lookup")), None);
        assert_eq!(recording::<u8>(None, |_| panic!("invalid URL")), None);
    }
}
