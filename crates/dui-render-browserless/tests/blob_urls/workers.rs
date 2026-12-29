use super::{json, observe};

#[test]
fn a_blob_worker_can_read_a_page_resource_and_its_own_request_survives_revocation() {
    let output = observe(
        r#"
Object.defineProperty(window, "isSecureContext", {get(){throw Error("page override");}});
const pageData = create("from page");
const script = create([
 'onmessage = async ({data}) => {',
 ' const answer = await fetch(data);',
 ' const file = new File(["worker text"],"local.txt",{type:"text/plain"});',
 ' const own = URL.createObjectURL(file);',
 ' const keep = new Request(own);',
 ' URL.revokeObjectURL(own);',
 ' let error;',
 ' try { await fetch(own); } catch (e) { error = e instanceof TypeError; }',
 ' const result = await (await fetch(keep.clone())).blob();',
 ' postMessage([origin,location.origin,location.protocol,isSecureContext,',
 '  await answer.text(),result instanceof Blob,result.type,await result.text(),error]);',
 '};'
].join("\n"),"text/plain");
const w = new Worker(script);
URL.revokeObjectURL(script);
w.onmessage = ({data}) => record(data);
w.postMessage(pageData);"#,
        json!([[
            "https://dui.invalid",
            "https://dui.invalid",
            "blob:",
            true,
            "from page",
            true,
            "text/plain",
            "worker text",
            true
        ]]),
    );
    let net = &output["network"];
    assert_eq!(net["workers"][0]["status"], "ready");
    assert_eq!(net["pending"], json!([]));
    for answer in &net["answered"].as_array().expect("read evidence")[1..] {
        assert_eq!(answer["source"], "blob");
        assert_eq!(answer["workerId"], 1);
        assert!(answer.get("file").is_none());
    }
    assert_eq!(net["failed"][0]["workerId"], 1);
    assert_eq!(net["answered"][1]["type"], "Worker");
    assert_eq!(
        net["answered"][1]["sha256"].as_str().expect("digest").len(),
        64
    );
}

#[test]
fn terminating_or_closing_a_worker_invalidates_only_its_live_names() {
    let output = observe(
        r#"
const script = create('onmessage = ({data})=>{postMessage(URL.createObjectURL(new Blob([data]))); if(data==="closed")close();}');
const first = new Worker(script);
first.onmessage = async ({data}) => {
  record(await result(fetch(data)));
  const r = new Request(data);
  first.terminate();
  record([await result(fetch(data)),await result(fetch(r))]);
  const last = new Worker(script);
  last.onmessage = async event => record(await result(fetch(event.data)));
  last.postMessage("closed");
};
first.postMessage("owned");"#,
        json!(["owned", ["TypeError", "owned"], "TypeError"]),
    );
    let net = &output["network"];
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["workers"][0]["status"], "terminated");
    assert_eq!(net["workers"][1]["status"], "closed");
}

#[test]
fn import_scripts_resolves_every_entry_before_running_any_and_modules_use_their_own_url() {
    let output = observe(
        r#"
const classic = new Worker(create([
 'const options={type:"application/javascript"};',
 'const second=URL.createObjectURL(new Blob(["postMessage(123)"],options));',
 'const first=URL.createObjectURL(new Blob(["URL.revokeObjectURL(second);"],options));',
 'importScripts(first,second);',
 'try {importScripts(second)} catch(e) {postMessage(e.name)}'
].join("\n")));
classic.onmessage=({data})=>{
  record(data);
  if(data!=="NetworkError") return;
  const child = create("export const text = 'module';","text/javascript");
  const top = create("import { text } from '"+child+"';postMessage([text,import.meta.url===location.href])","application/javascript");
  const worker = new Worker(top,{type:"module"});
  URL.revokeObjectURL(top);
  worker.onmessage=event=>record(event.data);
};"#,
        json!([123, "NetworkError", ["module", true]]),
    );
    let net = &output["network"];
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["failed"][0]["type"], "worker-import");
    let imports = net["answered"]
        .as_array()
        .expect("imports")
        .iter()
        .filter(|r| r["type"] == "worker-import" && r["source"] == "blob")
        .count();
    assert_eq!(imports, 3);
}

#[test]
fn revoked_missing_and_disallowed_worker_scripts_cannot_start_or_escape_to_a_file() {
    let output = observe(
        r#"
const source="postMessage('unexpected')";
const revoked = create(source);
URL.revokeObjectURL(revoked);
const stopped = new Worker(create(source));
stopped.terminate();
for (const [url,type] of [[revoked,"classic"],["blob:nodedata:unknown","classic"],
  [create(source,"text/plain"),"module"],[create(source,"image/png"),"classic"]]) {
  const worker=new Worker(url,{type});
  worker.onerror=e=>{e.preventDefault();record(e.type)};
  worker.onmessage=()=>record("unexpected");
}"#,
        json!(["error", "error", "error", "error"]),
    );
    let net = &output["network"];
    assert_eq!(net["workers"][0]["status"], "terminated");
    assert_eq!(net["pending"], json!([]));
    assert_eq!(net["answered"].as_array().expect("app only").len(), 1);
    assert_eq!(net["failed"].as_array().expect("refused scripts").len(), 4);
    assert_eq!(net["failed"][2]["reason"], "worker-script-type");
}

#[test]
fn a_static_worker_can_read_its_build_input_but_never_local_paths_or_a_different_origin() {
    let output = observe(
        r#"
const source = [
 'onmessage = async ({data})=>{',
 ' const result = await fetch(data);',
 ' const address = URL.createObjectURL(await result.blob());',
 ' const controller = new AbortController();',
 ' const pending = fetch(address,{signal:controller.signal});',
 ' controller.abort("stopped");',
 ' const reason=await pending.catch(e=>e);',
 ' postMessage([reason, ...await (await fetch(address)).bytes()]);',
 ' fetch("file:///input.bin");',
 ' fetch("https://other.invalid/input.bin");',
 ' fetch(data,{method:"POST"});',
 '};'
].join("\n");
const worker=new Worker(create(source));
worker.onmessage=event=>record(event.data);
worker.postMessage(new URL("/input.bin",document.baseURI).href);"#,
        json!([["stopped", 0, 170, 255]]),
    );
    let net = &output["network"];
    assert_eq!(net["answered"][2]["workerId"], 1);
    assert_eq!(net["answered"][2]["source"], "local-file");
    assert_eq!(net["answered"][3]["source"], "blob");
    assert_eq!(net["pending"].as_array().expect("unsupplied").len(), 3);
    assert_eq!(
        output["missingBrowserApis"],
        json!(["WorkerGlobalScope.fetch"])
    );
}
