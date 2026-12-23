//! Owns telling the elements a document shipped from the ones its scripts added.

use super::evidence_values::json_u64;
use serde_json::Value;

fn directly_created(node: &Value) -> bool {
    node["shippedXpath"].is_null()
        && node["provenance"]["runtimeOnly"] == true
        && node["provenance"]["mechanism"] == "createElement"
        && node["provenance"]["label"] == "runtime-created"
}

fn runtime_additive_tag(tag: &str) -> bool {
    matches!(
        tag,
        "a" | "abbr"
            | "article"
            | "aside"
            | "b"
            | "bdi"
            | "bdo"
            | "blockquote"
            | "br"
            | "button"
            | "cite"
            | "code"
            | "data"
            | "dd"
            | "del"
            | "dfn"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "figcaption"
            | "figure"
            | "footer"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hr"
            | "i"
            | "ins"
            | "kbd"
            | "li"
            | "main"
            | "mark"
            | "nav"
            | "ol"
            | "output"
            | "p"
            | "pre"
            | "q"
            | "rp"
            | "rt"
            | "ruby"
            | "s"
            | "samp"
            | "section"
            | "small"
            | "span"
            | "strong"
            | "sub"
            | "sup"
            | "time"
            | "u"
            | "ul"
            | "var"
            | "wbr"
    )
}

fn runtime_interactive_tag(tag: &str) -> bool {
    matches!(tag, "a" | "button")
}

fn runtime_additive_attributes(node: &Value, tag: &str) -> bool {
    node["attributes"].as_object().is_some_and(|attrs| {
        attrs.iter().all(|(name, value)| {
            value.is_string()
                && (matches!(name.as_str(), "class" | "id" | "style")
                    || name.starts_with("aria-")
                    || (name == "href" && tag == "a")
                    || (name == "type"
                        && tag == "button"
                        && value
                            .as_str()
                            .is_some_and(|text| text.eq_ignore_ascii_case("button"))))
        })
    })
}

fn runtime_direct_text(node: &Value) -> bool {
    node["children"].as_array().is_some_and(|children| {
        children.iter().any(|child| {
            child["kind"] == "text"
                && child["value"]
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty())
        })
    })
}

fn runtime_additive_fragment_anchor(node: &Value) -> bool {
    node["attributes"]["href"]
        .as_str()
        .and_then(|href| href.strip_prefix('#'))
        .is_some_and(|fragment| !fragment.trim().is_empty())
}

// A complete, additive subtree can have a runtime location only. Validate
// every child here so no nested node can claim a shipped source via a path.
fn runtime_accessibility_group(node: &Value, current: &str, parent: Option<&str>) -> Option<u64> {
    let tag = node["tag"].as_str()?;
    if parent != Some("/html[1]/body[1]")
        || !matches!(tag, "div" | "nav")
        || !directly_created(node)
        || current.matches('/').count() != 3
        || !current.starts_with(&format!("/html[1]/body[1]/{tag}["))
    {
        return None;
    }
    let attrs = node["attributes"].as_object()?;
    let children = node["children"].as_array()?;
    if tag == "div" && node["attributes"]["role"] == "status" && children.is_empty() {
        return (attrs.keys().all(|k| {
            matches!(
                k.as_str(),
                "id" | "class" | "role" | "aria-live" | "aria-atomic" | "aria-label"
            )
        }) && matches!(
            node["attributes"]["aria-live"].as_str(),
            None | Some("polite" | "assertive")
        ))
        .then_some(1);
    }
    if children.is_empty()
        || !attrs
            .keys()
            .all(|k| matches!(k.as_str(), "id" | "class" | "aria-label"))
    {
        return None;
    }
    for (i, child) in children.iter().enumerate() {
        let label = child["children"].as_array()?;
        if !directly_created(child)
            || child["tag"] != "a"
            || child["xpath"] != format!("{current}/a[{}]", i + 1)
            || !child["attributes"]
                .as_object()?
                .keys()
                .all(|k| matches!(k.as_str(), "class" | "id" | "aria-label" | "href"))
            || !child["attributes"]["href"]
                .as_str()?
                .strip_prefix('#')
                .is_some_and(|id| !id.trim().is_empty())
            || label.len() != 1
            || label[0]["kind"] != "text"
            || label[0]["value"].as_str()?.trim().is_empty()
        {
            return None;
        }
    }
    Some(1 + children.len() as u64)
}

fn runtime_only_leaf(node: &Value, current: &str, parent: Option<&str>) -> bool {
    let Some(attrs) = node["attributes"].as_object() else {
        return false;
    };
    if !directly_created(node)
        || !node["children"].as_array().is_some_and(Vec::is_empty)
        || current.matches('/').count() != 3
    {
        return false;
    }
    match (parent, node["tag"].as_str()) {
        (Some("/html[1]/head[1]"), Some("meta")) => {
            current.starts_with("/html[1]/head[1]/meta[")
                && attrs.len() == 2
                && attrs.get("content").is_some_and(Value::is_string)
                && matches!(
                    node["attributes"]["name"].as_str(),
                    Some("theme-color" | "color-scheme")
                )
        }
        (Some("/html[1]/body[1]"), Some(tag @ ("div" | "span"))) => {
            current.starts_with(&format!("/html[1]/body[1]/{tag}["))
                && attrs.len() == 1
                && node["attributes"]["style"]
                    .as_str()
                    .is_some_and(|s| !s.trim().is_empty())
        }
        _ => false,
    }
}

/// A head link whose rel tokens are all resource hints is never rendered and adds no
/// style sheet: it only asks the user agent to fetch or connect ahead of use (#1488).
/// It is counted apart from runtime-only leaves and cannot leave the screen unverified.
fn runtime_resource_hint(node: &Value, current: &str, parent: Option<&str>) -> bool {
    let Some(attrs) = node["attributes"].as_object() else {
        return false;
    };
    directly_created(node)
        && node["tag"] == "link"
        && node["children"].as_array().is_some_and(Vec::is_empty)
        && parent == Some("/html[1]/head[1]")
        && current.matches('/').count() == 3
        && current.starts_with("/html[1]/head[1]/link[")
        && attrs.get("href").is_some_and(Value::is_string)
        && attrs.iter().all(|(name, value)| {
            value.is_string()
                && matches!(
                    name.as_str(),
                    "as" | "crossorigin" | "fetchpriority" | "href" | "rel" | "type"
                )
        })
        && attrs
            .get("rel")
            .and_then(Value::as_str)
            .is_some_and(resource_hint_rel)
}

fn resource_hint_rel(rel: &str) -> bool {
    let mut tokens = rel
        .split(['\t', '\n', '\u{c}', '\r', ' '])
        .filter(|token| !token.is_empty())
        .peekable();
    tokens.peek().is_some()
        && tokens.all(|token| {
            matches!(
                token.to_ascii_lowercase().as_str(),
                "dns-prefetch" | "modulepreload" | "preconnect" | "prefetch" | "preload"
            )
        })
}

// Reconstruct sibling ordinals from the selected tree. A runtime fragment
// must account for every element under its root, including nested markup.
// Unlike a fragment, a directly created empty box can have shipped siblings.
// The worker witnesses the unchanged prefix by object identity. Check the
// selected tree independently, including the final ordinal among like tags.
fn runtime_annotation<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
) -> Option<u64> {
    let (node, prefix) = container["children"].as_array()?.split_last()?;
    let tag = node["tag"].as_str()?;
    let provenance = &node["provenance"];
    if !matches!(
        container["tag"].as_str()?,
        "label"
            | "legend"
            | "caption"
            | "figcaption"
            | "dt"
            | "th"
            | "p"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
    ) || !prefix
        .iter()
        .any(|n| n["kind"] == "text" && n["value"].as_str().is_some_and(|s| !s.trim().is_empty()))
        || prefix.iter().any(|n| {
            n["provenance"].get("runtimeOwner").is_some()
                || (n["kind"] != "text"
                    && (n["kind"] != "element" || n["shippedXpath"].as_str().is_none()))
        })
        || node["kind"] != "element"
        || !directly_created(node)
        || provenance["runtimeAnnotation"] != true
        || provenance["runtimeOwner"].as_str()? != owner
        || !matches!(
            tag,
            "span" | "small" | "strong" | "em" | "mark" | "sup" | "sub"
        )
        || !node["attributes"]
            .as_object()?
            .iter()
            .all(|(k, v)| k == "class" && v.is_string())
    {
        return None;
    }
    let [text] = node["children"].as_array()?.as_slice() else {
        return None;
    };
    let ordinal = 1 + prefix.iter().filter(|n| n["tag"] == tag).count();
    let path = node["xpath"].as_str()?;
    let current = container["xpath"].as_str()?;
    (text["kind"] == "text"
        && !text["value"].as_str()?.trim().is_empty()
        && path == format!("{current}/{tag}[{ordinal}]")
        && paths.insert(path))
    .then_some(1)
}

fn runtime_additive_node<'a>(
    node: &'a Value,
    expected_path: &str,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
    interactive_context: bool,
) -> Option<u64> {
    let tag = node["tag"].as_str()?;
    let provenance = &node["provenance"];
    let path = node["xpath"].as_str()?;
    if node["kind"] != "element"
        || !runtime_additive_tag(tag)
        || !directly_created(node)
        || provenance["runtimeOwner"].as_str()? != owner
        || !runtime_additive_attributes(node, tag)
        || (tag == "a" && !runtime_additive_fragment_anchor(node))
        || (runtime_interactive_tag(tag) && interactive_context)
        || path != expected_path
        || !paths.insert(path)
    {
        return None;
    }
    let interactive = interactive_context || runtime_interactive_tag(tag);
    if runtime_direct_text(node) && !interactive {
        return None;
    }
    let mut count = 1;
    let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
    for child in node["children"].as_array()? {
        if child["kind"] == "text" {
            child["value"].as_str()?;
            continue;
        }
        if child["kind"] != "element" {
            return None;
        }
        let child_tag = child["tag"].as_str()?;
        let index = ordinals.entry(child_tag).or_default();
        *index += 1;
        let child_path = child["xpath"].as_str()?;
        if child_path != format!("{path}/{child_tag}[{index}]") {
            return None;
        }
        if let Some(original) = child["shippedXpath"].as_str() {
            if interactive {
                return None;
            }
            remaining.push((child, Some(original)));
            continue;
        }
        child["provenance"].get("runtimeOwner")?;
        count += runtime_additive_node(child, child_path, owner, paths, remaining, interactive)?;
    }
    Some(count)
}

fn runtime_generic_container<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
) -> Option<u64> {
    if !(owner == "/html[1]/body[1]" || owner.starts_with("/html[1]/body[1]/"))
        || container["attributes"].get("is").is_some()
    {
        return None;
    }
    let interactive_context = matches!(container["tag"].as_str()?, "a" | "button" | "label");
    let prefix = container["xpath"].as_str()?;
    let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
    let mut count = 0;
    for child in container["children"].as_array()? {
        if child["kind"] != "element" {
            continue;
        }
        let tag = child["tag"].as_str()?;
        let index = ordinals.entry(tag).or_default();
        *index += 1;
        if child["provenance"].get("runtimeOwner").is_none() {
            continue;
        }
        let expected = format!("{prefix}/{tag}[{index}]");
        count += runtime_additive_node(
            child,
            &expected,
            owner,
            paths,
            remaining,
            interactive_context,
        )?;
    }
    Some(count)
}

fn runtime_fragment_container_nodes<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
) -> Option<u64> {
    let mut pending = vec![container];
    let mut count = 0;
    while let Some(parent) = pending.pop() {
        let prefix = parent["xpath"].as_str()?;
        let mut ordinals = std::collections::BTreeMap::<&str, usize>::new();
        for node in parent["children"].as_array()? {
            if node["kind"] == "text" {
                node["value"].as_str()?;
                continue;
            }
            let tag = node["tag"].as_str()?;
            let index = ordinals.entry(tag).or_default();
            *index += 1;
            let provenance = &node["provenance"];
            let path = node["xpath"].as_str()?;
            if node["kind"] != "element"
                || !node["shippedXpath"].is_null()
                || provenance["label"] != "runtime-created"
                || provenance["runtimeOnly"] != true
                || provenance["runtimeOwner"].as_str()? != owner
                || path != format!("{prefix}/{tag}[{index}]")
                || !paths.insert(path)
            {
                return None;
            }
            let attrs = node["attributes"].as_object()?;
            if !attrs
                .iter()
                .all(|(key, value)| matches!(key.as_str(), "class" | "style") && value.is_string())
            {
                return None;
            }
            if provenance["mechanism"] != "innerHTML"
                || !matches!(
                    tag,
                    "div"
                        | "p"
                        | "span"
                        | "code"
                        | "strong"
                        | "em"
                        | "b"
                        | "i"
                        | "small"
                        | "br"
                        | "pre"
                        | "ul"
                        | "ol"
                        | "li"
                        | "mark"
                        | "s"
                        | "sub"
                        | "sup"
                )
            {
                return None;
            }
            pending.push(node);
            count += 1;
        }
    }
    Some(count)
}

fn runtime_container_nodes<'a>(
    container: &'a Value,
    owner: &str,
    paths: &mut std::collections::BTreeSet<&'a str>,
    remaining: &mut Vec<(&'a Value, Option<&'a str>)>,
) -> Option<u64> {
    if !owner.starts_with("/html[1]/body[1]") || container["attributes"].get("is").is_some() {
        return None;
    }
    if container["children"]
        .as_array()?
        .iter()
        .any(|node| node["provenance"].get("runtimeAnnotation").is_some())
    {
        return runtime_annotation(container, owner, paths);
    }
    if container["children"]
        .as_array()?
        .iter()
        .any(|child| child["provenance"]["mechanism"] == "innerHTML")
    {
        if !matches!(
            container["tag"].as_str()?,
            "div"
                | "span"
                | "main"
                | "section"
                | "article"
                | "aside"
                | "header"
                | "footer"
                | "output"
        ) {
            return None;
        }
        return runtime_fragment_container_nodes(container, owner, paths);
    }
    runtime_generic_container(container, owner, paths, remaining)
}

// The observer attests to an empty placeholder removed at the same child
// slot. Independently check the two live paths and consume the old identity
// exactly once, without putting it in the source-location map.
fn runtime_vector<'a>(
    svg: &'a Value,
    parent: &Value,
    ordinal: usize,
    paths: &mut std::collections::BTreeSet<&'a str>,
    seen: &mut std::collections::BTreeSet<&'a str>,
) -> Option<()> {
    let owner = parent["shippedXpath"].as_str()?;
    let replaced = svg["provenance"]["replaced"].as_str()?;
    let (base, slot) = replaced.rsplit_once('/')?;
    let (tag, index) = slot.strip_suffix(']')?.split_once('[')?;
    let index = index.parse::<usize>().ok()?;
    let [path] = svg["children"].as_array()?.as_slice() else {
        return None;
    };
    let address = svg["xpath"].as_str()?;
    let shape = path["xpath"].as_str()?;
    if base != owner
        || !owner.starts_with("/html[1]/body[1]/")
        || parent["attributes"].get("is").is_some()
        || !matches!(tag, "span" | "i")
        || index == 0
        || slot != format!("{tag}[{index}]")
        || !seen.insert(replaced)
        || svg["tag"] != "svg"
        || path["tag"] != "path"
        || !path["children"].as_array()?.is_empty()
        || address != format!("{}/svg[{ordinal}]", parent["xpath"].as_str()?)
        || shape != format!("{address}/path[1]")
        || !paths.insert(address)
        || !paths.insert(shape)
    {
        return None;
    }
    for node in [svg, path] {
        let proof = &node["provenance"];
        if node["kind"] != "element"
            || !node["shippedXpath"].is_null()
            || proof["mechanism"] != "createElementNS"
            || proof["runtimeOnly"] != true
            || proof["label"] != "runtime-created"
            || proof["replaced"] != replaced
            || proof.get("runtimeOwner").is_some()
            || node.get("shadowBoundary").is_some()
        {
            return None;
        }
    }
    let attrs = svg["attributes"].as_object()?;
    if svg["attributes"]["aria-hidden"] != "true"
        || svg["attributes"]["focusable"] != "false"
        || !attrs.iter().all(|(name, value)| {
            value.is_string()
                && match name.as_str() {
                    "class" | "aria-hidden" | "focusable" | "viewBox" => true,
                    "role" => value == "img",
                    "xmlns" => value == "http://www.w3.org/2000/svg",
                    key => {
                        key.starts_with("data-")
                            && !key.starts_with("data-dui-")
                            && !key.starts_with("data-model-")
                            && key
                                .bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
                    }
                }
        })
    {
        return None;
    }
    let data = path["attributes"]["d"].as_str()?;
    if data.trim().is_empty()
        || data.len() > 65536
        || !path["attributes"]
            .as_object()?
            .iter()
            .all(|(k, v)| k == "d" || (k == "fill" && v == "currentColor"))
    {
        return None;
    }
    Some(())
}

/// The sheets of the document by the element that owns them, and none where two name the same.
fn sheets_by_owner(execution: &Value) -> std::collections::BTreeMap<&str, Option<&Value>> {
    let mut sheets = std::collections::BTreeMap::new();
    for sheet in execution["stylesheets"].as_array().into_iter().flatten() {
        if let Some(owner) = sheet["ownerXpath"].as_str() {
            sheets
                .entry(owner)
                .and_modify(|v| *v = None)
                .or_insert(Some(sheet));
        }
    }
    sheets
}

/// Whether the element is a `style` a script put in the head, with a sheet that can be read.
fn generated_style(node: &Value, current: &str, sheet: Option<&Value>) -> bool {
    node["tag"] == "style"
        && current.starts_with("/html[1]/head[1]/style[")
        && current.matches('/').count() == 3
        && node["children"]
            .as_array()
            .is_some_and(|children| children.iter().all(|n| n["kind"] == "text"))
        && sheet.is_some_and(|sheet| {
            sheet["kind"] == "style"
                && sheet["initial"] == false
                && sheet["status"] == "readable"
                && sheet["unsupportedReason"].is_null()
                && sheet["cssText"].is_string()
        })
}

// Index only the worker's own fields. Attributes supplied by the application
// are never proof, and a shipped element may occur at most once in a snapshot.
pub(super) fn shipped_paths(
    execution: &Value,
) -> Result<(std::collections::BTreeMap<&str, &str>, u64), String> {
    let mut remaining = vec![(&execution["tree"], None)];
    let mut styles = 0;
    let mut leaves = 0;
    let mut hints = 0;
    let mut accessibility = 0;
    let mut additions = 0;
    let mut icons = 0;
    let mut current_paths = std::collections::BTreeSet::new();
    let mut sheets = sheets_by_owner(execution);
    let mut paths = std::collections::BTreeMap::new();
    let mut seen = std::collections::BTreeSet::new();
    while let Some((node, parent)) = remaining.pop() {
        if node["kind"] == "text" {
            continue;
        }
        let current = node["xpath"]
            .as_str()
            .ok_or("execution-proof-missing: no live element path")?;
        if !current_paths.insert(current) {
            return Err("execution-proof-missing: duplicate live path".into());
        }
        let Some(original) = node["shippedXpath"].as_str() else {
            if runtime_only_leaf(node, current, parent) {
                leaves += 1;
                continue;
            }
            if runtime_resource_hint(node, current, parent) {
                hints += 1;
                continue;
            }
            if let Some(count) = runtime_accessibility_group(node, current, parent) {
                for child in node["children"].as_array().into_iter().flatten() {
                    let path = child["xpath"]
                        .as_str()
                        .ok_or("execution-proof-missing: no live link path")?;
                    if !current_paths.insert(path) {
                        return Err("execution-proof-missing: duplicate live path".into());
                    }
                }
                accessibility += count;
                continue;
            }
            // Generated CSS needs a readable owner at the exact path.
            if !generated_style(node, current, sheets.remove(current).flatten()) {
                return Err(
                    "execution-proof-missing: static element has no shipped identity".into(),
                );
            }
            styles += 1;
            continue;
        };
        if current.is_empty()
            || original.is_empty()
            || paths.insert(current, original).is_some()
            || !seen.insert(original)
        {
            return Err("execution-proof-missing: ambiguous shipped element identity".into());
        }
        if let Some(children) = node["children"].as_array() {
            let has_owner = |child: &Value| child["provenance"].get("runtimeOwner").is_some();
            if children.iter().any(has_owner) {
                additions +=
                    runtime_container_nodes(node, original, &mut current_paths, &mut remaining)
                        .ok_or("execution-proof-missing: invalid runtime container subtree")?;
            }
            let mut ordinal = 0;
            for child in children {
                if child["tag"] == "svg" {
                    ordinal += 1;
                }
                if child["provenance"].get("replaced").is_some() {
                    runtime_vector(child, node, ordinal, &mut current_paths, &mut seen)
                        .ok_or("execution-proof-missing: invalid vector replacement")?;
                    icons += 1;
                } else if !has_owner(child) {
                    remaining.push((child, Some(original)));
                }
            }
        }
    }
    let reported = |key: &str| json_u64(execution["documentScripts"].get(key));
    for (counted, key, what) in [
        (leaves, "runtimeOnlyLeafCount", "runtime-only leaf"),
        (hints, "runtimeResourceHintCount", "resource hint"),
        (
            accessibility,
            "runtimeAccessibilityCount",
            "runtime accessibility",
        ),
        (additions, "runtimeContainerCount", "runtime container"),
        (icons, "runtimeIconCount", "vector replacement"),
    ] {
        if counted != reported(key) {
            return Err(format!(
                "execution-proof-missing: inconsistent {what} evidence"
            ));
        }
    }
    Ok((
        paths,
        styles + leaves + hints + accessibility + additions + 2 * icons,
    ))
}

#[cfg(test)]
mod tests {
    use super::shipped_paths;
    use serde_json::{Value, json};

    #[test]
    fn vector_witness_binds_shipped_slot_and_both_runtime_nodes() {
        let owner = "/html[1]/body[1]/button[1]";
        let old = format!("{owner}/span[1]");
        let live = format!("{owner}/svg[1]");
        let proof = json!({"runtimeOnly":true,"label":"runtime-created","mechanism":"createElementNS","replaced":old});
        let report = json!({
            "documentScripts":{"runtimeIconCount":1},
            "tree":{"kind":"element","tag":"button","xpath":owner,"shippedXpath":owner,"attributes":{},
                "children":[{"kind":"element","tag":"svg","xpath":live,"provenance":proof,
                "attributes":{"aria-hidden":"true","focusable":"false"},
                "children":[{"kind":"element","tag":"path","xpath":format!("{live}/path[1]"),
                    "provenance":proof,"attributes":{"d":"M0 0L2 2Z"},"children":[]}]}]}
        });
        let (paths, count) = shipped_paths(&report).expect("bound vector");
        assert_eq!((paths.len(), count), (1, 2));
        assert!(!paths.contains_key(live.as_str()));
        for (pointer, value) in [
            ("/documentScripts/runtimeIconCount", json!(2)),
            ("/tree/children/0/xpath", json!(format!("{owner}/svg[2]"))),
            (
                "/tree/children/0/provenance/replaced",
                json!("/html[1]/body[1]/i[1]"),
            ),
            (
                "/tree/children/0/children/0/xpath",
                json!(format!("{live}/path[2]")),
            ),
            (
                "/tree/children/0/children/0/provenance/replaced",
                json!(format!("{owner}/i[2]")),
            ),
            (
                "/tree/children/0/children/0/provenance/mechanism",
                json!("cloneNode"),
            ),
        ] {
            let mut changed = report.clone();
            *changed.pointer_mut(pointer).expect("test field") = value;
            assert!(shipped_paths(&changed).is_err(), "{pointer}");
        }
        let mut reused = report.clone();
        reused["tree"]["children"].as_array_mut().expect("children").push(json!({
            "kind":"element","tag":"span","xpath":old,"shippedXpath":old,"attributes":{},"children":[]
        }));
        assert!(shipped_paths(&reused).is_err());
    }

    #[test]
    fn annotation_witness_needs_matching_owner_ordinal_and_text() {
        let owner = "/html[1]/body[1]/label[1]";
        let report = json!({
            "documentScripts":{"runtimeContainerCount":1},
            "tree":{"kind":"element","tag":"label","xpath":owner,"shippedXpath":owner,"attributes":{},
                "children":[{"kind":"text","value":"Name"},
                   {"kind":"element","tag":"span","attributes":{},"xpath":format!("{owner}/span[1]"),
                   "provenance":{"runtimeOnly":true,"runtimeOwner":owner,"runtimeAnnotation":true,"mechanism":"createElement","label":"runtime-created"},
                   "children":[{"kind":"text","value":"Hint"}]}]}
        });
        let (paths, count) = shipped_paths(&report).expect("bound annotation");
        assert_eq!((paths.len(), count), (1, 1));
        for (path, value) in [
            ("/tree/children/0/value", json!(" ")),
            ("/tree/children/1/tag", json!("button")),
            ("/tree/children/1/provenance/runtimeOwner", json!("foreign")),
            (
                "/tree/children/1/provenance/runtimeAnnotation",
                json!(false),
            ),
            ("/tree/children/1/xpath", json!(format!("{owner}/span[2]"))),
            (
                "/tree/children/1/attributes",
                json!({"onclick":"return true"}),
            ),
            ("/tree/children/1/children/0/kind", json!("element")),
            ("/tree/children/1/provenance/mechanism", json!("cloneNode")),
        ] {
            let mut bad = report.clone();
            *bad.pointer_mut(path).expect("pointer") = value;
            assert!(shipped_paths(&bad).is_err(), "{path}");
        }
    }

    #[test]
    fn runtime_container_evidence_is_bound_to_each_owner_path_and_count() {
        let owner = "/html[1]/body[1]/main[1]";
        let provenance = json!({"runtimeOnly":true,"runtimeOwner":owner,"mechanism":"innerHTML","label":"runtime-created"});
        let execution = json!({
            "documentScripts":{"runtimeContainerCount":2},
            "tree":{"kind":"element","tag":"main","xpath":owner,"shippedXpath":owner,
                "attributes":{},"children":[
                    {"kind":"element","tag":"p","attributes":{},"provenance":provenance,
                    "xpath":format!("{owner}/p[1]"),"children":[
                    {"kind":"element","tag":"code","attributes":{},"provenance":provenance,
                     "xpath":format!("{owner}/p[1]/code[1]"),"children":[{"kind":"text","value":"ok"}]}]}]}
        });
        let (shipped, count) = shipped_paths(&execution).expect("bound runtime children");
        assert_eq!(count, 2);
        assert_eq!(shipped.len(), 1);
        for (pointer, value) in [
            ("/documentScripts/runtimeContainerCount", json!(1)),
            (
                "/tree/children/0/children/0/provenance/runtimeOwner",
                json!("/html[1]/body[1]/main[2]"),
            ),
            (
                "/tree/children/0/children/0/provenance/mechanism",
                json!("cloneNode"),
            ),
            (
                "/tree/children/0/children/0/xpath",
                json!(format!("{owner}/p[1]/code[2]")),
            ),
            (
                "/tree/children/0/children/0/attributes",
                json!({"is":"custom-code"}),
            ),
            ("/tree/children/0/children/0/tag", json!("script")),
        ] {
            let mut changed = execution.clone();
            *changed.pointer_mut(pointer).expect("test path") = value;
            assert!(shipped_paths(&changed).is_err(), "{pointer}");
        }
        let mut changed = execution.clone();
        changed["tree"]["children"][0]["children"][0]["shippedXpath"] =
            json!("/html[1]/body[1]/code[1]");
        assert!(shipped_paths(&changed).is_err());
    }

    #[test]
    fn shipped_identity_requires_unique_paths_and_independent_owner_evidence() {
        let path = "/html[1]/head[1]/style[1]";
        let mut execution = json!({
            "tree":{"kind":"element","tag":"html","xpath":"/html[1]","shippedXpath":"/html[1]",
                "children":[{"kind":"element","tag":"style","xpath":path,"children":[]}]},
            "stylesheets":[{"kind":"style","ownerXpath":path,"initial":false,"status":"readable","cssText":""}]
        });
        let (paths, styles) = shipped_paths(&execution).expect("bound stylesheet");
        assert_eq!(styles, 1);
        assert!(!paths.contains_key(path));
        for (key, value) in [
            ("status", json!("unreadable")),
            ("initial", json!(true)),
            ("ownerXpath", json!("/elsewhere")),
            ("unsupportedReason", json!("unknown")),
            ("cssText", Value::Null),
        ] {
            let mut changed = execution.clone();
            changed["stylesheets"][0][key] = value;
            assert!(shipped_paths(&changed).is_err(), "{key}");
        }
        let duplicate = execution["stylesheets"][0].clone();
        execution["stylesheets"]
            .as_array_mut()
            .expect("sheets")
            .push(duplicate);
        assert!(shipped_paths(&execution).is_err());
        execution["tree"]["children"][0]["shippedXpath"] = json!("/html[1]");
        assert!(shipped_paths(&execution).is_err());
    }
}
