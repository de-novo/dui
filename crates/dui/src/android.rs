use crate::{
    Reply, analysis, failure,
    ports::{Renderer, TypeOracle},
    surface::{NoopOracle, SurfaceAdapter},
};
use dui_core::{
    android::{
        AndroidManifestActivity, android_activity_matches, android_activity_route,
        parse_adb_devices, parse_android_manifest, parse_gradle_android_package,
        parse_uiautomator_xml, select_online_device,
    },
    surface::{
        SURFACE_ANDROID_MOBILE, SupportTier, SurfaceCapabilities, SurfaceDescriptor, SurfaceKind,
        UnrenderableReason,
    },
};
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const MAX_ANDROID_CACHE_FILES: usize = 500;
const ANDROID_MISSING_RUNTIME_NOTE: &str = "Runtime Android UI hierarchy and screenshots were not captured because no device or emulator was run; pass `--capture` with an attached device or emulator for pixel verification.";

pub(crate) struct AndroidDiscovery {
    pub package: Option<String>,
    pub manifests: Vec<String>,
    pub activities: Vec<AndroidManifestActivity>,
    pub limitations: Vec<String>,
}

pub(crate) fn find_android_manifests(root: &Path) -> Vec<PathBuf> {
    let Ok(canonical_root) = root.canonicalize() else {
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    let mut manifests = Vec::new();
    let mut push_if_valid = |candidate: PathBuf| {
        if let Ok(canonical) = candidate.canonicalize()
            && canonical.starts_with(&canonical_root)
            && canonical.is_file()
            && seen.insert(canonical.clone())
        {
            manifests.push(canonical);
        }
    };
    push_if_valid(canonical_root.join("src/main/AndroidManifest.xml"));
    push_if_valid(canonical_root.join("AndroidManifest.xml"));
    if let Ok(entries) = fs::read_dir(&canonical_root) {
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for child in children {
            let name = child.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.')
                || matches!(
                    name,
                    "node_modules" | "target" | "build" | ".gradle" | "fixtures" | "test" | "tests"
                )
                || child.is_symlink()
                || !child.is_dir()
            {
                continue;
            }
            push_if_valid(child.join("src/main/AndroidManifest.xml"));
        }
    }
    manifests.sort();
    manifests
}

pub(crate) fn has_android_manifest(root: &Path) -> bool {
    !find_android_manifests(root).is_empty()
}

fn gradle_package_for_manifest(project_root: &Path, manifest_path: &Path) -> Option<String> {
    let parent = manifest_path.parent()?;
    let module_dir = if parent.file_name().and_then(|n| n.to_str()) == Some("main")
        && parent
            .parent()
            .and_then(Path::file_name)
            .and_then(|n| n.to_str())
            == Some("src")
    {
        parent
            .parent()
            .and_then(Path::parent)
            .unwrap_or(project_root)
    } else {
        parent
    };
    let mut dirs = vec![module_dir.to_path_buf()];
    if module_dir != project_root {
        dirs.push(project_root.to_path_buf());
    }
    for dir in dirs {
        for name in ["build.gradle.kts", "build.gradle"] {
            let file = dir.join(name);
            if let Ok(contents) = fs::read_to_string(&file)
                && let Some(pkg) = parse_gradle_android_package(&contents)
            {
                return Some(pkg);
            }
        }
    }
    None
}

fn resolve_scan_root(project: &Path, spec: &Value) -> Option<(PathBuf, PathBuf)> {
    let canonical_project = project.canonicalize().ok()?;
    let scan_root = match spec["appRoot"].as_str() {
        Some(rel) => canonical_project.join(rel).canonicalize().ok()?,
        None => canonical_project.clone(),
    };
    if !scan_root.starts_with(&canonical_project) || !scan_root.is_dir() {
        return None;
    }
    Some((canonical_project, scan_root))
}

pub(crate) fn discover_manifest_activities(project: &Path, spec: &Value) -> AndroidDiscovery {
    let spec_package = spec["package"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            spec["activity"]
                .as_str()
                .and_then(|a| a.split_once('/'))
                .map(|(pkg, _)| pkg.trim().to_owned())
                .filter(|s| !s.is_empty())
        });
    let Some((canonical_project, scan_root)) = resolve_scan_root(project, spec) else {
        return AndroidDiscovery {
            package: spec_package,
            manifests: Vec::new(),
            activities: Vec::new(),
            limitations: Vec::new(),
        };
    };

    let manifest_files = find_android_manifests(&scan_root);
    let mut resolved_package = spec_package.clone();
    let mut manifests = Vec::new();
    let mut activities = Vec::new();
    let mut limitations = Vec::new();
    let mut seen_activities = BTreeSet::new();

    for manifest_file in manifest_files {
        let rel = manifest_file
            .strip_prefix(&canonical_project)
            .ok()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_else(|| "AndroidManifest.xml".to_owned());
        manifests.push(rel.clone());
        let Ok(xml) = fs::read_to_string(&manifest_file) else {
            limitations.push(format!("{rel}: unable to read AndroidManifest.xml"));
            continue;
        };
        let fallback_pkg = spec_package
            .clone()
            .or_else(|| gradle_package_for_manifest(&canonical_project, &manifest_file));
        let parsed = parse_android_manifest(&xml, &rel, fallback_pkg.as_deref());
        if resolved_package.is_none() {
            resolved_package = parsed.package.clone();
        }
        for activity in parsed.activities {
            let dedup_key = (
                activity.component.clone(),
                activity.class_name.clone(),
                activity.name.clone(),
            );
            if seen_activities.insert(dedup_key) {
                activities.push(activity);
            }
        }
        limitations.extend(parsed.limitations);
    }

    AndroidDiscovery {
        package: resolved_package,
        manifests,
        activities,
        limitations,
    }
}

fn activity_source_value(activity: &AndroidManifestActivity) -> Value {
    let mut value = json!({
        "kind": "android-activity",
        "file": activity.source,
        "line": activity.line,
        "name": activity.name,
    });
    if let Some(component) = &activity.component {
        value["activity"] = json!(component);
    }
    if let Some(class_name) = &activity.class_name {
        value["className"] = json!(class_name);
    }
    if let Some(exported) = activity.exported {
        value["exported"] = json!(exported);
    }
    if activity.launcher {
        value["launcher"] = json!(true);
    }
    value
}

fn configured<'a>(spec: &'a Value, field: &str) -> Option<&'a str> {
    spec[field].as_str().filter(|text| !text.is_empty())
}

/// A capture plan that names a screen for each activity the manifests declare.
struct AndroidPlan<'a> {
    spec: Value,
    discovery: &'a AndroidDiscovery,
    /// Where each path comes from.
    sources: serde_json::Map<String, Value>,
    /// The activities that have a path.
    planned: BTreeSet<usize>,
    limitations: Vec<String>,
}

impl AndroidPlan<'_> {
    fn activity_named(&self, name: &str) -> Option<usize> {
        self.discovery
            .activities
            .iter()
            .position(|activity| android_activity_matches(activity, name))
    }

    fn plan_activity(&mut self, path: String, index: usize) {
        self.planned.insert(index);
        self.sources.insert(
            path,
            activity_source_value(&self.discovery.activities[index]),
        );
    }

    /// The configured path shows the configured activity, or the only one there is.
    fn plan_configured_path(&mut self, path: String) {
        let Some(name) = configured(&self.spec, "activity").map(str::to_owned) else {
            if configured(&self.spec, "deepLink").is_none() && self.discovery.activities.len() == 1
            {
                self.plan_activity(path, 0);
            } else {
                self.sources.insert(path, json!({ "kind": "entry" }));
            }
            return;
        };
        if let Some(index) = self.activity_named(&name) {
            self.plan_activity(path, index);
            return;
        }
        self.sources
            .insert(path, json!({ "kind": "entry", "activity": name }));
        if !self.discovery.manifests.is_empty() {
            self.limitations.push(format!(
                "Configured activity `{name}` was not found in discovered AndroidManifest.xml files."
            ));
        }
    }

    /// Without a configured path the first screen is the configured or the launcher activity.
    fn choose_path(&mut self) {
        let activities = &self.discovery.activities;
        let primary = configured(&self.spec, "activity")
            .and_then(|name| self.activity_named(name))
            .or_else(|| activities.iter().position(|activity| activity.launcher))
            .or_else(|| (!activities.is_empty()).then_some(0));
        let Some(index) = primary else {
            self.spec["path"] = json!("/");
            self.sources
                .insert("/".to_owned(), json!({ "kind": "entry" }));
            return;
        };
        let activity = &activities[index];
        let route = android_activity_route(activity, self.discovery.package.as_deref());
        self.spec["path"] = json!(route);
        if configured(&self.spec, "activity").is_none()
            && let Some(component) = &activity.component
        {
            self.spec["activity"] = json!(component);
        }
        self.plan_activity(route, index);
    }

    fn scenario_paths(&self) -> Vec<(String, Option<usize>)> {
        self.spec["scenarios"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|scenario| {
                let activity =
                    configured(scenario, "activity").and_then(|name| self.activity_named(name));
                Some((scenario["path"].as_str()?.to_owned(), activity))
            })
            .collect()
    }

    fn plan_scenarios(&mut self) {
        for (path, activity) in self.scenario_paths() {
            if let Some(index) = activity {
                self.plan_activity(path, index);
            } else {
                self.sources
                    .entry(path)
                    .or_insert_with(|| json!({ "kind": "entry" }));
            }
        }
    }

    /// Adds a scenario for each activity no configured path shows.
    fn add_undeclared_activities(&mut self) {
        let mut used: BTreeSet<String> = self
            .scenario_paths()
            .into_iter()
            .map(|(path, _)| path)
            .chain(self.spec["path"].as_str().map(str::to_owned))
            .collect();
        let mut added = Vec::new();
        for (index, activity) in self.discovery.activities.iter().enumerate() {
            if self.planned.contains(&index) {
                continue;
            }
            let base = android_activity_route(activity, self.discovery.package.as_deref());
            let route = std::iter::once(base.clone())
                .chain((2usize..).map(|suffix| format!("{base}-{suffix}")))
                .find(|route| !used.contains(route))
                .unwrap_or(base);
            used.insert(route.clone());
            let mut scenario = json!({ "path": route });
            if let Some(component) = &activity.component {
                scenario["activity"] = json!(component);
            }
            added.push(scenario);
            self.plan_activity(route, index);
        }
        if added.is_empty() {
            return;
        }
        match self.spec["scenarios"].as_array_mut() {
            Some(existing) => existing.extend(added),
            None => self.spec["scenarios"] = json!(added),
        }
    }

    fn finish(mut self, plan_only: bool) -> Value {
        if self.discovery.manifests.is_empty() {
            self.limitations.push(
                "No AndroidManifest.xml found under the project root; planned from explicit dui.json configuration only."
                    .to_owned(),
            );
        } else if self.discovery.activities.is_empty() {
            self.limitations.push(
                "No statically provable <activity> declaration found in AndroidManifest.xml."
                    .to_owned(),
            );
        }
        if plan_only {
            self.limitations
                .push(ANDROID_MISSING_RUNTIME_NOTE.to_owned());
        }
        self.spec["screenDiscovery"] = json!({
            "mode": "android-manifest",
            "kind": "android-manifest",
            "surface": SURFACE_ANDROID_MOBILE,
            "declared": self.discovery.activities.len(),
            "manifests": self.discovery.manifests,
            "sources": self.sources,
            "limitations": self.limitations,
        });
        self.spec
    }
}

fn prepare_android_spec(manifest: &Value, discovery: &AndroidDiscovery, plan_only: bool) -> Value {
    let mut spec = manifest.clone();
    if spec["package"].as_str().is_none()
        && let Some(package) = &discovery.package
    {
        spec["package"] = json!(package);
    }
    let path = configured(&spec, "path").map(str::to_owned);
    let mut plan = AndroidPlan {
        spec,
        discovery,
        sources: serde_json::Map::new(),
        planned: BTreeSet::new(),
        limitations: discovery.limitations.clone(),
    };
    let add_undeclared = plan_only || path.is_none();
    match path {
        Some(path) => plan.plan_configured_path(path),
        None => plan.choose_path(),
    }
    plan.plan_scenarios();
    if add_undeclared {
        plan.add_undeclared_activities();
    }
    plan.finish(plan_only)
}

fn enrich_android_outputs(
    out: &Path,
    report: &mut Value,
    discovery: &AndroidDiscovery,
) -> Result<(), (u8, Value)> {
    report["surface"] = json!(SURFACE_ANDROID_MOBILE);
    report["androidActivities"] = json!(discovery.activities);
    if let Some(pkg) = &discovery.package {
        report["androidPackage"] = json!(pkg);
    }
    let graph_path = out.join("graph.json");
    if let Ok(bytes) = fs::read(&graph_path)
        && let Ok(mut graph) = serde_json::from_slice::<Value>(&bytes)
    {
        if let Some(screen_discovery) = report.get("screenDiscovery") {
            graph["screenDiscovery"] = screen_discovery.clone();
        }
        if let Some(nodes) = graph["nodes"].as_array_mut() {
            for node in nodes {
                if node["kind"] != "screen" {
                    continue;
                }
                let Some(path) = node["label"].as_str() else {
                    continue;
                };
                let Some(source) = report["screenDiscovery"]["sources"].get(path) else {
                    continue;
                };
                if source["kind"] != "android-activity" {
                    continue;
                }
                node["name"] = source
                    .get("activity")
                    .cloned()
                    .unwrap_or_else(|| source["name"].clone());
                node["location"] = json!({
                    "file": source["file"],
                    "line": source["line"],
                });
            }
        }
        analysis::store(&graph_path, &graph)?;
    }
    analysis::store(&out.join("report.json"), report)?;
    Ok(())
}

fn adb_executable() -> Option<PathBuf> {
    if let Some(explicit) = std::env::var_os("DUI_ADB") {
        let path = PathBuf::from(explicit);
        return path.is_file().then_some(path);
    }
    for env_key in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Some(sdk) = std::env::var_os(env_key) {
            let candidate = PathBuf::from(sdk).join("platform-tools").join("adb");
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let mac_sdk = PathBuf::from(&home).join("Library/Android/sdk/platform-tools/adb");
        if mac_sdk.is_file() {
            return Some(mac_sdk);
        }
        let linux_sdk = PathBuf::from(home).join("Android/Sdk/platform-tools/adb");
        if linux_sdk.is_file() {
            return Some(linux_sdk);
        }
    }
    Command::new("adb")
        .arg("version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| PathBuf::from("adb"))
}

fn find_online_android_device(
    adb: &Path,
    requested_serial: Option<&str>,
) -> Result<String, UnrenderableReason> {
    let output = Command::new(adb)
        .arg("devices")
        .output()
        .map_err(|e| UnrenderableReason::new("no-android-emulator", format!("adb failed: {e}")))?;
    if !output.status.success() {
        return Err(UnrenderableReason::new(
            "no-android-emulator",
            format!(
                "adb devices failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let devices = parse_adb_devices(&stdout);
    select_online_device(&devices, requested_serial)
        .map(|d| d.serial)
        .ok_or_else(|| {
            UnrenderableReason::new(
                "no-android-emulator",
                "no online Android emulator or adb device detected (start an AVD or connect via adb)",
            )
        })
}

fn collect_android_source_files(project: &Path) -> Vec<String> {
    let Ok(project_root) = project.canonicalize() else {
        return Vec::new();
    };
    let mut files = Vec::new();
    let mut stack = vec![project_root.clone()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut children: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        children.sort();
        for path in children {
            let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.')
                || matches!(name, "node_modules" | "target" | "build" | ".gradle")
            {
                continue;
            }
            if path.is_dir() {
                stack.push(path);
            } else if path.is_file()
                && let Ok(rel) = path.strip_prefix(&project_root)
            {
                files.push(rel.to_string_lossy().replace('\\', "/"));
                if files.len() >= MAX_ANDROID_CACHE_FILES {
                    files.sort();
                    return files;
                }
            }
        }
    }
    files.sort();
    files
}

struct AndroidOracle;

impl TypeOracle for AndroidOracle {
    fn facts(&self, project: &Path, spec: &Path) -> Reply {
        let mut facts = NoopOracle.facts(project, spec)?;
        let manifest: Value = fs::read(spec)
            .ok()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or(Value::Null);
        let discovery = discover_manifest_activities(project, &manifest);
        facts["host"] = json!("android");
        facts["sourceFiles"] = json!(collect_android_source_files(project));
        facts["androidActivities"] = json!(discovery.activities);
        if let Some(pkg) = discovery.package {
            facts["androidPackage"] = json!(pkg);
        }
        Ok(facts)
    }
}

struct AdbRenderer {
    adb: PathBuf,
    serial: String,
    resized: bool,
}

impl Drop for AdbRenderer {
    fn drop(&mut self) {
        if self.resized {
            let _ = Command::new(&self.adb)
                .args(["-s", &self.serial, "shell", "wm", "size", "reset"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

impl AdbRenderer {
    fn run_adb(&self, args: &[&str]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
        let output = Command::new(&self.adb)
            .arg("-s")
            .arg(&self.serial)
            .args(args)
            .output()?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("adb {:?} failed: {}", args, stderr.trim()).into());
        }
        Ok(output.stdout)
    }

    fn dump_hierarchy_xml(&self) -> Result<String, Box<dyn std::error::Error>> {
        if let Ok(raw) = self.run_adb(&["exec-out", "uiautomator", "dump", "/dev/tty"]) {
            let text = String::from_utf8_lossy(&raw).into_owned();
            if text.contains("<hierarchy") {
                return Ok(text);
            }
        }
        let remote = "/sdcard/dui-window-dump.xml";
        let _ = self.run_adb(&["shell", "uiautomator", "dump", remote])?;
        let raw = self.run_adb(&["exec-out", "cat", remote])?;
        let _ = self.run_adb(&["shell", "rm", "-f", remote]);
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }
}

impl Renderer for AdbRenderer {
    fn capture(
        &mut self,
        spec: &Value,
        _input: &Value,
        width: u32,
        image: &Path,
    ) -> Result<Value, Box<dyn std::error::Error>> {
        if spec["resizeDevice"] == true {
            let height = spec["height"]
                .as_u64()
                .filter(|h| *h > 0)
                .unwrap_or_else(|| u64::from(width) * 2) as u32;
            let size_arg = format!("{width}x{height}");
            self.run_adb(&["shell", "wm", "size", &size_arg])?;
            self.resized = true;
        }

        if let Some(deep_link) = spec["deepLink"].as_str().filter(|s| !s.is_empty()) {
            let mut args = vec![
                "shell",
                "am",
                "start",
                "-W",
                "-a",
                "android.intent.action.VIEW",
                "-d",
                deep_link,
            ];
            if let Some(pkg) = spec["package"].as_str().filter(|s| !s.is_empty()) {
                args.push(pkg);
            }
            self.run_adb(&args)?;
        } else if let Some(activity) = spec["activity"].as_str().filter(|s| !s.is_empty()) {
            self.run_adb(&["shell", "am", "start", "-W", "-n", activity])?;
        }

        if let Some(events) = spec["keyEvents"].as_array() {
            for ev in events.iter().filter_map(Value::as_str) {
                self.run_adb(&["shell", "input", "keyevent", ev])?;
            }
        }

        let settle_ms = spec["settleMs"].as_u64().unwrap_or(200);
        if settle_ms > 0 {
            thread::sleep(Duration::from_millis(settle_ms));
        }

        let png_bytes = self.run_adb(&["exec-out", "screencap", "-p"])?;
        if png_bytes.len() < 8 || &png_bytes[..8] != b"\x89PNG\r\n\x1a\n" {
            return Err("adb screencap did not return valid PNG data".into());
        }
        fs::write(image, &png_bytes)?;

        let xml = self.dump_hierarchy_xml().unwrap_or_default();
        let render_tree = parse_uiautomator_xml(&xml);
        let text: String = render_tree
            .iter()
            .filter(|n| !n.text.is_empty())
            .map(|n| n.text.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        let path = spec["path"].as_str().unwrap_or("/");
        Ok(json!({
            "ready": true,
            "settled": true,
            "path": path,
            "width": width,
            "slots": {},
            "hits": [],
            "links": [],
            "responses": {},
            "responseChecks": {},
            "assertions": [],
            "text": text,
            "renderTree": render_tree,
            "android": {
                "serial": self.serial,
                "package": spec["package"],
                "activity": spec["activity"],
                "deepLink": spec["deepLink"]
            }
        }))
    }
}

pub(crate) struct AndroidSurface;

impl SurfaceAdapter for AndroidSurface {
    fn descriptor(&self) -> SurfaceDescriptor {
        SurfaceDescriptor {
            id: SURFACE_ANDROID_MOBILE.into(),
            kind: SurfaceKind::Mobile,
            tier: SupportTier::Universal,
            host_kinds: vec!["android".into()],
            capabilities: SurfaceCapabilities {
                state_injection: false,
                live_edit: false,
                link_discovery: false,
                render_tree: true,
                box_model: false,
                pixel_capture: true,
            },
        }
    }

    fn oracle(&self) -> &dyn TypeOracle {
        &AndroidOracle
    }

    fn check_env(&self) -> Result<(), UnrenderableReason> {
        let Some(adb) = adb_executable() else {
            return Err(UnrenderableReason::new(
                "no-android-emulator",
                "adb executable not found (install Android SDK platform-tools or set DUI_ADB)",
            ));
        };
        find_online_android_device(&adb, None).map(|_| ())
    }

    fn run(&self, project: &Path, spec: &Path, out: &Path, force: bool) -> Reply {
        let manifest: Value =
            serde_json::from_slice(&fs::read(spec).map_err(|e| failure(2, &e.to_string()))?)
                .map_err(|e| failure(2, &e.to_string()))?;
        let plan_only = manifest["capture"] == false;
        let discovery = discover_manifest_activities(project, &manifest);
        let effective_spec = prepare_android_spec(&manifest, &discovery, plan_only);
        let temp_spec_dir = tempfile::tempdir().map_err(|e| failure(3, &e.to_string()))?;
        let effective_manifest = temp_spec_dir.path().join("dui.json");
        analysis::store(&effective_manifest, &effective_spec)?;

        if plan_only {
            let facts = analysis::analyze_with_oracle(self.oracle(), project, &effective_manifest)?;
            return match analysis::exercise_with_renderer(
                None,
                facts,
                &effective_manifest,
                Some(project),
                out,
                None,
                force,
            ) {
                Ok(mut report) => {
                    enrich_android_outputs(out, &mut report, &discovery)?;
                    Ok(report)
                }
                Err((5, mut report)) => {
                    enrich_android_outputs(out, &mut report, &discovery)?;
                    Err((5, report))
                }
                err => err,
            };
        }
        let Some(adb) = adb_executable() else {
            let reason = UnrenderableReason::new(
                "no-android-emulator",
                "adb executable not found (install Android SDK platform-tools or set DUI_ADB)",
            );
            let reply = crate::surface::unrenderable_reply(SURFACE_ANDROID_MOBILE, &reason);
            let _ = fs::create_dir_all(out);
            let _ = analysis::store(&out.join("report.json"), &reply);
            return Err((5, reply));
        };
        let requested_serial = manifest["serial"].as_str();
        let serial = match find_online_android_device(&adb, requested_serial) {
            Ok(s) => s,
            Err(reason) => {
                let reply = crate::surface::unrenderable_reply(SURFACE_ANDROID_MOBILE, &reason);
                let _ = fs::create_dir_all(out);
                let _ = analysis::store(&out.join("report.json"), &reply);
                return Err((5, reply));
            }
        };
        let facts = analysis::analyze_with_oracle(self.oracle(), project, &effective_manifest)?;
        let mut renderer = AdbRenderer {
            adb,
            serial: serial.clone(),
            resized: false,
        };
        let runtime_tag = Some(json!({"product": "android-adb", "serial": serial}));
        match analysis::exercise_with_renderer(
            Some(&mut renderer),
            facts,
            &effective_manifest,
            Some(project),
            out,
            runtime_tag,
            force,
        ) {
            Ok(mut report) => {
                enrich_android_outputs(out, &mut report, &discovery)?;
                Ok(report)
            }
            Err((5, mut report)) => {
                enrich_android_outputs(out, &mut report, &discovery)?;
                Err((5, report))
            }
            err => err,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_statically_provable_activities_for_both_android_fixtures() {
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let cases = [
            (
                "fixtures/android-compose",
                ".SettingsActivity",
                "sh.dui.fixture/.SettingsActivity",
                "sh.dui.fixture.SettingsActivity",
            ),
            (
                "fixtures/source-preview-native/android",
                ".HostActivity",
                "sh.dui.sourcepreview/.HostActivity",
                "sh.dui.sourcepreview.HostActivity",
            ),
        ];

        for (rel, expected_name, expected_component, expected_class) in cases {
            let project = repo.join(rel);
            let spec: Value = serde_json::from_slice(
                &fs::read(project.join("dui.json")).expect("read fixture dui.json"),
            )
            .expect("parse fixture dui.json");
            let discovery = discover_manifest_activities(&project, &spec);
            assert_eq!(discovery.manifests, vec!["src/main/AndroidManifest.xml"]);
            assert_eq!(discovery.activities.len(), 1, "{rel}");
            let act = &discovery.activities[0];
            assert_eq!(act.name, expected_name);
            assert_eq!(act.component.as_deref(), Some(expected_component));
            assert_eq!(act.class_name.as_deref(), Some(expected_class));
            assert_eq!(act.source, "src/main/AndroidManifest.xml");
            assert_eq!(act.line, 3);
            assert_eq!(act.exported, Some(true));
        }
    }

    #[test]
    fn plans_multi_activity_android_project_without_dui_json_or_emulator() {
        let dir = tempfile::tempdir().expect("tempdir");
        let app = dir.path().join("app");
        fs::create_dir_all(app.join("src/main")).expect("dirs");
        fs::write(
            app.join("build.gradle.kts"),
            "android {\n    namespace = \"com.example.notes\"\n    defaultConfig {\n        applicationId = \"com.example.notes\"\n    }\n}\n",
        )
        .expect("gradle");
        fs::write(
            app.join("src/main/AndroidManifest.xml"),
            r#"<manifest xmlns:android="http://schemas.android.com/apk/res/android">
    <application>
        <activity android:name=".SettingsActivity" android:exported="true" />
        <activity android:name=".MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>"#,
        )
        .expect("manifest");

        let spec_path = dir.path().join("plan.json");
        fs::write(
            &spec_path,
            r#"{"host":"android","widths":[390],"capture":false}"#,
        )
        .expect("spec");
        let out = dir.path().join("out");
        let report = AndroidSurface
            .run(dir.path(), &spec_path, &out, false)
            .expect("plan without emulator");

        assert_eq!(report["surface"], SURFACE_ANDROID_MOBILE);
        assert_eq!(report["browser"], Value::Null);
        assert_eq!(report["path"], "/MainActivity");
        assert_eq!(report["coverage"]["planned"], 2);
        assert_eq!(report["coverage"]["captured"], 0);
        assert_eq!(report["coverage"]["verified"], 0);
        assert_eq!(report["screenDiscovery"]["kind"], "android-manifest");
        assert_eq!(report["screenDiscovery"]["declared"], 2);
        assert!(
            report["screenDiscovery"]["limitations"]
                .as_array()
                .is_some_and(|l| l.iter().any(|item| {
                    item.as_str()
                        .is_some_and(|text| text.contains("no device or emulator"))
                }))
        );
        let paths: Vec<&str> = report["cells"]
            .as_array()
            .expect("cells")
            .iter()
            .filter_map(|c| c["path"].as_str())
            .collect();
        assert_eq!(paths, vec!["/MainActivity", "/SettingsActivity"]);
        assert!(
            report["cells"]
                .as_array()
                .expect("cells")
                .iter()
                .all(|c| c["status"] == "unverified"
                    && c["reason"] == "not-rendered"
                    && c.get("image").is_none())
        );

        let graph: Value =
            serde_json::from_slice(&fs::read(out.join("graph.json")).expect("graph.json"))
                .expect("parse graph");
        assert_eq!(graph["screenDiscovery"]["kind"], "android-manifest");
        let screen_names: Vec<&str> = graph["nodes"]
            .as_array()
            .expect("nodes")
            .iter()
            .filter(|n| n["kind"] == "screen")
            .filter_map(|n| n["name"].as_str())
            .collect();
        assert_eq!(
            screen_names,
            vec![
                "com.example.notes/.MainActivity",
                "com.example.notes/.SettingsActivity"
            ]
        );
    }
}
