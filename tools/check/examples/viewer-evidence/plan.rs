//! Independently enumerate the cases of a mapped application.
use crate::{
    Result,
    json::{Json, obj},
    locale,
    replay::Job,
};
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Case {
    pub job: Job,
    pub screen: String,
    pub source: Option<String>,
    pub expected: Json,
    pub blocked: Option<&'static str>,
}

impl Case {
    pub fn json(&self) -> Json {
        obj! {
            "job" => self.job.json(),
            "screen" => self.screen.as_str(),
            "source" => self.source.as_deref(),
            "expected" => &self.expected,
            "blocked" => self.blocked,
        }
    }
}

/// Exact paths bound to a language. A directory URL and its slashless counterpart are
/// distinct inputs.
fn bindings(app: &Json) -> Result<&[(String, Json)]> {
    let bindings = &app["routeLocales"];
    if bindings.is_undef() {
        return Ok(&[]);
    }
    if !bindings.is_object() {
        return Err("Expected routeLocales to map exact paths to language tags".into());
    }
    for (path, tag) in bindings.entries() {
        let valid = |part: &str| {
            !part.is_empty()
                && part != "."
                && part != ".."
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
        };
        let inner = path.strip_prefix('/');
        let inner = inner.map(|path| path.strip_suffix('/').unwrap_or(path));
        if path.len() > 2048
            || (path != "/" && !inner.is_some_and(|path| path.split('/').all(valid)))
        {
            return Err("Invalid routeLocales path".into());
        }
        if tag.str().and_then(locale::language).is_none() {
            return Err("Invalid routeLocales language".into());
        }
    }
    Ok(bindings.entries())
}

/// Resolve requirements before computing evidence keys. A control required at one size
/// must never supply a screen check for another size.
fn for_viewport(expected: &Json, width: u64, height: u64) -> Json {
    let mut common = obj! {};
    for (key, value) in expected.entries() {
        if key != "controlsByViewport" {
            common.set(key.as_str(), value);
        }
    }
    let extra = &expected["controlsByViewport"][format!("{width}x{height}").as_str()];
    if extra.is_undef() {
        return common;
    }
    let mut controls: Vec<Json> = Vec::new();
    for control in common["controls"].items().iter().chain(extra.items()) {
        if !controls.contains(control) {
            controls.push(control.clone());
        }
    }
    common.set("controls", controls);
    common
}

/// A pattern has no concrete page to run.
fn is_pattern(route: &str) -> bool {
    route
        .split('/')
        .skip(1)
        .any(|part| part.starts_with([':', '*', '[']))
}

fn blocker(
    route: &str,
    entries: &[&Json],
    locales: &[&str],
    binding: Option<&str>,
) -> Option<&'static str> {
    let [target] = entries else {
        return Some(if entries.is_empty() {
            "missing-route"
        } else {
            "ambiguous-route"
        });
    };
    if !target["route"].truthy()
        || !route.starts_with('/')
        || route.starts_with("//")
        || is_pattern(route)
    {
        return Some("unbound-route");
    }
    if !target["component"].truthy() {
        return Some("missing-component");
    }
    let conflict = binding
        .zip(locales.first())
        .is_some_and(|(bound, mapped)| bound.to_lowercase() != mapped.to_lowercase());
    (locales.len() > 1 || conflict).then_some("ambiguous-locale")
}

pub fn plan(
    app: &Json,
    screens: &[Json],
    cells: &[Json],
    sizes: &[(u64, u64)],
) -> Result<Vec<Case>> {
    let bindings = bindings(app)?;
    let mut routes: Vec<(&str, Vec<&Json>)> = Vec::new();
    for screen in screens {
        let route = screen["route"].or(screen["routeTemplate"].or(&screen["id"]));
        let route = route
            .str()
            .ok_or("Expected a route or ID for every screen")?;
        match routes.iter_mut().find(|(known, _)| *known == route) {
            Some((_, entries)) => entries.push(screen),
            None => routes.push((route, vec![screen])),
        }
    }
    for (path, _) in app["expect"].entries() {
        if !routes.iter().any(|(known, _)| known == path) {
            routes.push((path, Vec::new()));
        }
    }
    let times: Option<Vec<_>> = app["times"].items().iter().map(Json::count).collect();
    let times = times.ok_or("Invalid app, language or time selection")?;
    let mut cases = Vec::new();
    for (route, entries) in routes {
        let mut locales: Vec<&str> = Vec::new();
        for cell in cells.iter().filter(|cell| cell["path"].is(route)) {
            if let Some(locale) = cell["locale"].str()
                && !locale.is_empty()
                && !locales.contains(&locale)
            {
                locales.push(locale);
            }
        }
        let binding = bindings
            .iter()
            .find(|(path, _)| path == route)
            .and_then(|(_, tag)| tag.str());
        let locale = binding
            .or(locales.first().copied())
            .or(app["language"].str());
        let locale = locale.unwrap_or_default();
        let blocked = blocker(route, &entries, &locales, binding)
            .or(locale.is_empty().then_some("missing-locale"));
        let target = match entries[..] {
            [target] => target,
            _ => &Json::Undef,
        };
        let text = |key: &str| target[key].str().unwrap_or_default().to_owned();
        for &(width, height) in sizes {
            for time_ms in std::iter::once(None).chain(times.iter().copied().map(Some)) {
                cases.push(Case {
                    job: Job {
                        component: text("component"),
                        route: route.into(),
                        locale: locale.into(),
                        width,
                        height,
                        time_ms,
                    },
                    screen: text("id"),
                    source: target["location"]["file"].str().map(String::from),
                    expected: for_viewport(&app["expect"][route], width, height),
                    blocked,
                });
            }
        }
    }
    Ok(cases)
}

fn nonempty(value: &Json) -> bool {
    value
        .str()
        .is_some_and(|text| !crate::files::trim(text).is_empty())
}

fn nonempty_list(value: &Json) -> bool {
    value
        .arr()
        .is_some_and(|items| !items.is_empty() && items.iter().all(nonempty))
}

fn valid_expectation(expected: &Json, sizes: &[(u64, u64)]) -> bool {
    expected.is_object()
        && !(expected.has("heading") && expected.has("headings"))
        && expected
            .entries()
            .iter()
            .all(|(key, value)| match key.as_str() {
                "controlsByViewport" => {
                    !value.entries().is_empty()
                        && value.entries().iter().all(|(viewport, names)| {
                            sizes.iter().any(|(w, h)| *viewport == format!("{w}x{h}"))
                                && nonempty_list(names)
                        })
                }
                "links" | "controls" | "headings" => nonempty_list(value),
                "heading" | "locale" | "source" => nonempty(value),
                _ => false,
            })
}

fn valid_prefix(prefix: &str) -> bool {
    let inner = prefix
        .strip_prefix('/')
        .and_then(|rest| rest.strip_suffix('/'));
    prefix.len() <= 1024
        && inner.is_some_and(|inner| {
            inner.split('/').all(|part| {
                !matches!(part, "" | "." | "..")
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || b"._~-".contains(&c))
            })
        })
}

/// Reject a misspelled or ambiguous specification before any replay starts.
pub fn validate(app: &Json, sizes: &[(u64, u64)]) -> Result {
    let times = &app["times"];
    let distinct = times.is_undef()
        || times.arr().is_some_and(|times| {
            times
                .iter()
                .enumerate()
                .all(|(index, time)| time.count().is_some() && !times[..index].contains(time))
        });
    if !["id", "language", "map"]
        .iter()
        .all(|key| app[*key].str().is_some_and(|v| !v.is_empty()))
        || !distinct
    {
        return Err("Invalid app, language or time selection".into());
    }
    for (route, expected) in app["expect"].entries() {
        if !valid_expectation(expected, sizes) {
            return Err(format!("Invalid viewer expectation: {route}").into());
        }
    }
    let (site, asset) = (&app["sitePrefix"], &app["assetPrefix"]);
    if !site.is_undef() && (site.str().is_none() || !asset.is_undef()) {
        return Err("Specify a single asset prefix or site prefix".into());
    }
    let prefix = site.or(asset);
    if !prefix.is_undef() && !prefix.str().is_some_and(valid_prefix) {
        return Err("Expected a canonical asset prefix such as /site/v1/".into());
    }
    let origin = &app["origin"];
    let canonical = |origin: &str| {
        (origin.starts_with("http://") || origin.starts_with("https://"))
            && url::Url::parse(origin).is_ok_and(|url| url.origin().ascii_serialization() == origin)
    };
    if !origin.is_undef() && !origin.str().is_some_and(canonical) {
        return Err("Expected an HTTP(S) origin without credentials, path or query".into());
    }
    for (key, message) in [
        ("inputs", "Expected an inputs file"),
        ("stylesheetCache", "Expected a stylesheet cache directory"),
    ] {
        if !app[key].is_undef() && !nonempty(&app[key]) {
            return Err(message.into());
        }
    }
    Ok(())
}

/// The components a rendered tree instantiates.
pub fn instances(node: &Json) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![node];
    while let Some(node) = pending.pop() {
        if node["kind"].is("instance")
            && let Some(component) = node["component"].str()
            && !found.iter().any(|known| known == component)
        {
            found.push(component.to_owned());
        }
        pending.extend(node["children"].items());
    }
    crate::json::sorted(found)
}

/// Match the CLI's project_app_root_near_model and mapped_document_binding. The archive
/// sidecar travels with the model. The outer map report alone cannot prove which root
/// will own the document in an isolated replay.
pub fn mounted_root(archive: &Path, root: &Path, id: &str) -> Result<std::path::PathBuf> {
    // Keep missing files, malformed metadata and local paths out of reports.
    mapped_root(archive, root)
        .ok_or_else(|| format!("Site prefix requires the mapped application root: {id}").into())
}

fn mapped_root(archive: &Path, root: &Path) -> Option<std::path::PathBuf> {
    let snapshot = crate::files::read(&archive.join("snapshot.json")).ok()?;
    let project = Path::new(snapshot["projectRoot"].str()?);
    let app = match &snapshot["app"] {
        app if app.is_none() => "",
        app => app.str()?,
    };
    if !project.is_absolute()
        || app.contains('\\')
        || app.starts_with(['/'])
        || app.starts_with("./")
        || app.split('/').any(|part| part == "..")
    {
        return None;
    }
    let candidate = crate::files::join(&project.canonicalize().ok()?, app);
    (candidate.is_dir() && root.canonicalize().ok()? == candidate).then_some(candidate)
}
