//! Reads the stylesheet groups that a build loads together with a script chunk.

fn read_js_string(src: &str, mut index: usize) -> Option<(String, usize)> {
    let bytes = src.as_bytes();
    let quote = *bytes.get(index)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    index += 1;
    let mut out = String::new();
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => {
                index += 1;
                if index >= bytes.len() {
                    return None;
                }
                let ch = src[index..].chars().next()?;
                out.push(ch);
                index += ch.len_utf8();
            }
            byte if byte == quote => return Some((out, index + 1)),
            _ => {
                let ch = src[index..].chars().next()?;
                out.push(ch);
                index += ch.len_utf8();
            }
        }
    }
    None
}

fn parse_string_array(src: &str, mut index: usize) -> Option<(Vec<String>, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(index) != Some(&b'[') {
        return None;
    }
    index += 1;
    let mut values = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        match bytes.get(index) {
            Some(b']') => return Some((values, index + 1)),
            Some(b'"' | b'\'' | b'`') => {
                let (value, next) = read_js_string(src, index)?;
                values.push(value);
                index = next;
            }
            Some(b',') => index += 1,
            _ => return None,
        }
    }
    None
}

fn parse_index_array(src: &str, mut index: usize) -> Option<(Vec<usize>, usize)> {
    let bytes = src.as_bytes();
    if bytes.get(index) != Some(&b'[') {
        return None;
    }
    index += 1;
    let mut values = Vec::new();
    while index < bytes.len() {
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        match bytes.get(index) {
            Some(b']') => return Some((values, index + 1)),
            Some(b'0'..=b'9') => {
                let start = index;
                while index < bytes.len() && bytes[index].is_ascii_digit() {
                    index += 1;
                }
                values.push(src[start..index].parse().ok()?);
            }
            Some(b',') => index += 1,
            _ => return None,
        }
    }
    None
}

/// Read Vite's generated dependency-table proof. Each preload call is one synchronous chunk-load
/// group. Order inside its dependency list is build-output evidence; independent calls are not.
pub(crate) fn vite_preload_css_groups(js: &str) -> Vec<Vec<String>> {
    let Some(table_at) = js.find("m.f||(m.f=") else {
        return vec![];
    };
    let Some(open_relative) = js[table_at..].find('[') else {
        return vec![];
    };
    let Some((table, _)) = parse_string_array(js, table_at + open_relative) else {
        return vec![];
    };
    let mut groups = Vec::new();
    let needle = "__vite__mapDeps([";
    let mut offset = 0usize;
    while let Some(relative) = js[offset..].find(needle) {
        let open = offset + relative + needle.len() - 1;
        let Some((indexes, _)) = parse_index_array(js, open) else {
            offset = open + 1;
            continue;
        };
        let group: Vec<String> = indexes
            .into_iter()
            .filter_map(|index| table.get(index).cloned())
            .filter(|path| path.ends_with(".css"))
            .collect();
        if !group.is_empty() {
            groups.push(group);
        }
        offset = open + 1;
    }
    groups
}

pub(crate) fn manifest_css_groups(manifest: &str) -> Vec<Vec<String>> {
    let Ok(value) = serde_json::from_str::<serde_json::Value>(manifest) else {
        return vec![];
    };
    let mut groups = Vec::new();
    if let Some(object) = value.as_object() {
        for entry in object.values() {
            if let Some(css) = entry.get("css").and_then(|css| css.as_array()) {
                let group: Vec<String> = css
                    .iter()
                    .filter_map(|path| path.as_str().map(str::to_owned))
                    .collect();
                if !group.is_empty() {
                    groups.push(group);
                }
            }
        }
    }
    groups
}
