//! A rendered route, a possible link and a tested transition are three different
//! observations. Bind each to the case it was planned for.
use crate::{
    causes::{known_cause, rectangle_trace, script_blockers, stylesheet_problem, time_limit},
    dom::{self, Content, origin, route_of},
    files::{hash, normalize},
    json::{Json, obj, sorted},
    layout::measurement,
    plan::Case,
    replay::Job,
};
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};
use url::Url;

pub struct Context<'a> {
    pub paths: &'a BTreeSet<String>,
    pub root: &'a str,
    pub app: Option<&'a Json>,
}

#[expect(clippy::expect_used, reason = "the patterns are constants")]
fn pattern(text: &str) -> Regex {
    Regex::new(text).expect("valid pattern")
}

static METHOD: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"\.([A-Za-z][a-zA-Z0-9]{0,63}) is not a function$"));
static ADDRESS: LazyLock<Regex> = LazyLock::new(|| pattern(r"https?://[^\s\x{feff}]+"));
static LANGUAGE: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i-u)^[a-z]{2,3}(?:-[a-z0-9]{2,8}){0,2}$"));

/// Match both the starting and final URL. A redirect is not proof of the entry.
fn matches_entry(details: &Json, route: &str) -> bool {
    let url = |value: &Json| value.str().and_then(|text| Url::parse(text).ok());
    let input = &details["input"];
    let (Some(start), Some(end)) = (url(&input["baseUrl"]), url(&details["location"]["href"]))
    else {
        return false;
    };
    let routing = &details["routing"];
    let hash_mode = routing["observedMode"].is("hash");
    let prefix = &input["sitePrefix"];
    let mut route = route.to_owned();
    if !prefix.is_undef() {
        let Some(prefix) = prefix.str() else {
            return false;
        };
        if hash_mode
            || !input["assetPrefix"].is(prefix)
            || !routing["retainedMappedRoute"].is(&route)
            || routing["documentBinding"]["matched"].bool() != Some(true)
            || !details["settledUrl"].is(start.as_str())
        {
            return false;
        }
        route = mount(prefix) + &route;
    }
    origin(&start) == origin(&end)
        && start.path() == end.path()
        && route_of(&start, hash_mode).as_deref() == Some(&route)
        && route_of(&end, hash_mode).as_deref() == Some(&route)
}

/// A directory prefix without its final slash.
pub fn mount(prefix: &str) -> String {
    prefix.strip_suffix('/').unwrap_or(prefix).into()
}

fn same_size(input: &Json, job: &Job) -> bool {
    input["width"].count() == Some(job.width) && input["height"].count() == Some(job.height)
}

/// A selected time must be the planned one. No selection means the combined states.
fn wrong_time(states: &Json, job: &Job) -> bool {
    let selection = &states["selection"];
    !states.truthy()
        || states["selectionError"].truthy()
        || match job.time_ms {
            None => !selection.is_null(),
            Some(time) => selection["timeMs"].count() != Some(time),
        }
}

fn failed(details: &Json) -> bool {
    !details["completedWithoutFatalError"].truthy()
        || !details["settled"].truthy()
        || details["moduleError"].truthy()
        || !details["uncaughtErrors"].items().is_empty()
        || !details["tree"].truthy()
}

/// The selected URL is evidence of arrival for one run, even if the document cannot be
/// associated with its original component. It proves no route edge. Only echo paths
/// already in the review list, never arbitrary session URLs.
fn navigation(job: &Job, raw: &Json, context: &Context) -> Option<Json> {
    let app = context.app?;
    let details = &raw["details"];
    let input = &details["input"];
    let mode = details["routing"]["observedMode"].str()?;
    let href = details["location"]["href"].str()?;
    let site = &app["sitePrefix"];
    if !input.truthy()
        || failed(details)
        || !details["settledUrl"].is(href)
        || !["path", "hash"].contains(&mode)
        || !raw["component"].is(&job.component)
        || !input["root"].is(context.root)
        || !same_size(input, job)
        || input["assetPrefix"] != *site.or(&app["assetPrefix"])
        || input["sitePrefix"] != *site
        || wrong_time(&details["timeStates"], job)
    {
        return None;
    }
    let start = Url::parse(input["baseUrl"].str()?).ok()?;
    let end = Url::parse(href).ok()?;
    let prefix = site.str().map(mount).unwrap_or_default();
    let hash_mode = mode == "hash";
    let entry = format!("{}{prefix}{}", origin(&start), job.route);
    if !["http", "https"].contains(&start.scheme())
        || origin(&start) != origin(&end)
        || (app["origin"].truthy() && !app["origin"].is(&origin(&start)))
        || start.as_str() != entry
        || start == end
        || !end.username().is_empty()
        || end.password().is_some_and(|password| !password.is_empty())
        || end.query().is_some_and(|query| !query.is_empty())
        || (hash_mode && start.path() != end.path())
        || (!hash_mode && !end.path().starts_with(&format!("{prefix}/")))
    {
        return None;
    }
    let path = route_of(&end, hash_mode)?;
    let path = if hash_mode {
        path.as_str()
    } else {
        &path[prefix.len()..]
    };
    if !path.starts_with('/')
        || path.starts_with("//")
        || path.contains(['?', '#', '\\'])
        || path == job.route
    {
        return None;
    }
    let variant = path
        .strip_suffix('/')
        .map_or_else(|| format!("{path}/"), String::from);
    let reviewed = &app["expect"];
    let (route, matched) = if reviewed.has(path) {
        (path.into(), "exact")
    } else if !variant.is_empty() && reviewed.has(&variant) {
        (variant.into(), "trailing-slash-difference")
    } else {
        (Json::Null, "unlisted")
    };
    let language = details["tree"]["attributes"]["lang"]
        .str()
        .filter(|language| LANGUAGE.is_match(language));
    Some(obj! {
        "mode" => mode,
        "reviewedRoute" => route,
        "match" => matched,
        "documentLanguage" => language.map_or(Json::Null, Json::from),
    })
}

/// The document whose scripts were rejected, when it is the planned one.
fn rejected<'a>(details: &'a Json, job: &Job, root: &str) -> Option<&'a Json> {
    let input = &details["input"];
    let shipped = details["tree"]["shippedXpath"].is("/html[1]");
    (input["root"].is(root) && same_size(input, job) && shipped)
        .then_some(&details["documentScripts"])
}

/// Keep the original execution cause. A successful layout reply need not contain a usable
/// rectangle, and a measured rectangle need not fix a script.
fn rectangle_retry(details: &Json, job: &Job, root: &str) -> Option<Json> {
    let failures = rejected(details, job, root)?["failures"].arr()?;
    let scripts = failures.iter().all(|failure| {
        ["inline-script-error", "external-script-error"]
            .iter()
            .any(|kind| failure["type"].is(kind))
    });
    if failures.is_empty() || !scripts {
        return None;
    }
    rectangle_trace(&details["layoutBridge"]["rectangleRetry"])
}

fn base(case: &Case, raw: &Json) -> Json {
    let expected = &case.expected;
    let source_match = match (case.source.as_deref(), &expected["source"]) {
        (None | Some(""), _) => "unknown",
        (Some(_), source) if !source.truthy() => "recorded",
        (Some(actual), source) if source.is(actual) => "matched",
        (Some(_), _) => "mismatch",
    };
    let mut row = case.job.json();
    row.extend(obj! {
        "state" => case.job.state(),
        "expectations" => sorted(expected.entries().iter().map(|(key, _)| key.clone())),
        "screen" => case.screen.as_str(),
        "source" => case.source.as_deref(),
        "sourceMatch" => source_match,
        "elapsedMs" => raw["elapsedMs"].or_null(),
        "interaction" => "untested",
        "pixels" => "untested",
        "authentication" => "untested",
    });
    row
}

fn stop(base: &Json, reason: &str, execution: &str) -> Json {
    let unspecified = base["expectations"].items().is_empty();
    let mut row = base.clone();
    row.extend(obj! {
        "execution" => execution,
        "reason" => reason,
        "content" => "unknown",
        "localeMatch" => "unknown",
        "expectationMatch" => if unspecified { "unspecified" } else { "unknown" },
        "links" => Vec::<Json>::new(),
        "stateMatch" => "unknown",
    });
    row
}

fn unexecuted(base: &Json, job: &Job, raw: &Json, root: &str, observed: Option<Json>) -> Json {
    let details = &raw["details"];
    let failure = &details["failure"];
    let message = failure["error"]["message"].str();
    let method = message
        .and_then(|message| METHOD.captures(message))
        .map(|found| format!("missing-method:{}", &found[1]));
    let reason = raw["failure"].or(failure["code"].or(&raw["status"]));
    let reason = method.unwrap_or_else(|| reason.str().unwrap_or("failed").into());
    let execution = if raw["status"].is("unsupported") {
        "unsupported"
    } else {
        "blocked"
    };
    let mut row = stop(base, &reason, execution);
    row.set("observedNavigation", observed);
    // Group recurring runtime diagnostics without publishing message payloads.
    row.set(
        "diagnostic",
        message.map(|message| hash(ADDRESS.replace_all(message, "<url>").as_bytes())),
    );
    if raw["status"].is("execution-failed") {
        let cause = &raw["executionCause"];
        let input = raw["failure"].is("execution-input-missing");
        if input && cause.is("script-execution") {
            row.set("rectangleRetry", rectangle_retry(details, job, root));
        }
        if raw["failure"].is("execution-proof-missing") && cause.is("unproven-document-mutation") {
            let pattern = rejected(details, job, root)
                .and_then(|scripts| dom::mutation_pattern(&details["tree"], scripts));
            row.set("mutationPattern", pattern);
        }
        if input && let Some(primary) = cause.str() {
            row.set(
                "scriptBlockers",
                script_blockers(primary, &raw["scriptBlockers"]),
            );
        }
        row.set("executionCause", known_cause(cause));
    }
    row
}

pub fn assess(case: &Case, raw: Option<&Json>, context: &Context) -> Json {
    let job = &case.job;
    let base = base(case, raw.unwrap_or(&Json::Undef));
    if let Some(reason) = case.blocked {
        return stop(&base, reason, "blocked");
    }
    let Some(raw) = raw else {
        return stop(&base, "not-run", "untested");
    };
    if raw["job"] != job.json() {
        return stop(&base, "case-mismatch", "blocked");
    }
    let observed = navigation(job, raw, context);
    if !raw["status"].is("executed") {
        return unexecuted(&base, job, raw, context.root, observed);
    }
    let details = &raw["details"];
    let input = &details["input"];
    if !input.truthy() || !raw["expanded"].truthy() || failed(details) {
        return stop(&base, "incomplete-execution", "blocked");
    }
    if !raw["component"].is(&job.component)
        || !same_size(input, job)
        || !input["root"].is(context.root)
    {
        return stop(&base, "input-mismatch", "blocked");
    }
    if !matches_entry(details, &job.route) {
        let mut row = stop(&base, "different-destination", "blocked");
        row.set("observedNavigation", observed);
        return row;
    }
    if wrong_time(&details["timeStates"], job) {
        return stop(&base, "state-mismatch", "blocked");
    }
    executed(case, base, raw, context)
}

/// Session recovery changes the default state. Keep the evidence useful without copying
/// any storage keys, profile names, values or provenance.
fn session(details: &Json) -> Option<Json> {
    let session = details["authenticatedSession"].or(&details["metrics"]["authenticatedSession"]);
    if session.is_none() {
        return None;
    }
    let source = session["source"]
        .str()
        .filter(|source| ["declared", "derived"].contains(source));
    let mocked = session["mockValues"].arr().map(|values| !values.is_empty());
    Some(obj! {
        "source" => source.unwrap_or("unknown"),
        "mocked" => mocked.map_or(Json::Null, Json::Bool),
    })
}

/// URL, header, body and stylesheet content do not belong in coverage. A declared
/// response can change the screen despite a clean request ledger.
fn mocked_resources(details: &Json) -> Option<bool> {
    let answered = details["network"]["answered"].arr()?;
    let sheets = details["stylesheets"].arr()?;
    let named = answered.iter().all(|entry| entry["source"].str().is_some())
        && sheets.iter().all(|entry| entry["kind"].str().is_some());
    named.then(|| {
        answered
            .iter()
            .any(|entry| entry["source"].is("declared") || entry["provenance"].is("mock"))
            || sheets
                .iter()
                .any(|entry| entry["source"].is("declared-resource"))
    })
}

fn timing(details: &Json) -> Json {
    let states = &details["timeStates"];
    let offered = states["offered"].items();
    let times: Vec<Json> = if offered.len() <= 8 {
        offered
            .iter()
            .map(|state| state["timeMs"].clone())
            .collect()
    } else {
        Vec::new()
    };
    let (capped, beyond) = (&states["capped"], &states["beyondHorizon"]);
    obj! {
        "offeredTimes" => times,
        "truncatedStates" => capped.bool() == Some(true) || beyond.bool() == Some(true),
        "timeEvidence" => obj! {
            "settleMs" => &details["settle"]["virtualTime"],
            "maxStates" => &states["bounds"]["maxStates"],
            "horizonMs" => &states["bounds"]["horizonMs"],
            "capped" => capped,
            "beyondHorizon" => beyond,
        },
    }
}

/// Which declared checks the settled document does not meet.
fn unmet(expected: &Json, dom: &Content) -> BTreeSet<String> {
    let mut unmet = BTreeSet::new();
    let heading = expected["heading"].str().filter(|text| !text.is_empty());
    let headings = &expected["headings"];
    let ordered = || {
        let wanted = headings.items().iter();
        let wanted: Vec<_> = wanted
            .map(|text| normalize(text.str().unwrap_or_default()))
            .collect();
        wanted == dom.headings
    };
    if heading.is_some_and(|text| !dom.headings.contains(&normalize(text)))
        || (headings.truthy() && !ordered())
    {
        unmet.insert("heading-mismatch".into());
    }
    let absent = |names: &Json, found: &dyn Fn(&str) -> bool| {
        names
            .items()
            .iter()
            .any(|name| !name.str().is_some_and(found))
    };
    if absent(&expected["links"], &|link| dom.links.contains(link)) {
        unmet.insert("missing-link".into());
    }
    if absent(&expected["controls"], &|name| dom.controls.contains(name)) {
        unmet.insert("missing-control".into());
    }
    unmet
}

fn layout_blockers(layout: &Json, blockers: &mut BTreeSet<String>) {
    let mut add = |found: bool, reason: &str| {
        if found {
            blockers.insert(reason.into());
        }
    };
    let positive = |value: &Json| value.num().is_some_and(|value| value > 0.0);
    // A withheld callback can leave content transparent even when every declared heading
    // is present. It supplies no numeric answer to taint.
    let observations = &layout["intersections"];
    if positive(&observations["unknownChecks"]) {
        let live = &observations["liveLayout"];
        add(true, "intersection-unknown");
        add(positive(&live["layoutLimit"]), "intersection-layout-limit");
        add(
            positive(&live["attemptLimit"]),
            "intersection-attempt-limit",
        );
    }
    let scrolls = layout["unresolvedScrolls"].truthy();
    let moved = layout["elementScrollMoved"].truthy();
    add(layout["reads"].is_null(), "measurement-evidence-missing");
    add(scrolls, "unresolved-scroll");
    add(moved, "unverified-scroll-offset");
    let unknown = layout["nonFinite"].truthy()
        || layout["pending"].truthy()
        || layout["converged"].bool() == Some(false);
    add(unknown || scrolls || moved, "layout-read-unknown");
}

fn executed(case: &Case, base: Json, raw: &Json, context: &Context) -> Json {
    let (job, expected, details) = (&case.job, &case.expected, &raw["details"]);
    let dom = dom::content(
        &details["tree"],
        details["location"]["href"].str().unwrap_or_default(),
        context.paths,
        details["routing"]["observedMode"].is("hash"),
        details["input"]["sitePrefix"].str(),
    );
    let lang = &details["tree"]["attributes"]["lang"];
    let planned = job.locale.to_lowercase();
    let required = expected["locale"].str().filter(|locale| !locale.is_empty());
    let locale_match = match lang.str() {
        None | Some("") => "unknown",
        Some(lang)
            if lang.to_lowercase() == planned
                && required.is_none_or(|locale| locale.to_lowercase() == planned) =>
        {
            "matched"
        }
        Some(_) => "mismatch",
    };
    let mut blockers = BTreeSet::new();
    let mut add = |reason: &str| {
        blockers.insert(reason.to_owned());
    };
    let mut timing = timing(details);
    let mut dated = timing.clone();
    dated.set("state", &base["state"]);
    let missing_time = time_limit(&dated) == Some("missing");
    if missing_time {
        add("time-evidence-missing");
        timing.set("offeredTimes", Vec::<Json>::new());
        timing.set("timeEvidence", Json::Null);
    }
    let session = session(details);
    if let Some(session) = &session {
        add(if session["mocked"].truthy() {
            "mocked-session"
        } else {
            "session-unverified"
        });
    }
    let mocked = mocked_resources(details);
    let style_problem = stylesheet_problem(&raw["unknownSheetCount"]);
    if let Some(problem) = style_problem {
        add(problem);
    }
    match mocked {
        None => add("resource-evidence-missing"),
        Some(true) => add("mocked-resource"),
        Some(false) => {}
    }
    if dom.signature.is_none() {
        add("no-content-evidence");
    }
    let source_match = base["sourceMatch"].str().unwrap_or("unknown");
    if ["mismatch", "unknown"].contains(&source_match) {
        add(&format!("source-{source_match}"));
    }
    if locale_match != "matched" {
        add(&format!("locale-{locale_match}"));
    }
    let (lost, waiting) = (
        &details["network"]["failed"],
        &details["network"]["pending"],
    );
    if lost.arr().is_none() || waiting.arr().is_none() {
        add("resource-evidence-missing");
    }
    for request in lost.items().iter().chain(waiting.items()) {
        let kind = request["type"].str().unwrap_or("unknown");
        add(&format!("resource-unavailable:{kind}"));
    }
    if !details["errors"].items().is_empty() {
        add("runtime-diagnostic");
    }
    if let Some(reason) = raw["verification"]
        .str()
        .filter(|reason| !reason.is_empty())
    {
        add(reason);
    }
    let layout = measurement(details);
    layout_blockers(&layout, &mut blockers);
    let mut unmet = unmet(expected, &dom);
    blockers.extend(unmet.iter().cloned());
    if expected["source"].truthy() && source_match != "matched" {
        unmet.insert(format!("source-{source_match}"));
    }
    if required.is_some() && locale_match != "matched" {
        unmet.insert(format!("locale-{locale_match}"));
    }
    let expectation = if base["expectations"].items().is_empty() {
        "unspecified"
    } else if unmet.is_empty() {
        "matched"
    } else {
        "unmet"
    };
    let unverified = missing_time || session.is_some() || mocked != Some(false);
    let count = |requests: &Json| {
        requests
            .arr()
            .map_or(Json::Null, |requests| requests.len().into())
    };
    let sheets = if style_problem == Some("stylesheet-evidence-missing") {
        Json::Null
    } else {
        raw["unknownSheetCount"].clone()
    };
    let mut row = base;
    row.extend(obj! {
        "execution" => "executed",
        "expectationMatch" => expectation,
        "content" => if dom.signature.is_some() { "observed" } else { "unknown" },
        "signature" => dom.signature.map_or(Json::Null, Json::from),
        "localeMatch" => locale_match,
        "documentLanguage" => lang.or_null(),
        "stateMatch" => if unverified { "unverified" } else { "matched" },
        "mockedResources" => mocked.map_or(Json::Null, Json::Bool),
        "unknownSheetCount" => sheets,
        "sessionEvidence" => session,
    });
    row.extend(timing);
    row.extend(obj! {
        "controls" => sorted(dom.controls.into_iter().map(String::from)),
        "links" => sorted(dom.links),
        "unmappedLinks" => dom.unmapped_links,
        "textNodes" => dom.text_nodes,
        "failed" => count(lost),
        "pending" => count(waiting),
        "layout" => layout,
        "blockers" => sorted(blockers),
    });
    row
}
