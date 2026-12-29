use super::*;

fn node_available() -> bool {
    Command::new("node")
        .arg("--version")
        .output()
        .is_ok_and(|output| output.status.success())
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
    assert_eq!(plan.batches.len(), 3);
    assert_eq!(plan.batches[0].1, vec![&rows[2], &rows[3]]);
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
    assert_eq!(plan.batches.len(), 2);
    assert_eq!(plan.batches[0].1.len(), 2047);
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

#[test]
fn checked_aliases_shapes_and_fetch_consumers_keep_their_source_evidence() {
    use dui_core::source_model::SessionShapeProofKind;
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .expect("workspace");
    if !node_available()
        || !workspace
            .join("node_modules/typescript/package.json")
            .is_file()
    {
        return;
    }
    let target = workspace.join("target/semantic-oracle-test");
    std::fs::create_dir_all(&target).expect("test root");
    let project = tempfile::tempdir_in(target).expect("project");
    let source = r#"import * as R from "router";
import { Outlet as O } from "router";
import Widget from "./barrel";
interface User { label: string; next: User; things: ("x" | "y")[] }
declare function isUser(x: unknown): x is User;
const storage = window.localStorage;
const raw = storage.getItem("login") || "{}";
const parsed = JSON.parse(raw);
const alias = parsed;
if (isUser(alias)) console.log(alias);
const 영역 = {} as User;
const f = async (): Promise<User> => {return (await fetch("/test",{method:"GET"})).json()};
const g = fetch("/abc").then(x => x.json() as Promise<{z: number, a:"x"}>);
const h: Promise<User> = fetch("/z").then(x => x.json());
const unused = fetch("/none").then(x => x.text());
const G = R.Outlet;
export default function App(){return <><R.Outlet/><G/><O/><Widget/><div/></>}
"#;
    for (file, contents) in [
        (
            "tsconfig.json",
            r#"{"compilerOptions":{"strict":true,"target":"ES2022","jsx":"preserve","lib":["ES2022","DOM"]}}"#,
        ),
        ("view.tsx", source),
        ("barrel.ts", r#"export {Outlet as default} from "router";"#),
        (
            "router.d.ts",
            r#"declare module "router" { export function Outlet(): unknown; }"#,
        ),
        ("broken.ts", "export const oops = ;"),
    ] {
        std::fs::write(project.path().join(file), contents).expect("write source");
    }
    let mut session = TypeScriptSemanticSession::start(
        project.path(),
        Path::new("tsconfig.json"),
        u64::MAX,
        Duration::from_secs(15),
    )
    .expect("service start result")
    .expect("compiler");
    let items = ["view.tsx", "broken.ts", "view.tsx"].map(|file| CompilerFileRequest {
        file: file.into(),
        error_ranges: vec![(0, source.len() as u32)],
    });
    let files = session.inspect_files(&items, &[], false).expect("inspect");
    assert_eq!(files.len(), 3);
    assert_eq!(files[0], files[2]);
    assert!(!files[1].syntax_ok);
    assert_eq!(files[1].syntax_errors[0].start, 20);
    let facts = &files[0];
    assert_eq!(facts.jsx_symbols.len(), 4);
    for tag in ["R.Outlet/", "G/", "O/", "Widget/"] {
        let offset = source.find(tag).expect("JSX") as u32;
        let symbol = &facts.jsx_symbols[&offset];
        assert_eq!((&*symbol.module, &*symbol.symbol), ("router", "Outlet"));
    }
    let read = &facts.session_reads[0];
    assert_eq!(read.key.as_deref(), Some("login"));
    let proof = read.consumer_shape_proof.as_ref().expect("guard");
    assert_eq!(proof.kind, SessionShapeProofKind::TypeGuard);
    assert_eq!(
        proof.location.start,
        source.find("isUser(alias)").expect("guard") as u32
    );
    let shape = read.consumer_shape.as_ref().expect("shape");
    assert_eq!(
        shape["fields"][1]["shape"],
        json!({"kind":"unknown","text":"recursive"})
    );
    assert_eq!(shape["fields"][2]["shape"]["kind"], "array");
    assert_eq!(facts.fetch_reads.len(), 4);
    assert_eq!(facts.fetch_reads[0].method.as_deref(), Some("GET"));
    for i in [0, 2] {
        assert_eq!(facts.fetch_reads[i].response_shape.as_ref(), Some(shape));
    }
    assert_eq!(
        facts.fetch_reads[1]
            .response_shape
            .as_ref()
            .expect("callback")["fields"][0]["name"],
        "a"
    );
    assert!(facts.fetch_reads[3].response_shape.is_none());
    let start = source.find("영역").expect("unicode name");
    let queries = [json!({"id":"user","file":"view.tsx","start":start,"end":start+"영역".len()})];
    let response = session.query_types(&queries, &[], false).expect("query");
    assert_eq!(response["id"], 3);
    assert_eq!(response["inputTypes"][0]["shape"], *shape);
    assert_eq!(response["inputTypes"][0]["targetIdentifier"], true);
    let program = session.inspect_program_files(&[], false).expect("program");
    let view = program
        .iter()
        .find(|r| r.file.as_deref() == Some(Path::new("view.tsx")))
        .expect("view");
    assert_eq!(view.session_reads, facts.session_reads);
    assert_eq!(view.fetch_reads, facts.fetch_reads);
}

// Exercise the real line writer, warmup queue and deadline without a JavaScript
// test server. The two channels expose requests and replies independently.
struct Frames(mpsc::Sender<Value>);

impl Write for Frames {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let request = serde_json::from_slice(bytes)?;
        self.0
            .send(request)
            .map_err(|_| std::io::ErrorKind::BrokenPipe)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Host {
    requests: Receiver<Value>,
    replies: mpsc::Sender<std::io::Result<String>>,
}

impl Host {
    fn reply(&self, value: Value) {
        self.replies
            .send(Ok(value.to_string()))
            .expect("response receiver");
    }

    fn next(&self) -> Value {
        self.requests
            .recv_timeout(Duration::from_secs(1))
            .expect("command")
    }

    fn probe(&self) {
        let methods: Vec<Value> = serde_json::from_value(protocol::descriptors()).expect("methods");
        self.reply(json!({
            "probe":{"methods":vec![true; methods.len()], "api":true, "syntax":true,
                "syncExportName":"sync","astExportName":"ast","selected":true},
            "compilerDiscovery":{"status":"selected"}, "compiler":"7.1.2",
            "compilerProvenance":{"directory":"alias"}, "enums":{}
        }));
    }
}

fn transport() -> (TypeScriptSemanticSession, Host) {
    let (out, requests) = mpsc::channel();
    let (replies, responses) = mpsc::channel();
    let temp = tempfile::tempdir().expect("session");
    (
        TypeScriptSemanticSession {
            root: temp.path().into(),
            project: Default::default(),
            samples: memory::Samples::default(),
            enums: Value::Null,
            parts: Value::Null,
            startup: Value::Null,
            sampled: None,
            deadline: None,
            child: None,
            stdin: Box::new(Frames(out)),
            responses,
            next_id: 0,
            timeout: Duration::from_secs(1),
            memory_cap_bytes: u64::MAX,
            failed: false,
            last_error: None,
            _temp: temp,
        },
        Host { requests, replies },
    )
}

fn ready() -> (TypeScriptSemanticSession, Host) {
    let (session, host) = transport();
    host.probe();
    host.reply(json!({"id":0,"rss":11}));
    let session = session.await_ready().service.expect("startup");
    assert_eq!(
        host.next(),
        json!({"op":"start","id":0,"sample":true,"calls":protocol::calls(true)})
    );
    (session, host)
}

#[test]
fn startup_timeout_is_unavailable_evidence() {
    let (mut service, _host) = transport();
    service.timeout = Duration::ZERO;
    assert_eq!(
        service.await_ready().unavailable_reason.as_deref(),
        Some("compiler service startup timed out")
    );
}

#[test]
fn constructor_exception_keeps_discovery_and_skips_warmup() {
    let (service, host) = transport();
    host.probe();
    host.reply(json!({"id":0,"error":"Error: constructor"}));
    let start = service.await_ready();
    assert!(start.service.is_none());
    assert_eq!(
        start.unavailable_reason.as_deref(),
        Some("compiler service did not start: Error: constructor")
    );
    assert_eq!(
        start.startup.expect("probe")["compilerProvenance"]["directory"],
        "alias"
    );
    assert_eq!(host.next()["op"], "start");
    assert!(host.requests.try_recv().is_err());
}

#[test]
fn query_timeout_is_unavailable_evidence() {
    let (mut service, _host) = ready();
    service.timeout = Duration::ZERO;
    assert_eq!(
        service.query_types(&[], &[], false).expect_err("timeout"),
        "compiler service query timed out"
    );
}

#[test]
fn warmup_does_not_block_service_startup_and_preserves_query_order() {
    let (mut service, host) = ready();
    let warmup = host.next();
    assert_eq!(warmup["id"], 1);
    assert_eq!(warmup["op"], "open");
    assert_eq!(warmup["queries"], json!([]));
    host.reply(json!({"id":1,"error":"warmup"}));
    host.reply(json!({"id":2}));
    host.reply(json!({"id":2,"value":"after-warmup"}));
    host.reply(json!({"id":2}));
    let response = service
        .batch(json!({"op":"query"}), |api, reply| {
            reply["answer"] = api.try_call("probe", 0, Value::Null)?;
            Ok(())
        })
        .expect("batch");
    assert_eq!(response["answer"], "after-warmup");
    assert_eq!(response["compilerProvenance"]["directory"], "alias");
    for op in ["open", "call", "finish"] {
        let frame = host.next();
        assert_eq!(frame["op"], op);
        assert_eq!(frame["id"], 2);
        if op == "call" {
            assert!(frame.get("sample").is_none());
        }
    }
    drop(service);
    assert_eq!(host.next(), json!({"op":"close"}));
}

#[test]
fn failed_call_finishes_handles_before_next_request() {
    let (mut service, host) = ready();
    host.next();
    host.reply(json!({"id":2}));
    host.reply(json!({"id":2,"error":"Error: checker"}));
    host.reply(json!({"id":2,"error":"Error: cleanup"}));
    let result = service.batch(json!({"op":"inspectFiles"}), |api, _| {
        api.get("required", 1);
        api.get("suppressed", 2);
        Ok(())
    });
    assert_eq!(result.expect_err("checker"), "Error: checker");
    for op in ["open", "call", "finish"] {
        assert_eq!(host.next()["op"], op);
    }
    host.reply(json!({"id":3,"rss":12}));
    let health = service.health().expect("still live");
    assert!(health.ok);
    assert_eq!(host.next(), json!({"id":3,"op":"health","sample":true}));
}

#[test]
fn health_false_is_reported_without_inventing_evidence() {
    let (mut service, host) = ready();
    host.reply(json!({"id":2}));
    assert!(!service.health().expect("health").ok);
}

#[test]
fn memory_cap_is_unavailable_evidence() {
    let (mut service, host) = ready();
    service.memory_cap_bytes = 1024;
    host.reply(json!({"id":2,"rss":2048}));
    let reason = service.health().expect_err("memory cap");
    assert!(reason.contains("memory cap"));
    assert_eq!(service.health().expect_err("sticky failure"), reason);
}

#[test]
fn missing_start_ack_cannot_report_a_ready_compiler() {
    let (service, host) = transport();
    host.probe();
    host.reply(json!({"id":0}));
    let start = service.await_ready();
    assert!(start.service.is_none());
    let evidence = start.startup.expect("probe");
    assert_eq!(evidence["status"], "unavailable");
    assert_eq!(evidence["reason"], "compiler service did not report ready");
}

#[test]
fn invalid_operation_does_not_spend_an_id_or_consume_warmup() {
    let (mut service, host) = ready();
    assert_eq!(
        service.request(json!({"op":"bogus"})).expect_err("unknown"),
        "unknown operation"
    );
    assert_eq!(host.next()["id"], 1);
    assert!(host.requests.try_recv().is_err());
    host.reply(json!({"id":1,"rss":73}));
    host.reply(json!({"id":2}));
    let response = service
        .request(json!({"op":"inspectProgramFiles"}))
        .expect("open");
    assert_eq!(response["id"], 2);
    assert_eq!(response["memoryBytes"], 73);
}

#[test]
fn extra_file_failure_retries_without_advancing_the_batch_id() {
    let (mut service, host) = ready();
    host.next();
    let request = json!({"op":"inspectFiles","openFiles":["known.ts","extra.ts"]});
    for id in [2, 3] {
        host.reply(json!({"id":id,"value":[true,false]}));
        if id == 2 {
            host.reply(json!({"id":id,"error":"Error: update"}));
            assert_eq!(
                service.request(request.clone()).expect_err("update"),
                "Error: update"
            );
        } else {
            host.reply(json!({"id":id}));
            service.request(request.clone()).expect("retry");
        }
        assert_eq!(host.next()["openFiles"], request["openFiles"]);
        assert_eq!(
            host.next(),
            json!({"op":"extra","id":id,"params":{"openFiles":["extra.ts"]}})
        );
    }
    host.reply(json!({"id":4,"value":[true]}));
    service.request(request).expect("reuse");
    assert_eq!(host.next()["openFiles"], json!(["known.ts"]));
}
