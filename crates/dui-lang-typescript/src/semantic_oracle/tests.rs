use super::*;

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
}

fn fixture(script: &str) -> (tempfile::TempDir, tempfile::TempDir) {
    let project = tempfile::tempdir().expect("project");
    let home = tempfile::tempdir().expect("home");
    std::fs::write(project.path().join("tsconfig.json"), "{}").expect("tsconfig");
    std::fs::write(home.path().join("service.mjs"), script).expect("script");
    (project, home)
}

fn start_test_service(
    project: &Path,
    script: &str,
    timeout: Duration,
    cap: u64,
) -> Option<TypeScriptSemanticSession> {
    TypeScriptSemanticSession::start(project, Path::new("tsconfig.json"), cap, timeout, script)
        .expect("service start result")
}

#[test]
fn startup_timeout_is_unavailable_evidence() {
    if !node_available() {
        return;
    }
    let script = "setInterval(()=>{},1000);\n";
    let (project, _) = fixture(script);
    assert!(
        start_test_service(project.path(), script, Duration::from_millis(30), u64::MAX).is_none()
    );
}

#[test]
fn query_timeout_is_unavailable_evidence() {
    if !node_available() {
        return;
    }
    let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
setInterval(()=>{},1000);
"#;
    let (project, _) = fixture(script);
    let mut service =
        start_test_service(project.path(), script, Duration::from_millis(500), u64::MAX)
            .expect("ready fake service");
    assert!(
        service
            .query_types(&[], &[], false)
            .expect_err("query must time out")
            .contains("timed out")
    );
}

#[test]
fn warmup_does_not_block_service_startup_and_preserves_query_order() {
    if !node_available() {
        return;
    }
    let script = r#"import { appendFileSync, existsSync, writeFileSync, writeSync } from "node:fs";
import readline from "node:readline";

const eventsPath = __EVENTS_PATH__;
const releasePath = __RELEASE_PATH__;
const warmupSentPath = __WARMUP_SENT_PATH__;
const event = (name) => appendFileSync(eventsPath, name + "\n");
const send = (value) => writeSync(1, JSON.stringify(value) + "\n");
send({ status: "ready", protocol: 1, memoryBytes: 1 });

const pending = [];
let busy = false;
function processNext() {
  if (busy || pending.length === 0) return;
  const request = pending.shift();
  if (request.op === "close") process.exit(0);
  busy = true;
  if (request.op === "query" && Array.isArray(request.queries) && request.queries.length === 0) {
    event("warmup-received");
    let polls = 0;
    const timer = setInterval(() => {
      polls += 1;
      const released = existsSync(releasePath);
      if (!released && polls < 2000) return;
      clearInterval(timer);
      if (!released) event("warmup-release-missing");
      writeFileSync(warmupSentPath, "sent");
      send({ id: request.id, status: "ok", inputTypes: [], memoryBytes: 1 });
      event("warmup-sent");
      busy = false;
      processNext();
    }, 5);
    return;
  }
  event("query-received");
  send({
    id: request.id,
    status: "ok",
    inputTypes: [{ id: "probe", type: "after-warmup" }],
    memoryBytes: 1,
  });
  busy = false;
  processNext();
}

readline.createInterface({ input: process.stdin, terminal: false }).on("line", (line) => {
  if (!line.trim()) return;
  pending.push(JSON.parse(line));
  processNext();
});
"#;
    let (project, home) = fixture(script);
    let events_path = home.path().join("events.log");
    let release_path = home.path().join("release-warmup");
    let warmup_sent_path = home.path().join("warmup-sent");
    let script = script
        .replace(
            "__EVENTS_PATH__",
            &json!(events_path.to_string_lossy()).to_string(),
        )
        .replace(
            "__RELEASE_PATH__",
            &json!(release_path.to_string_lossy()).to_string(),
        )
        .replace(
            "__WARMUP_SENT_PATH__",
            &json!(warmup_sent_path.to_string_lossy()).to_string(),
        );
    let mut service = start_test_service(
        project.path(),
        &script,
        Duration::from_millis(500),
        u64::MAX,
    )
    .expect("ready fake service");
    assert!(
        !warmup_sent_path.exists(),
        "startup returned before warmup completed"
    );
    std::fs::write(&release_path, "release").expect("warmup release");
    let result = service
        .query_types(
            &[json!({"id":"probe","file":"index.ts","start":0,"end":1})],
            &[],
            false,
        )
        .expect("ordered warm and caller query responses");
    assert_eq!(result["inputTypes"][0]["type"], json!("after-warmup"));

    let events = std::fs::read_to_string(&events_path).expect("event log contents");
    let order = events.lines().collect::<Vec<_>>();
    assert!(
        order.starts_with(&["warmup-received", "warmup-sent", "query-received"]),
        "the first caller query is processed after warmup: {order:?}"
    );
}

#[test]
fn health_false_is_reported_without_inventing_evidence() {
    if !node_available() {
        return;
    }
    let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
(await import("node:readline")).createInterface({input:process.stdin}).on("line",(line)=>{
  const request=JSON.parse(line);
  console.log(JSON.stringify({id:request.id,status:"ok",health:{ok:false,memoryBytes:1,capabilities:[]},memoryBytes:1}));
});
"#;
    let (project, _) = fixture(script);
    let mut service =
        start_test_service(project.path(), script, Duration::from_millis(500), u64::MAX)
            .expect("ready fake service");
    let health = service.health().expect("health response");
    assert!(!health.ok);
}

#[test]
fn unstable_compiler_end_to_end_literal_domain() {
    if !node_available() {
        return;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace");
    if !workspace
        .join("node_modules/typescript/package.json")
        .is_file()
    {
        return;
    }
    let target = workspace.join("target/semantic-oracle-test");
    std::fs::create_dir_all(&target).expect("target fixture root");
    let project = tempfile::tempdir_in(target).expect("project");
    let source = "export const value: \"ready\" | \"idle\" = \"ready\";\n";
    std::fs::write(project.path().join("index.ts"), source).expect("source");
    std::fs::write(
        project.path().join("tsconfig.json"),
        r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
    )
    .expect("tsconfig");
    let start = source.find("value").expect("identifier");
    let query = json!({
        "id":"value",
        "file":project.path().join("index.ts"),
        "start":start,
        "end":start + "value".len(),
        "anyKind":true,
    });
    let mut service = TypeScriptSemanticSession::start(
        project.path(),
        Path::new("tsconfig.json"),
        512 * 1024 * 1024,
        Duration::from_secs(10),
        SERVICE_SOURCE,
    )
    .expect("service start result")
    .expect("official compiler service");
    let result = service
        .query_types(&[query], &[], false)
        .expect("query succeeds");
    let row = &result["inputTypes"][0];
    assert_eq!(row["evidence"], json!("checked"));
    assert_eq!(row["targetIdentifier"], json!(true));
    let members = row["shape"]["members"].as_array().expect("literal union");
    let values = members
        .iter()
        .filter_map(|member| member["value"].as_str())
        .collect::<Vec<_>>();
    assert!(values.contains(&"ready"));
    assert!(values.contains(&"idle"));
    assert!(service.health().expect("health").ok);
}

#[test]
fn unstable_compiler_reads_broad_bindings_and_props_object_properties() {
    if !node_available() {
        return;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace");
    if !workspace
        .join("node_modules/typescript/package.json")
        .is_file()
    {
        return;
    }
    let target = workspace.join("target/semantic-oracle-test");
    std::fs::create_dir_all(&target).expect("target fixture root");
    let project = tempfile::tempdir_in(target).expect("project");
    let source = r#"type Props = { mode: "ready" | "idle" };
function makeBag(): { busy: boolean; step: "email" | "otp" } {
  return { busy: false, step: "email" };
}
export function View(props: Props) {
  return props.mode;
}
const bag = makeBag();
"#;
    std::fs::write(project.path().join("index.ts"), source).expect("source");
    std::fs::write(
        project.path().join("tsconfig.json"),
        r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
    )
    .expect("tsconfig");
    let file = project.path().join("index.ts");
    let byte_range = |needle: &str| {
        let start = source.find(needle).expect(needle);
        (start, start + needle.len())
    };
    let (props_start, props_end) = byte_range("props");
    let (bag_start, bag_end) = byte_range("bag = makeBag()");
    let queries = vec![
        json!({
            "id":"view.mode",
            "name":"mode",
            "slotKind":"prop",
            "file":file,
            "start":props_start,
            "end":props_end,
            "anyKind":true,
        }),
        json!({
            "id":"bag",
            "name":"bag",
            "slotKind":"external",
            "file":project.path().join("index.ts"),
            "start":bag_start,
            "end":bag_end,
            "anyKind":true,
        }),
    ];
    let mut service = TypeScriptSemanticSession::start(
        project.path(),
        Path::new("tsconfig.json"),
        1024 * 1024 * 1024,
        Duration::from_secs(10),
        SERVICE_SOURCE,
    )
    .expect("service start result")
    .expect("official compiler service");
    let result = service
        .query_types(&queries, &[], false)
        .expect("query succeeds");
    let rows = result["inputTypes"].as_array().expect("rows");
    let mode = rows
        .iter()
        .find(|row| row["id"] == json!("view.mode"))
        .expect("mode row");
    assert_eq!(mode["evidence"], json!("checked"));
    assert_eq!(mode["targetIdentifier"], json!(false));
    let values = mode["shape"]["members"]
        .as_array()
        .expect("literal union")
        .iter()
        .filter_map(|member| member["value"].as_str())
        .collect::<Vec<_>>();
    assert!(values.contains(&"ready"));
    assert!(values.contains(&"idle"));
    let bag = rows
        .iter()
        .find(|row| row["id"] == json!("bag"))
        .expect("bag row");
    assert_eq!(bag["evidence"], json!("checked"));
    assert_eq!(bag["targetIdentifier"], json!(true));
    let fields = bag["shape"]["fields"].as_array().expect("object fields");
    assert!(fields.iter().any(|field| {
        field["name"] == json!("busy")
            && (field["shape"]["kind"] == json!("boolean")
                || field["shape"]["members"].as_array().is_some_and(|members| {
                    members.iter().any(|member| member["value"] == json!(false))
                        && members.iter().any(|member| member["value"] == json!(true))
                }))
    }));
    assert!(fields.iter().any(|field| {
        field["name"] == json!("step")
            && field["shape"]["members"]
                .as_array()
                .is_some_and(|members| members.iter().any(|member| member["value"] == json!("otp")))
    }));
}

#[test]
fn unstable_compiler_private_fields_are_stable_across_service_runs() {
    if !node_available() {
        return;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace");
    if !workspace
        .join("node_modules/typescript/package.json")
        .is_file()
    {
        return;
    }
    let target = workspace.join("target/semantic-oracle-test");
    std::fs::create_dir_all(&target).expect("target fixture root");
    let project = tempfile::tempdir_in(target).expect("project");
    let source = r#"class Store {
  #private = false;
  cancelQueries(): void {}
}
export const store = new Store();
"#;
    std::fs::write(project.path().join("index.ts"), source).expect("source");
    std::fs::write(
        project.path().join("tsconfig.json"),
        r#"{"compilerOptions":{"strict":true,"target":"ES2022"},"files":["index.ts"]}"#,
    )
    .expect("tsconfig");
    let start = source.find("store = new Store()").expect("identifier");
    let query = || {
        vec![json!({
            "id":"store",
            "name":"store",
            "slotKind":"external",
            "file":project.path().join("index.ts"),
            "start":start,
            "end":start + "store".len(),
            "anyKind":true,
        })]
    };
    let query_once = || {
        let mut service = TypeScriptSemanticSession::start(
            project.path(),
            Path::new("tsconfig.json"),
            1024 * 1024 * 1024,
            Duration::from_secs(10),
            SERVICE_SOURCE,
        )
        .expect("service start result")
        .expect("official compiler service");
        service
            .query_types(&query(), &[], false)
            .expect("query succeeds")["inputTypes"][0]
            .clone()
    };
    let first = query_once();
    let second = query_once();
    assert_eq!(first, second);
    let fields = first["shape"]["fields"].as_array().expect("object fields");
    let names = fields
        .iter()
        .map(|field| field["name"].as_str().expect("field name"))
        .collect::<Vec<_>>();
    assert!(
        names.contains(&"#private"),
        "private field must retain its source-level name: {names:?}"
    );
    assert!(
        names.iter().all(|name| !name.starts_with("__#")),
        "compiler-private symbol ids must not leak: {names:?}"
    );
}

#[test]
fn memory_cap_is_unavailable_evidence() {
    if !node_available() {
        return;
    }
    let script = r#"console.log(JSON.stringify({status:"ready",protocol:1,memoryBytes:1}));
(await import("node:readline")).createInterface({input:process.stdin}).on("line",(line)=>{
  const request=JSON.parse(line);
  console.log(JSON.stringify({id:request.id,status:"ok",health:{ok:true,memoryBytes:2048,capabilities:[]},memoryBytes:2048}));
});
"#;
    let (project, _) = fixture(script);
    let mut service = start_test_service(project.path(), script, Duration::from_millis(500), 1024)
        .expect("ready fake service");
    assert!(
        service
            .health()
            .expect_err("memory cap must fail the service")
            .contains("memory cap")
    );
    assert!(
        service
            .health()
            .expect_err("subsequent calls must retain the original memory cap error")
            .contains("memory cap")
    );
}

#[test]
fn go_memory_limit_scales_with_cap_and_skips_unbounded() {
    let previous = std::env::var_os("GOMEMLIMIT");
    unsafe {
        std::env::remove_var("GOMEMLIMIT");
    }
    assert_eq!(
        compiler_go_memory_limit(1024 * 1024 * 1024).as_deref(),
        Some("640MiB")
    );
    assert_eq!(
        compiler_go_memory_limit(768 * 1024 * 1024).as_deref(),
        Some("480MiB")
    );
    assert_eq!(compiler_go_memory_limit(1024).as_deref(), Some("64MiB"));
    assert_eq!(compiler_go_memory_limit(u64::MAX), None);
    if let Some(previous) = previous {
        unsafe {
            std::env::set_var("GOMEMLIMIT", previous);
        }
    }
}

#[test]
fn compiler_private_symbol_names_are_run_independent_and_sorted() {
    let shape_for = |counter: u64, extra_first: bool| {
        let mut fields = vec![
            json!({"name":format!("__#{counter}@#private"),"optional":false,"shape":{"kind":"boolean"}}),
            json!({"name":"cancelQueries","optional":false,"shape":{"kind":"unknown"}}),
        ];
        if extra_first {
            fields.insert(
                0,
                json!({"name":"alpha","optional":true,"shape":{"kind":"string"}}),
            );
        }
        json!({"kind":"object","fields":fields})
    };
    let mut six = shape_for(6, false);
    let mut seventeen = shape_for(17, false);
    normalize_compiler_shape(&mut six);
    normalize_compiler_shape(&mut seventeen);
    assert_eq!(six, seventeen);
    let fields = six["fields"].as_array().expect("fields");
    let names = fields
        .iter()
        .map(|field| field["name"].as_str().expect("name"))
        .collect::<Vec<_>>();
    assert_eq!(names, vec!["#private", "cancelQueries"]);

    let mut response = json!({"inputTypes":[
        {"id":"first","shape":shape_for(6,false)},
        {"id":"second","shape":{"kind":"object","fields":[
            {"name":"z","optional":false,"shape":{"kind":"object","fields":[
                {"name":"__#10@#nested","optional":false,"shape":{"kind":"string"}},
                {"name":"a","optional":false,"shape":{"kind":"number"}}
            ]}}
        ]}}
    ]});
    normalize_type_query_response(&mut response);
    assert_eq!(response["inputTypes"][0]["shape"], six);
    assert_eq!(
        response["inputTypes"][1]["shape"]["fields"][0]["shape"]["fields"][0]["name"],
        json!("#nested")
    );
}

#[test]
fn query_batches_preserve_aliases_duplicates_and_unavailable_positions() {
    let rows = [
        json!({"file":"z.ts","id":"last","start":0,"end":1}),
        json!({"file":"a.ts","id":1,"start":0,"end":1}),
        json!({"file":"./a.ts","id":"same","start":0,"end":2,"slotKind":"prop","name":"x","extra":7}),
        json!({"file":"src/../a.ts","id":"same","start":3,"end":4}),
        json!({"file":"b.ts","id":"missing","start":0,"end":1}),
    ];
    let plan = queries::Plan::new(Path::new("root"), &rows);
    let request = plan.request();
    assert_eq!(request.len(), 3);
    assert_eq!(
        request[0]["ranges"][0],
        json!({"start":0,"end":2,"prop":true,"name":"x"})
    );
    let mut response = json!({"inputTypes":[
        {"type":"string","shape":{"kind":"string"},"targetIdentifier":false},
        {"targetIdentifier":true},null,{"type":"unknown","shape":{"kind":"unknown"}}
    ]});
    plan.apply(&mut response).expect("reassemble");
    let output = &response["inputTypes"];
    assert_eq!(output[0]["extra"], 7);
    assert_eq!(output[1]["file"], "src/../a.ts");
    assert_eq!(output[1]["targetIdentifier"], true);
    assert_eq!(output[1]["evidence"], "unavailable");
    assert_eq!(output[2]["targetIdentifier"], false);
    assert_eq!(output[2]["shape"], json!({"kind":"unknown"}));
    assert_eq!(output[3]["evidence"], "checked");
    assert_eq!(output[3]["id"], "last");
}

#[test]
fn query_limit_precedes_utf16_sort_and_truncated_replies_fail() {
    let row = |file: &str| json!({"file":file,"id":"q","start":0,"end":1});
    let mut rows = vec![Value::Null, row("\u{e000}.ts")];
    rows.extend(std::iter::repeat_n(row("😀.ts"), 2047));
    rows.push(row("a.ts"));
    let plan = queries::Plan::new(Path::new("root"), &rows);
    let request = plan.request();
    assert_eq!(request.len(), 2);
    assert_eq!(request[0]["ranges"].as_array().expect("ranges").len(), 2047);
    assert_eq!(
        plan.apply(&mut json!({"inputTypes":[]}))
            .expect_err("missing answers"),
        "compiler returned 0 answers for 2048 queries"
    );
}

#[test]
fn compiler_observations_keep_first_proof_and_reject_conflicts() {
    let location = json!({"file":"a.ts","start":10,"end":20,"line":1,"column":11});
    let shape = json!({"kind":"union","members":[{"kind":"string"},{"kind":"object","fields":[]}]});
    let mut row = json!({"location":location,"mechanism":"sessionStorage","parsed":true,
        "consumers":[[{"shape":shape,"proof":{"kind":"assertion","location":location}},
                     {"shape":shape,"proof":{"kind":"typeGuard","location":location}}]]});
    let read = browser::read(&row).expect("read");
    assert_eq!(read.id, "a.ts#session-read.10");
    assert_eq!(read.consumer_shape, Some(shape));
    assert_eq!(
        read.consumer_shape_proof.expect("proof").kind,
        dui_core::source_model::SessionShapeProofKind::Assertion
    );
    row["parsed"] = json!(false);
    assert!(
        browser::read(&row)
            .expect("raw")
            .consumer_shape_proof
            .is_none()
    );
    row["parsed"] = json!(true);
    row["consumers"][0][1]["shape"] = json!({"kind":"number"});
    let conflict = browser::read(&row).expect("conflict");
    assert_eq!(conflict.consumer_shape, Some(json!({"kind":"string"})));
    assert!(conflict.consumer_shape_proof.is_none());
    row["consumers"]
        .as_array_mut()
        .expect("groups")
        .push(json!([{"shape":{"kind":"boolean"}}]));
    assert_eq!(
        browser::read(&row)
            .expect("independent proof")
            .consumer_shape,
        Some(json!({"kind":"boolean"}))
    );
    row["consumers"]
        .as_array_mut()
        .expect("groups")
        .push(json!([{"shape":{"kind":"number"}}]));
    assert_eq!(
        browser::read(&row)
            .expect("conflicting parses")
            .consumer_shape,
        Some(json!({"kind":"string"}))
    );
    let fetch = browser::fetch(&json!({"location":location,"responseShape":{"kind":"unknown"}}))
        .expect("fetch");
    assert_eq!(
        fetch.unresolved.as_deref(),
        Some(
            "fetch URL is dynamic or not a checker string literal; fetch JSON body consumer type is not proven"
        )
    );
    assert!(browser::write(&json!({"location":location,"mechanism":"localStorage","key":"x","valueShape":{"kind":"unknown"}})).is_none());
}

#[test]
fn touching_type_regions_retain_outermost_kind() {
    let ranges = regions::recover(
        &json!({"text":"0123456789abcdef","candidates":[
            {"start":5,"end":8,"kind":"inner"},{"start":10,"end":12,"kind":"next"},
            {"start":5,"end":10,"kind":"outer"},{"start":14,"end":15,"kind":"separate"}
        ]}),
        &[(0, 16)],
    );
    assert_eq!(ranges.len(), 2);
    assert_eq!(
        (ranges[0].start, ranges[0].end, ranges[0].kind.as_str()),
        (5, 12, "outer")
    );
}
