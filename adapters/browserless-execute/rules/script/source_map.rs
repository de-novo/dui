//! Where the developer wrote a script or an element: decoded source maps, the
//! files that names denote and the label of an element.
//! The host reads the artifacts, parses URLs and asks which file exists.
use super::utf16;
use std::cell::RefCell;

/// The source, line and column of a segment, all counted from zero.
type Original = [i32; 3];
/// A generated column with its original. No valid source has this number.
type Segment = [i32; 4];
const UNMAPPED: i32 = i32::MIN;

/// One range of `segments` for each generated line. Minified bundles can have
/// millions of segments on one line, so no line owns an allocation.
struct Map {
    ends: Vec<usize>,
    segments: Vec<Segment>,
}

#[derive(Default)]
struct Store {
    input: Vec<u8>,
    maps: Vec<Map>,
    found: Original,
    answer: Vec<u16>,
}

thread_local! {
    static STORE: RefCell<Store> = RefCell::default();
}

fn digit(byte: u8) -> Option<i32> {
    Some(i32::from(match byte {
        b'A'..=b'Z' => byte - b'A',
        b'a'..=b'z' => byte - b'a' + 26,
        b'0'..=b'9' => byte - b'0' + 52,
        b'+' => 62,
        b'/' => 63,
        _ => return None,
    }))
}

/// The next number of a segment. An absent field changes nothing.
fn delta(field: &mut std::slice::Iter<u8>) -> Option<i32> {
    let mut value = 0i32;
    let mut shift = 0;
    for &byte in field {
        let digit = digit(byte)?;
        value = value.wrapping_add((digit & 31).wrapping_shl(shift));
        shift += 5;
        if digit & 32 == 0 {
            break;
        }
    }
    let magnitude = value >> 1;
    Some(if value & 1 == 0 {
        magnitude
    } else {
        -magnitude
    })
}

/// A map with an unknown digit or a number beyond 32 bits is not usable.
fn decode(input: &[u8]) -> Option<Map> {
    let lines = input.split(|&byte| byte == b';');
    let count = lines
        .clone()
        .filter(|line| !line.is_empty())
        .map(|line| 1 + line.iter().filter(|&&byte| byte == b',').count())
        .sum();
    let mut segments = Vec::new();
    segments.try_reserve_exact(count).ok()?;
    let mut ends = Vec::new();
    let mut original: Original = [0; 3];
    for line in lines {
        let mut column = 0i32;
        for text in line.split(|&byte| byte == b',') {
            if line.is_empty() {
                break;
            }
            let mut fields = text.iter();
            column = column.checked_add(delta(&mut fields)?)?;
            if fields.len() == 0 {
                segments.push([column, UNMAPPED, 0, 0]);
                continue;
            }
            // An optional name follows these three. Nothing reads it.
            for value in &mut original {
                *value = value.checked_add(delta(&mut fields)?)?;
            }
            let [source, line, at] = original;
            if source == UNMAPPED {
                return None;
            }
            segments.push([column, source, line, at]);
        }
        ends.push(segments.len());
    }
    Some(Map { ends, segments })
}

/// The last segment at or before a place. A place before all of them takes the first.
fn original(map: &Map, line: f64, column: f64) -> Option<Original> {
    let line = (line - 1.).max(0.) as usize;
    let column = (column - 1.).max(0.);
    let end = *map.ends.get(line)?;
    let start = line.checked_sub(1).map_or(0, |before| map.ends[before]);
    let row = &map.segments[start..end];
    let (mut low, mut high) = (0, row.len());
    while low < high {
        let middle = low + (high - low - 1) / 2;
        if f64::from(row[middle][0]) <= column {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let &[_, source, line, column] = row.get(low.saturating_sub(1))?;
    (source != UNMAPPED).then_some([source, line, column])
}

/// Storage for the UTF-8 text of the mappings. The next decoding consumes it.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_map_input(length: usize) -> *mut u8 {
    STORE.with_borrow_mut(|store| {
        store.input = Vec::new();
        if store.input.try_reserve_exact(length).is_err() {
            return std::ptr::null_mut();
        }
        store.input.resize(length, 0);
        store.input.as_mut_ptr()
    })
}

/// The number of the decoded map, or -1.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_map_decode() -> i32 {
    STORE.with_borrow_mut(|store| {
        let input = std::mem::take(&mut store.input);
        let Some(map) = decode(&input) else {
            return -1;
        };
        store.maps.push(map);
        i32::try_from(store.maps.len() - 1).unwrap_or(-1)
    })
}

/// The address of the original source, line and column, or null.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_map_find(map: usize, line: f64, column: f64) -> *const i32 {
    STORE.with_borrow_mut(|store| {
        let Some(found) = store
            .maps
            .get(map)
            .and_then(|map| original(map, line, column))
        else {
            return std::ptr::null();
        };
        store.found = found;
        store.found.as_ptr()
    })
}

const SLASH: u16 = b'/' as u16;

fn letters(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

fn has_scheme(text: &[u16]) -> bool {
    let ascii = |unit: u16| u8::try_from(unit).unwrap_or(0);
    let end = text.iter().position(|&unit| {
        let byte = ascii(unit);
        !(byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'.' | b'-'))
    });
    text.first()
        .is_some_and(|&unit| ascii(unit).is_ascii_alphabetic())
        && end.is_some_and(|end| text[end] == u16::from(b':'))
}

/// Build tools name sources by schemes of their own.
fn without_tool<'a>(mut name: &'a [u16]) -> &'a [u16] {
    for prefix in ["webpack:///", "webpack://", "vite://"] {
        if let Some(rest) = name.strip_prefix(&*letters(prefix)) {
            name = rest.strip_prefix(&*letters("./")).unwrap_or(rest);
        }
    }
    name.strip_prefix(&*letters("./")).unwrap_or(name)
}

/// The absolute path of `name` below `folder`, without dot segments.
fn resolve(folder: &[u16], name: &[u16]) -> Vec<u16> {
    let folder = if name.first() == Some(&SLASH) {
        &[]
    } else {
        folder
    };
    let mut parts: Vec<&[u16]> = Vec::new();
    for part in [folder, name]
        .into_iter()
        .flat_map(|path| path.split(|&unit| unit == SLASH))
    {
        if part == letters("..") {
            parts.pop();
        } else if !part.is_empty() && part != letters(".") {
            parts.push(part);
        }
    }
    let mut path = vec![SLASH];
    path.extend(parts.join(&SLASH));
    path
}

/// The files that a source name can denote, the most literal one first.
fn candidate(
    index: usize,
    root: &[u16],
    source: &[u16],
    map_folder: &[u16],
    project: &[u16],
) -> Option<Vec<u16>> {
    let mut name = root.to_vec();
    let apart = source.first().is_none_or(|&unit| unit == SLASH)
        || [b'/', b':']
            .map(u16::from)
            .iter()
            .any(|end| root.last() == Some(end));
    if !root.is_empty() && !apart {
        name.push(SLASH);
    } else if has_scheme(source) {
        name.clear();
    }
    name.extend(source);
    let name = without_tool(&name);
    let mut paths = Vec::new();
    if name.first() == Some(&SLASH) {
        let mut path = resolve(&[], name);
        if name.ends_with(&[SLASH]) && path.len() > 1 {
            path.push(SLASH);
        }
        paths.push(path);
    }
    paths.push(resolve(map_folder, name));
    if !project.is_empty() {
        let below = name
            .iter()
            .position(|&unit| unit != SLASH)
            .unwrap_or(name.len());
        paths.push(resolve(project, &name[below..]));
        let folder = letters("/src/");
        if let Some(at) = name.windows(folder.len()).position(|part| part == folder) {
            paths.push(resolve(project, &name[at + 1..]));
        }
    }
    (index < paths.len()).then(|| paths.swap_remove(index))
}

/// The absolute path of a file that the developer of this project wrote. Files
/// outside the project and in installed packages have none.
fn own(project: &[u16], file: &[u16]) -> Option<Vec<u16>> {
    let path = resolve(project, file);
    let below = path.strip_prefix(project)?;
    let inside = below.first().is_none_or(|&unit| unit == SLASH) || project == [SLASH];
    let packages = letters("node_modules");
    (inside
        && below
            .split(|&unit| unit == SLASH)
            .all(|part| part != packages))
    .then_some(path)
}

/// Zero is no component marker, and one is a marker on the element itself.
const MARKED_ABOVE: u32 = 2;

/// The label of an element, how sure it is and the evidence to report, in order.
fn provenance(
    marker: u32,
    [shipped, document, written, original, generated, created]: [bool; 6],
) -> [&'static str; 3] {
    let near = if marker == MARKED_ABOVE {
        "medium"
    } else {
        "high"
    };
    let marked = marker != 0;
    match (shipped, marked) {
        (true, true) => ["component-marker", near, "marker detail"],
        (true, false) if document => ["static-html-document", "high", "detail"],
        (true, false) => ["html-shell", "high", "detail"],
        _ if written => ["development-build", "high", "generated original"],
        (_, true) if original => [
            "source-map+component-marker",
            "high",
            "generated original marker",
        ],
        _ if original => ["source-map", "high", "generated original"],
        (_, true) if generated => ["component-marker", near, "marker generated"],
        (_, true) => ["component-marker", near, "marker"],
        _ if generated => ["generated-module", "medium", "generated"],
        _ if created => ["runtime-created", "low", "mechanism"],
        _ => ["unmapped-runtime", "none", ""],
    }
}

fn answer(units: Vec<u16>) -> usize {
    STORE.with_borrow_mut(|store| {
        store.answer = units;
        store.answer.len()
    })
}

/// The transfer buffer holds the project and a file. Zero means that it is not its own.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_own(project: usize) -> usize {
    answer(
        utf16::read(|units| {
            let (project, file) = units.split_at_checked(project)?;
            own(project, file)
        })
        .unwrap_or_default(),
    )
}

/// The label, the confidence and the field names, separated by NUL.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_provenance(
    marker: u32,
    shipped: bool,
    document: bool,
    written: bool,
    original: bool,
    generated: bool,
    created: bool,
) -> usize {
    let facts = [shipped, document, written, original, generated, created];
    answer(letters(&provenance(marker, facts).join("\0")))
}

/// The transfer buffer holds the source root, the source, the folder of the map
/// and the project, which is empty when there is none. Zero ends the list.
#[unsafe(no_mangle)]
pub extern "C" fn dui_source_path(index: usize, root: usize, source: usize, map: usize) -> usize {
    let path = utf16::read(|units| {
        let (root, rest) = units.split_at_checked(root)?;
        let (source, rest) = rest.split_at_checked(source)?;
        let (map, project) = rest.split_at_checked(map)?;
        candidate(index, root, source, map, project)
    })
    .unwrap_or_default();
    answer(path)
}

#[unsafe(no_mangle)]
pub extern "C" fn dui_source_answer() -> *const u16 {
    STORE.with_borrow(|store| store.answer.as_ptr())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(mappings: &str, line: u32, column: u32) -> Option<Original> {
        original(&decode(mappings.as_bytes())?, line.into(), column.into())
    }

    #[test]
    fn a_place_takes_the_last_segment_before_it() {
        // An empty line, an unmapped span, a name and negative deltas.
        let map = "AAAA,CAAA,GACE;;EACEOA;AAAA,C;ADDD";
        assert_eq!(find(map, 1, 1), Some([0, 0, 0]));
        assert_eq!(find(map, 1, 3), Some([0, 0, 0]));
        assert_eq!(find(map, 1, 5), Some([0, 1, 2]));
        assert_eq!(find(map, 1, 9_000), Some([0, 1, 2]));
        assert_eq!(find(map, 2, 1), None);
        // The first segment also answers for the columns before it.
        assert_eq!(find(map, 3, 1), Some([0, 2, 4]));
        assert_eq!(find(map, 4, 1), Some([0, 2, 4]));
        assert_eq!(find(map, 4, 2), None);
        assert_eq!(find(map, 5, 1), Some([-1, 1, 3]));
        assert_eq!(find(map, 0, 0), Some([0, 0, 0]));
        assert_eq!(find(map, 6, 1), None);
    }

    #[test]
    fn a_broken_map_has_no_places() {
        for broken in ["AA!A", "AAAA,é", "+++++++A;gggggggggggggA?"] {
            assert!(decode(broken.as_bytes()).is_none(), "{broken}");
        }
        // The name is never read, and a number may end early.
        assert_eq!(find("AAAA!", 1, 1), Some([0, 0, 0]));
        assert_eq!(find("AAAg", 1, 1), Some([0, 0, 0]));
        assert_eq!(find(",", 1, 1), None);
        // Each number is 2^30 - 1, and the third column needs more than 32 bits.
        assert!(decode(["+/////B"; 2].join(",").as_bytes()).is_some());
        assert!(decode(["+/////B"; 3].join(",").as_bytes()).is_none());
    }

    fn paths(root: &str, source: &str, project: &str) -> Vec<String> {
        let [root, source, project] = [root, source, project].map(letters);
        (0..)
            .map_while(|index| candidate(index, &root, &source, &letters("/app/dist"), &project))
            .map(|path| String::from_utf16_lossy(&path))
            .collect()
    }

    #[test]
    fn a_source_name_denotes_files_near_the_map_and_in_the_project() {
        assert_eq!(paths("", "../src/a.ts", ""), ["/app/src/a.ts"]);
        assert_eq!(
            paths("", "webpack:///./src/a.ts", "/app"),
            ["/app/dist/src/a.ts", "/app/src/a.ts"]
        );
        assert_eq!(
            paths("", "/lib/src/a.ts", "/app"),
            [
                "/lib/src/a.ts",
                "/lib/src/a.ts",
                "/app/lib/src/a.ts",
                "/app/src/a.ts"
            ]
        );
        assert_eq!(paths("root", "a.ts", ""), ["/app/dist/root/a.ts"]);
        assert_eq!(paths("root/", "a.ts", ""), ["/app/dist/root/a.ts"]);
        assert_eq!(paths("vite://", "a.ts", ""), ["/app/dist/a.ts"]);
        assert_eq!(paths("root", "ng:a.ts", ""), ["/app/dist/root/ng:a.ts"]);
        assert_eq!(paths("root/", "ng:a.ts", ""), ["/app/dist/ng:a.ts"]);
        assert_eq!(paths("", "/a/../b/", ""), ["/b/", "/b"]);
        assert_eq!(paths("", "../../../..", ""), ["/"]);
    }

    #[test]
    fn installed_packages_and_files_outside_are_not_the_developers_own() {
        for (project, file, expected) in [
            ("/app", "src/a.ts", Some("/app/src/a.ts")),
            ("/app", "/app/./src/../b.ts", Some("/app/b.ts")),
            ("/app", "..src/a.ts", Some("/app/..src/a.ts")),
            ("/app", "", Some("/app")),
            ("/", "/a.ts", Some("/a.ts")),
            ("/app", "../a.ts", None),
            ("/app", "/application/a.ts", None),
            ("/app", "node_modules/a/b.js", None),
            ("/app", "packages/x/node_modules/b.js", None),
        ] {
            let path = own(&letters(project), &letters(file));
            let path = path.map(|path| String::from_utf16_lossy(&path));
            assert_eq!(path.as_deref(), expected, "{file}");
        }
        // The project itself can be an installed package.
        let project = letters("/node_modules/app");
        assert!(own(&project, &letters("a.ts")).is_some());
    }

    #[test]
    fn the_nearest_evidence_names_the_provenance() {
        let label = |marker, facts: &str| {
            let has = |name| facts.split(' ').any(|fact| fact == name);
            let names = [
                "shipped",
                "document",
                "written",
                "original",
                "generated",
                "created",
            ];
            provenance(marker, names.map(has)).join("|")
        };
        for (marker, facts, expected) in [
            (0, "shipped", "html-shell|high|detail"),
            (0, "shipped document", "static-html-document|high|detail"),
            (
                1,
                "shipped written original",
                "component-marker|high|marker detail",
            ),
            (
                2,
                "shipped document",
                "component-marker|medium|marker detail",
            ),
            (
                1,
                "written original",
                "development-build|high|generated original",
            ),
            (
                2,
                "original",
                "source-map+component-marker|high|generated original marker",
            ),
            (
                0,
                "original generated",
                "source-map|high|generated original",
            ),
            (
                1,
                "generated created",
                "component-marker|high|marker generated",
            ),
            (2, "", "component-marker|medium|marker"),
            (0, "generated created", "generated-module|medium|generated"),
            (0, "created", "runtime-created|low|mechanism"),
            (0, "document", "unmapped-runtime|none|"),
        ] {
            assert_eq!(label(marker, facts), expected, "{marker} {facts}");
        }
    }
}
