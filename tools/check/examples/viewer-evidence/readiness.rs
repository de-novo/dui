//! Release evidence is local. The inventory comes from a review of the projects,
//! independently of the maps being scored. A successful replay cannot prove pixels.
use crate::{
    Result,
    causes::{
        group_mutations, group_rectangles, group_scripts, known_cause, stylesheet_problem,
        time_limit,
    },
    collect::{Execute, Options, checksum, collect, payload},
    files::{bump, counts, hash, is_digest, is_hex},
    json::{Json, obj, order, sorted},
    locale,
    proof::{self, INTERACTIONS, named, quantity, require, text, unique},
    score::{Check, Checks, Rule, Status, Votes, limit, ratio, stress},
    summary::{checks_screen, summarize},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    path::{Path, PathBuf},
};

const SIZES: [(u64, u64); 3] = [(390, 844), (768, 1024), (1440, 920)];

/// The same build, route, locale, state and viewport. This links independently captured
/// measurements to one particular replay, including its model and inputs.
fn identity(row: &Json) -> String {
    let fields = ["app", "route", "locale", "state", "width", "height"];
    Json::Arr(fields.iter().map(|field| row[*field].clone()).collect()).text()
}

fn intact(row: &Json) -> bool {
    row["reused"].bool() == Some(false)
        && is_digest(&row["evidenceKey"])
        && row["checksum"].is(&checksum(&text(&row["evidenceKey"]), &payload(row)))
}

/// Use exactly the same identity rules before and after a costly replay.
fn input_differences(binary_hash: &Json, project: &Json, source: &Json) -> Vec<&'static str> {
    let version = if project["stylesheetCacheHash"].truthy() {
        2.0
    } else {
        1.0
    };
    let mut fields = Vec::new();
    for (name, expected) in [
        ("binaryHash", binary_hash.clone()),
        ("build", project["build"].clone()),
        ("revision", project["revision"].clone()),
        ("modelHash", project["modelHash"].clone()),
        ("inputEvidenceVersion", version.into()),
        ("inputsHash", project["inputsHash"].or_null()),
        ("inputAssetsHash", project["inputAssetsHash"].or_null()),
    ] {
        if source[name] != expected {
            fields.push(name);
        }
    }
    for name in [
        "stylesheetCacheHash",
        "originHash",
        "assetPrefixHash",
        "sitePrefixHash",
    ] {
        if source[name].or_null() != project[name].or_null() {
            fields.push(name);
        }
    }
    fields
}

fn valid_repository(value: &Json) -> bool {
    value.str().is_some_and(|name| {
        let part = |part: &str| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"_.-".contains(&c))
        };
        name.split_once('/')
            .is_some_and(|(owner, name)| part(owner) && part(name))
    })
}

fn valid_project(project: &Json) -> bool {
    let optional = |name: &str| project[name].is_none() || is_digest(&project[name]);
    let revision = |text: &str| text.len() == 40 && is_hex(text);
    named(&project["app"])
        && valid_repository(&project["repository"])
        && is_digest(&project["build"])
        && is_digest(&project["modelHash"])
        && [
            "stylesheetCacheHash",
            "inputsHash",
            "inputAssetsHash",
            "originHash",
            "assetPrefixHash",
            "sitePrefixHash",
        ]
        .into_iter()
        .all(optional)
        && (project["inputAssetsHash"].is_none() || !project["inputsHash"].is_none())
        && (project["sitePrefixHash"].is_none() || project["assetPrefixHash"].is_none())
        && project["revision"].str().is_some_and(revision)
        && !project["screens"].items().is_empty()
}

fn distinct(items: &[Json]) -> bool {
    items
        .iter()
        .enumerate()
        .all(|(index, item)| !items[..index].contains(item))
}

fn valid_screen(screen: &Json) -> Result {
    let dynamic = &screen["dynamic"];
    let known = |name: &Json| INTERACTIONS.iter().any(|known| name.is(known));
    require(
        dynamic.is_undef()
            || dynamic
                .arr()
                .is_some_and(|names| names.iter().all(known) && distinct(names)),
        "Invalid dynamic scope",
    )?;
    let probes = &screen["probes"];
    require(
        probes.is_undef()
            || probes.arr().is_some_and(|probes| {
                !probes.is_empty() && probes.iter().all(named) && distinct(probes)
            }),
        "Expected unique geometry probes",
    )?;
    let route = screen["route"].str().unwrap_or_default();
    require(
        named(&screen["id"])
            && named(&screen["route"])
            && route.starts_with('/')
            && !route.starts_with("//")
            && named(&screen["locale"]),
        "Expected screen ID, route and locale",
    )
}

#[derive(Default)]
struct Impact {
    apps: BTreeSet<String>,
    screens: BTreeSet<String>,
    cases: u64,
}

#[derive(Default)]
struct ProjectTotals {
    planned: u64,
    executed: u64,
    clean: u64,
    blocked: u64,
    unmeasured: u64,
}

#[derive(Default)]
struct Observed {
    rendered: u64,
    not_rendered: u64,
    images: u64,
    below_target: u64,
    locales: u64,
    mismatched_locales: u64,
}

impl Observed {
    /// These are independent observations, never inferred from a blocked execution, a
    /// language tag in the plan or a missing pair.
    fn add(&mut self, row: &Json) {
        match row["rendered"].bool() {
            Some(false) => self.not_rendered += 1,
            Some(true) => {
                self.rendered += 1;
                if let Some(ssim) = quantity(&row["ssim"]) {
                    self.images += 1;
                    self.below_target += u64::from(ssim < 0.95);
                }
                if let Some(matched) = row["localeMatched"].bool() {
                    self.locales += 1;
                    self.mismatched_locales += u64::from(!matched);
                }
            }
            None => {}
        }
    }

    fn json(&self) -> Json {
        obj! {
            "rendered" => self.rendered,
            "notRendered" => self.not_rendered,
            "comparedImages" => self.images,
            "belowSsimTarget" => self.below_target,
            "checkedLocales" => self.locales,
            "mismatchedLocales" => self.mismatched_locales,
        }
    }
}

/// A sum with gaps. Without any gap filled, zero is not evidence of absence.
#[derive(Default)]
struct Faults {
    found: u64,
    unknown: u64,
}

impl Faults {
    fn add(&mut self, count: &Json) {
        match count.count() {
            Some(count) => self.found += count,
            None => self.unknown += 1,
        }
    }

    fn check(&self) -> Check {
        let known = self.unknown == 0 || self.found > 0;
        limit(known.then_some(self.found as f64), 0.0, Rule::AtMost)
    }
}

#[derive(Default)]
struct Tally<'a> {
    rows: HashMap<String, &'a Json>,
    measured: HashMap<String, &'a Json>,
    used: HashSet<String>,
    causes: Vec<(String, u64)>,
    scripts: Vec<(String, u64)>,
    times: Vec<(String, u64)>,
    rectangles: Vec<(String, u64)>,
    mutations: Vec<(String, u64)>,
    impact: BTreeMap<String, Impact>,
    cases: Vec<Json>,
    observed: Observed,
    discovery: Votes,
    render: Votes,
    visual: Votes,
    localization: Votes,
    languages: BTreeMap<String, Votes>,
    dynamics: [Votes; 3],
    executed: u64,
    unknown: u64,
    with_diagnostics: u64,
    critical: Faults,
    unsafe_claims: Faults,
    geometry: u64,
    near: u64,
    missing_geometry: u64,
}

/// One planned screen and what the project's own report says about it.
struct Screen<'a> {
    app: &'a Json,
    project: &'a Json,
    screen: &'a Json,
    id: String,
    language: String,
    source: Option<&'a Json>,
    bound: bool,
    matches: Vec<&'a Json>,
}

impl Screen<'_> {
    fn found(&self) -> bool {
        matches!(self.matches[..], [entry] if named(&entry["screen"]) && named(&entry["component"]))
    }

    fn mismatched(&self, row: &Json) -> bool {
        row["build"] != self.project["build"]
            || self.matches.first().is_none_or(|entry| {
                row["screen"] != entry["screen"] || row["component"] != entry["component"]
            })
    }
}

/// Why a fresh, bound execution is still not a clean screen.
fn diagnostics(row: &Json, problems: &mut BTreeSet<String>) -> Option<&'static str> {
    let mut add = |found: bool, reason: &str| {
        if found {
            problems.insert(reason.into());
        }
    };
    add(
        !row["expectationMatch"].is("matched") || !checks_screen(row),
        "missing-screen-proof",
    );
    add(
        !row["localeMatch"].is("matched")
            || !row["stateMatch"].is("matched")
            || !row["content"].is("observed"),
        "unverified-content",
    );
    add(row["blockers"].arr().is_none(), "missing-diagnostics");
    for reason in row["blockers"].items() {
        add(true, &text(reason));
    }
    if let Some(problem) = stylesheet_problem(&row["unknownSheetCount"]) {
        add(true, problem);
    }
    match row["mockedResources"].bool() {
        Some(false) => {}
        Some(true) => add(true, "mocked-resource"),
        None => add(true, "resource-evidence-missing"),
    }
    let group = time_limit(row);
    add(group == Some("missing"), "time-evidence-missing");
    add(
        row["truncatedStates"].bool() == Some(true),
        "truncated-states",
    );
    group
}

impl Tally<'_> {
    fn case(
        &mut self,
        screen: &Screen,
        state: &str,
        (width, height): (u64, u64),
        planned: &mut HashSet<String>,
        totals: &mut ProjectTotals,
    ) -> Result {
        let labels = obj! {
            "app" => screen.app,
            "route" => &screen.screen["route"],
            "locale" => &screen.screen["locale"],
            "state" => state,
            "width" => width,
            "height" => height,
        };
        let key = identity(&labels);
        let row = self.rows.get(&key).copied().unwrap_or(&Json::Undef);
        require(planned.insert(key.clone()), "Duplicate planned case")?;
        let mut problems = BTreeSet::new();
        let mut detail = None;
        let found = screen.found();
        let mut problem = |reason: &str| {
            problems.insert(reason.to_owned());
        };
        if !screen.bound {
            problem(if screen.source.is_some() {
                "unbound-project"
            } else {
                "missing-project"
            });
        } else if !found {
            problem(if screen.matches.is_empty() {
                "missing-screen"
            } else {
                "ambiguous-screen"
            });
        } else if row.is_undef() || row["execution"].is("untested") {
            problem("untested");
        } else if screen.mismatched(row) {
            problem("mismatched-case");
        } else if !row["execution"].is("executed") {
            problem(&text(row["reason"].or(&row["execution"])));
            if row["execution"].is("blocked") {
                detail = known_cause(&row["executionCause"]);
                group_mutations(&mut self.mutations, row);
                group_rectangles(&mut self.rectangles, row);
                if row["reason"].is("execution-input-missing") {
                    group_scripts(&mut self.scripts, detail, &row["scriptBlockers"]);
                }
            }
        } else if !intact(row) {
            problem(if row["reused"].truthy() {
                "reused"
            } else {
                "unbound-case"
            });
        }
        let eligible = !row.is_undef() && problems.is_empty();
        let missing = !screen.bound
            || (found
                && (row.is_undef()
                    || row["execution"].is("untested")
                    || problems.contains("mismatched-case")
                    || (row["execution"].is("executed") && !eligible)));
        self.unknown += u64::from(missing);
        let mut observation = &Json::Undef;
        if eligible {
            self.executed += 1;
            if let Some(group) = diagnostics(row, &mut problems) {
                bump(&mut self.times, group);
            }
            self.with_diagnostics += u64::from(!problems.is_empty());
            let evidence = text(&row["evidenceKey"]);
            observation = self
                .measured
                .get(&evidence)
                .copied()
                .unwrap_or(&Json::Undef);
            require(self.used.insert(evidence), "Duplicate replay evidence")?;
        }
        let clean = eligible && problems.is_empty();
        proof::check(observation)?;
        totals.planned += 1;
        totals.clean += u64::from(clean);
        *(if eligible {
            &mut totals.executed
        } else if missing {
            &mut totals.unmeasured
        } else {
            &mut totals.blocked
        }) += 1;
        self.observed.add(observation);
        // A replay diagnostic is not evidence of a missing pixel. Keep uncertain cases
        // unmeasured unless an independent check failed.
        let rendered = observation["rendered"].bool();
        let failed = (!missing && !eligible) || rendered == Some(false);
        let shown = rendered == Some(true);
        let vote = |value: Option<bool>| if failed { Some(false) } else { value };
        self.render
            .record(&screen.id, vote((shown && clean).then_some(true)));
        let ssim = quantity(&observation["ssim"]).filter(|ssim| shown && *ssim <= 1.0);
        self.visual
            .record(&screen.id, vote(ssim.map(|ssim| ssim >= 0.95)));
        let locale = observation["localeMatched"].bool();
        let locale = if locale == Some(false) || (eligible && row["localeMatch"].is("mismatch")) {
            Some(false)
        } else {
            (shown && clean && locale == Some(true)).then_some(true)
        };
        self.localization.record(&screen.id, vote(locale));
        self.languages
            .entry(screen.language.clone())
            .or_default()
            .record(&screen.id, vote(locale));
        self.critical.add(&observation["criticalMissing"]);
        self.unsafe_claims.add(&observation["falseVerified"]);
        self.probe(screen, observation, failed, shown)?;
        for (name, votes) in INTERACTIONS.into_iter().zip(&mut self.dynamics) {
            match screen.screen["dynamic"].arr() {
                None => votes.record(&key, None),
                Some(scope) if scope.iter().any(|scoped| scoped.is(name)) => {
                    let value = match observation["dynamic"][name].bool() {
                        Some(true) => (clean && shown).then_some(true),
                        other => other,
                    };
                    votes.record(&key, vote(value));
                }
                Some(_) => {}
            }
        }
        self.diagnose(screen, detail, &problems);
        let mut case = labels;
        case.extend(obj! {
            "probes" => &screen.screen["probes"],
            "dynamic" => &screen.screen["dynamic"],
            "problems" => sorted(problems),
            "evidenceKey" => if eligible { row["evidenceKey"].clone() } else { Json::Null },
        });
        self.cases.push(case);
        Ok(())
    }

    /// The inventory fixes the denominator before measurements exist. A measured missing
    /// element is a failure. An absent measurement is unknown.
    fn probe(&mut self, screen: &Screen, observation: &Json, failed: bool, shown: bool) -> Result {
        let Some(probes) = screen.screen["probes"].arr() else {
            self.geometry += 1;
            self.missing_geometry += 1;
            return Ok(());
        };
        let errors = observation["geometryErrorsPx"].arr();
        if errors.is_some() || observation.has("probes") {
            require(
                errors.is_some_and(|errors| errors.len() == probes.len())
                    && observation["probes"] == screen.screen["probes"],
                "Geometry probes differ from the inventory",
            )?;
        }
        self.geometry += probes.len() as u64;
        if failed {
            return Ok(());
        }
        match errors {
            None => self.missing_geometry += probes.len() as u64,
            Some(errors) => {
                let close = |error: &&Json| error.num().is_some_and(|error| error <= 4.0);
                let close = errors.iter().filter(close).count() as u64;
                *(if shown {
                    &mut self.near
                } else {
                    &mut self.missing_geometry
                }) += close;
            }
        }
        Ok(())
    }

    /// Keep the original case totals. Only refine the diagnosis for a bound blocked
    /// replay, never for a stale row or an unrecognized payload.
    fn diagnose(&mut self, screen: &Screen, detail: Option<&str>, problems: &BTreeSet<String>) {
        for reason in problems {
            bump(&mut self.causes, reason);
            let label =
                detail.map_or_else(|| reason.clone(), |detail| format!("execution:{detail}"));
            let group = self.impact.entry(label).or_default();
            group.apps.insert(text(screen.app));
            group.screens.insert(screen.id.clone());
            group.cases += 1;
        }
    }

    fn project(&mut self, plan: &Json, project: &Json, source: Option<&Json>) -> Result<Json> {
        require(
            valid_project(project),
            "Expected project repository, revision, build, model hash and expected screens",
        )?;
        let bound = source.is_some_and(|source| {
            input_differences(&plan["binaryHash"], project, source).is_empty()
        });
        let inventory = source
            .filter(|_| bound)
            .map(|source| source["inventory"].items());
        let mut totals = ProjectTotals::default();
        let mut planned = HashSet::new();
        let mut mapped: HashMap<String, String> = HashMap::new();
        for item in project["screens"].items() {
            valid_screen(item)?;
            let route = &item["route"];
            let screen = Screen {
                app: &project["app"],
                project,
                screen: item,
                id: Json::Arr(vec![project["app"].clone(), item["id"].clone()]).text(),
                language: locale::required(item["locale"].str().unwrap_or_default())?,
                source,
                bound,
                matches: inventory
                    .unwrap_or_default()
                    .iter()
                    .filter(|entry| entry["route"] == *route)
                    .collect(),
            };
            let found = screen.found();
            self.discovery.record(&screen.id, bound.then_some(found));
            if found {
                let name = text(&screen.matches[0]["screen"]);
                let owner = mapped.entry(name).or_insert_with(|| screen.id.clone());
                require(
                    *owner == screen.id,
                    "Mapped screen counted as multiple screens",
                )?;
            }
            let times = &item["times"];
            let seconds: Option<Vec<u64>> = times.items().iter().map(Json::count).collect();
            require(
                times.is_none() || times.arr().is_some(),
                "Invalid time states",
            )?;
            let seconds = seconds.ok_or("Invalid time states")?;
            let states = std::iter::once("combined".to_owned())
                .chain(seconds.iter().map(|time| format!("time:{time}")));
            for state in states {
                for size in SIZES {
                    self.case(&screen, &state, size, &mut planned, &mut totals)?;
                }
            }
        }
        Ok(obj! {
            "app" => &project["app"],
            "planned" => totals.planned,
            "executed" => totals.executed,
            "clean" => totals.clean,
            "blocked" => totals.blocked,
            "unmeasured" => totals.unmeasured,
        })
    }

    fn checks(&self, projects: usize, benchmark: &Json) -> Result<Checks> {
        let mut checks: Checks = vec![
            (
                "projects",
                limit(Some(projects as f64), 30.0, Rule::AtLeast),
            ),
            ("discovery", self.discovery.score(0.99)),
            ("rendering", self.render.score(0.99)),
            (
                "geometry",
                ratio(self.near, self.geometry, self.missing_geometry, 0.98),
            ),
            ("visual", self.visual.score(0.95)),
            ("localization", self.localization.score(0.99)),
        ];
        let languages: Vec<Status> = self
            .languages
            .values()
            .map(|votes| votes.score(0.99).status)
            .collect();
        let count = |found: &dyn Fn(&Status) -> bool| languages.iter().filter(|s| found(s)).count();
        let verified = count(&|status| *status == Status::Pass);
        let mut locales = limit(Some(verified as f64), 2.0, Rule::AtLeast);
        if verified < 2 && count(&|status| *status != Status::Fail) >= 2 {
            locales.status = Status::Unmeasured;
        }
        checks.push(("locales", locales));
        checks.push(("criticalMissing", self.critical.check()));
        checks.push(("falseVerified", self.unsafe_claims.check()));
        for (name, votes) in INTERACTIONS.into_iter().zip(&self.dynamics) {
            checks.push((name, votes.score(1.0)));
        }
        stress(&mut checks, benchmark)?;
        Ok(checks)
    }

    fn impact(&self) -> Vec<Json> {
        let mut impact: Vec<_> = self.impact.iter().collect();
        impact.sort_by(|(a, x), (b, y)| {
            (y.apps.len().cmp(&x.apps.len()))
                .then(y.screens.len().cmp(&x.screens.len()))
                .then(y.cases.cmp(&x.cases))
                .then_with(|| order(a, b))
        });
        impact
            .into_iter()
            .map(|(reason, group)| {
                obj! {
                    "reason" => reason.as_str(),
                    "apps" => sorted(group.apps.iter().cloned()),
                    "screens" => group.screens.len(),
                    "cases" => group.cases,
                }
            })
            .collect()
    }
}

/// Saved projects by application, and rows by case identity.
type Recorded<'a> = (HashMap<String, Json>, HashMap<String, &'a Json>);

/// Each project's own report, and every recorded case.
fn recorded(reports: &[Json]) -> Result<Recorded<'_>> {
    let mut sources = HashMap::new();
    let mut rows = Vec::new();
    for report in reports {
        require(
            report["version"].num() == Some(1.0)
                && report["projects"].arr().is_some()
                && report["rows"].arr().is_some(),
            "Expected viewer coverage v1",
        )?;
        let mut included = HashSet::new();
        for project in report["projects"].items() {
            let mut source = project.clone();
            source.set("binaryHash", &report["binaryHash"]);
            let app = text(&project["app"]);
            require(
                sources.insert(app.clone(), source).is_none(),
                "Duplicate project report",
            )?;
            included.insert(app);
        }
        for row in report["rows"].items() {
            require(
                included.contains(&text(&row["app"])),
                "Case outside its project report",
            )?;
            rows.push(row);
        }
    }
    Ok((sources, unique(rows, identity, "replay case")?))
}

pub fn evaluate(plan: &Json, reports: &[Json], proof: Option<&Json>) -> Result<Json> {
    let projects = plan["projects"].items();
    require(
        plan["version"].num() == Some(1.0)
            && is_digest(&plan["binaryHash"])
            && !projects.is_empty(),
        "Expected a pinned viewer inventory v1",
    )?;
    unique(projects, |project| text(&project["app"]), "application")?;
    let repository = |project: &Json| text(&project["repository"]).to_lowercase();
    unique(projects, repository, "repository")?;
    unique(projects, |project| text(&project["build"]), "build")?;
    let (sources, rows) = recorded(reports)?;
    let hashes: Vec<Json> = reports
        .iter()
        .map(|report| hash(report.text()).into())
        .collect();
    let campaign = hash(Json::Arr(vec![plan.clone(), hashes.into()]).text());
    let none = Json::Undef;
    let evidence = proof.unwrap_or(&none);
    if proof.is_some() {
        require(
            evidence["version"].num() == Some(1.0)
                && evidence["campaign"].is(&campaign)
                && evidence["cases"].arr().is_some(),
            "Evidence does not match this campaign",
        )?;
    }
    if evidence.has("workload") {
        require(
            evidence["workload"]["binaryHash"] == plan["binaryHash"]
                && !evidence["benchmark"].is_none(),
            "Workload does not match the campaign binary and benchmark",
        )?;
    }
    let measured = unique(
        evidence["cases"].items(),
        |row| text(&row["evidenceKey"]),
        "measurement",
    )?;
    let mut tally = Tally {
        rows,
        measured,
        ..Tally::default()
    };
    let mut by_project = Vec::new();
    for project in projects {
        by_project.push(tally.project(plan, project, sources.get(&text(&project["app"])))?);
    }
    require(
        tally.measured.keys().all(|id| tally.used.contains(id)),
        "Unbound measurement",
    )?;
    let idle = obj! {};
    let benchmark = evidence["benchmark"].or(&idle);
    let checks = tally.checks(projects.len(), benchmark)?;
    let having = |status: Status| -> Vec<Json> {
        checks
            .iter()
            .filter(|(_, check)| check.status == status)
            .map(|(name, _)| Json::from(*name))
            .collect()
    };
    let (failed, unmeasured) = (having(Status::Fail), having(Status::Unmeasured));
    let ready = failed.is_empty() && unmeasured.is_empty() && tally.unknown == 0;
    let mut listed = obj! {};
    for (name, check) in &checks {
        listed.set(*name, check.json());
    }
    let planned = tally.cases.len() as u64;
    Ok(obj! {
        "version" => 1.0,
        "campaign" => campaign,
        "ready" => ready,
        "failed" => failed,
        "unmeasured" => unmeasured,
        "checks" => listed,
        "observations" => tally.observed.json(),
        "replay" => obj! {
            "byProject" => by_project,
            "screens" => tally.discovery.len(),
            "scriptGroups" => counts(&tally.scripts),
            "mutationGroups" => counts(&tally.mutations),
            "timeGroups" => counts(&tally.times),
            "rectangleGroups" => counts(&tally.rectangles),
            "impact" => tally.impact(),
            "planned" => planned,
            "executed" => tally.executed,
            "withDiagnostics" => tally.with_diagnostics,
            "unmeasured" => tally.unknown,
            "failed" => planned - tally.executed - tally.unknown,
            "causes" => counts(&tally.causes),
        },
        "cases" => tally.cases,
    })
}

/// Use the scorer's inventory validation and exact case expansion without opening
/// reports. Never issue a campaign digest or decision for a plan.
pub fn preflight(plan: &Json) -> Result<Json> {
    let result = evaluate(plan, &[], None)?;
    let checks = &result["checks"];
    let cases = result["cases"].items();
    let mut languages = BTreeSet::new();
    let mut missing = Vec::new();
    for project in plan["projects"].items() {
        for screen in project["screens"].items() {
            languages.insert(locale::required(
                screen["locale"].str().unwrap_or_default(),
            )?);
            let (probes, dynamic) = (screen["probes"].truthy(), screen["dynamic"].truthy());
            if !probes || !dynamic {
                missing.push(obj! {
                    "app" => &project["app"],
                    "id" => &screen["id"],
                    "route" => &screen["route"],
                    "locale" => &screen["locale"],
                    "missingProbes" => !probes,
                    "missingDynamic" => !dynamic,
                });
            }
        }
    }
    let without = |field: &str| cases.iter().filter(|case| !case[field].truthy()).count();
    let (no_probes, no_dynamic) = (without("probes"), without("dynamic"));
    let mut applicable = obj! {};
    let mut unused = Vec::new();
    for name in INTERACTIONS {
        let scoped = |case: &&Json| case["dynamic"].items().iter().any(|scope| scope.is(name));
        let count = cases.iter().filter(scoped).count();
        applicable.set(name, count);
        if count == 0 {
            unused.push(name);
        }
    }
    let least = checks["locales"]["target"].num().unwrap_or_default();
    let mut gaps = Vec::new();
    for (gap, name) in [
        (!checks["projects"]["status"].is("pass"), "projects"),
        ((languages.len() as f64) < least, "languages"),
        (no_probes > 0, "probes"),
        (no_dynamic > 0, "dynamic"),
    ] {
        if gap {
            gaps.push(name);
        }
    }
    gaps.extend(unused);
    Ok(obj! {
        "version" => 1.0,
        "scopeComplete" => gaps.is_empty(),
        "gaps" => gaps,
        "projects" => plan["projects"].items().len(),
        "minimumProjects" => &checks["projects"]["target"],
        "screens" => &result["replay"]["screens"],
        "languages" => sorted(languages),
        "minimumLanguages" => &checks["locales"]["target"],
        "plannedCases" => cases.len(),
        "casesWithoutProbes" => no_probes,
        "casesWithoutDynamicScope" => no_dynamic,
        "applicableCases" => applicable,
        "missing" => missing,
    })
}

/// Inspect local artifacts only. Never treat this as actual execution or consume a prior
/// report. Unknown screens remain in the independent plan.
pub fn compare_inputs(plan: &Json, inventories: &[Json]) -> Result<Json> {
    let mut actual: Vec<Json> = Vec::new();
    for inventory in inventories {
        for project in inventory["projects"].items() {
            let mut project = project.clone();
            project.set("binaryHash", &inventory["binaryHash"]);
            actual.push(project);
        }
    }
    let sources = unique(&actual, |project| text(&project["app"]), "application")?;
    let recorded = inventories
        .iter()
        .flat_map(|inventory| inventory["rows"].items());
    let rows = unique(recorded, identity, "planned input")?;
    let expected = plan["projects"].items();
    let mut mismatches = Vec::new();
    let mut mismatch = |app: &Json, fields: Vec<&'static str>| {
        if !fields.is_empty() {
            mismatches.push(obj! { "app" => app, "fields" => fields });
        }
    };
    for project in expected {
        let fields = match sources.get(&text(&project["app"])) {
            Some(source) => input_differences(&plan["binaryHash"], project, source),
            None => vec!["missingProject"],
        };
        mismatch(&project["app"], fields);
    }
    for project in &actual {
        if !expected.iter().any(|known| known["app"] == project["app"]) {
            mismatch(&project["app"], vec!["unexpectedProject"]);
        }
    }
    let planned = evaluate(plan, &[], None)?;
    let missing: Vec<Json> = planned["cases"]
        .items()
        .iter()
        .filter(|case| !rows.contains_key(&identity(case)))
        .map(|case| {
            let mut row = obj! {};
            for field in ["app", "route", "locale", "state", "width", "height"] {
                row.set(field, &case[field]);
            }
            row
        })
        .collect();
    Ok(obj! {
        "inputsMatch" => mismatches.is_empty() && missing.is_empty(),
        "mismatches" => mismatches,
        "missingCases" => missing,
    })
}

/// Limit execution to independently planned cases. Retain every discovered screen and
/// dependency for route, link and build checks. A blocked case is still a row and never
/// gets replaced by a runnable neighbour.
pub fn collect_planned(
    plan: &Json,
    specs: &[PathBuf],
    options: Options,
    execute: Execute,
) -> Result<Json> {
    let planned = evaluate(plan, &[], None)?;
    let selected: HashSet<String> = planned["cases"].items().iter().map(identity).collect();
    let matching = |inventories: &[Json]| -> Result {
        let check = compare_inputs(plan, inventories)?;
        require(
            check["inputsMatch"].truthy(),
            "Coverage does not match inventory. Run --preflight for mismatches.",
        )
    };
    let run = |spec: &Path, options: Options| collect(spec, options, execute);
    let inputs: Result<Vec<Json>> = specs
        .iter()
        .map(|spec| {
            let plan_only = true;
            run(
                spec,
                Options {
                    plan_only,
                    ..options
                },
            )
        })
        .collect();
    matching(&inputs?)?;
    let only = |row: &Json| selected.contains(&identity(row));
    let (mut projects, mut rows) = (Vec::new(), Vec::new());
    for spec in specs {
        let report = run(
            spec,
            Options {
                selected: Some(&only),
                ..options
            },
        )?;
        require(
            report["binaryHash"] == plan["binaryHash"],
            "Viewer binary changed after preflight",
        )?;
        projects.extend_from_slice(report["projects"].items());
        rows.extend_from_slice(report["rows"].items());
    }
    let summary = summarize(&rows, &projects);
    let mut report = obj! {
        "version" => 1.0,
        "binaryHash" => &plan["binaryHash"],
        "projects" => projects,
        "rows" => rows,
    };
    matching(std::slice::from_ref(&report))?;
    report.set("summary", summary);
    Ok(report)
}
