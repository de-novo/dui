use super::observe;
use serde_json::{Value, json};

#[test]
fn borrowed_fetch_uses_the_receiving_windows_opaque_storage_key() {
    observe(
        r#"
(async()=>{
  const child = () => {
    const frame = document.createElement("iframe");
    frame.setAttribute("sandbox","allow-scripts");
    return document.body.appendChild(frame).contentWindow;
  };
  const one = child();
  const two = child();
  const parentUrl = create("parent");
  const url = one.URL.createObjectURL(new one.Blob(["one"]));
  record([await result(window.fetch.call(one,parentUrl)),
    await result(window.fetch.call(one,url)),
    await result(window.fetch.call(two,url)),
    await result(one.fetch.call(window,parentUrl))]);
})();"#,
        json!([["TypeError", "one", "TypeError", "parent"]]),
    );
}

#[test]
fn fetch_rejects_an_invalid_receiver_but_allows_detached_invocation() {
    observe(
        r#"
(async()=>{
  const url = create("detached");
  const detached = window.fetch;
  record([await result(detached.call({},url)),await result(detached(url))]);
})();"#,
        json!([["TypeError", "detached"]]),
    );
}

#[test]
fn prototype_clone_preserves_blob_response_metadata_and_immutable_headers() {
    observe(
        r#"
(async()=>{
  const url = create("payload","text/plain");
  const response = await fetch(url);
  const copy = Response.prototype.clone.call(response);
  record([copy.type,copy.url === url,copy.headers.get("content-type"),
    await copy.text(),await response.text()]);
  try { Headers.prototype.set.call(copy.headers,"x-test","changed"); }
  catch(error) { record(error instanceof TypeError); }
})();"#,
        json!([["basic", true, "text/plain", "payload", "payload"], true]),
    );
}

#[test]
fn borrowed_blob_response_clone_uses_the_receivers_url_and_body() {
    observe(
        r#"
(async()=>{
  const a = await fetch(create("first","text/plain"));
  const url = create("second","text/html");
  const b = await fetch(url);
  const copy = a.clone.call(b);
  record([copy.type,copy.url === url,copy.headers.get("content-type"),
    await copy.text(),await b.text(),await a.text()]);
  try { copy.headers.delete("content-type"); }
  catch(error) { record(error instanceof TypeError); }
})();"#,
        json!([
            ["basic", true, "text/html", "second", "second", "first"],
            true
        ]),
    );
}

#[test]
fn borrowed_blob_clone_keeps_constructed_responses_default_and_mutable() {
    observe(
        r#"
(async()=>{
  const fetched = await fetch(create("blob"));
  const response = new Response("ordinary",{status:201,headers:{"x-test":"original"}});
  const copy = fetched.clone.call(response);
  copy.headers.set("x-test","changed");
  record([copy.type,copy.url,copy.status,copy.headers.get("x-test"),
    response.headers.get("x-test"),await copy.text(),await response.text()]);
})();"#,
        json!([[
            "default", "", 201, "changed", "original", "ordinary", "ordinary"
        ]]),
    );
}

#[test]
fn referrer_uses_the_environment_base_and_is_checked_after_dictionary_conversion() {
    observe(
        r#"
(async()=>{
  const url=create("target");
  const base=document.createElement("base");
  base.href="/launch/";
  document.head.appendChild(base);
  const trace=[];
  const relative=new Request(url,{ referrer:"from?q=2#anchor" });
  const cross=new Request(url,{ referrer:"https://other.invalid/path" });
  const empty=new Request(url,{ referrer:"" });
  const inherited=new Request(relative,{headers:{}});
  try {
    new Request(url,{ get referrer(){trace.push("referrer");return "http://["},
      get referrerPolicy(){trace.push("policy");return "origin"} });
  } catch(e) { trace.push(e.name); }
  record([relative.referrer,cross.referrer,empty.referrer,inherited.referrer,trace]);
})();"#,
        json!([[
            "https://dui.invalid/launch/from?q=2#anchor",
            "about:client",
            "",
            "about:client",
            ["referrer", "policy", "TypeError"]
        ]]),
    );
}

#[test]
fn document_binary_and_urlencoded_bodies_keep_bytes_and_header_precedence() {
    observe(
        r#"
(async()=>{
  const url = create("target");
  const bytes = new Uint8Array([0,128,255,13,10]);
  const blob = new Blob([bytes], {type:"APPLICATION/X-BLOB"});
  const file = new File([bytes], "data.bin", {type:"APPLICATION/X-FILE"});
  const params = new URLSearchParams([["q","雪 +"],["q","é"],["empty",""]]);
  const headers = new Headers([["Content-Type","application/custom"]]);
  for (const make of [
    (body,headers) => new Request(url,{method:"POST",body,headers}),
    (body,headers) => new Response(body,{headers})
  ]) {
    for (const body of [blob,file]) {
      for (const override of [undefined,headers]) {
        const message = make(body,override);
        record([message.headers.get("content-type"),
          [...new Uint8Array(await message.arrayBuffer())]]);
      }
    }
    const encoded = make(params);
    record([encoded.headers.get("content-type"),await encoded.text()]);
    const form = await make(params).formData();
    record([form instanceof FormData,[...form]]);
  }
})();"#,
        {
            let rows = json!([
                ["application/x-blob", [0, 128, 255, 13, 10]],
                ["application/custom", [0, 128, 255, 13, 10]],
                ["application/x-file", [0, 128, 255, 13, 10]],
                ["application/custom", [0, 128, 255, 13, 10]],
                [
                    "application/x-www-form-urlencoded;charset=UTF-8",
                    "q=%E9%9B%AA+%2B&q=%C3%A9&empty="
                ],
                [true, [["q", "雪 +"], ["q", "é"], ["empty", ""]]]
            ]);
            let expected = rows.as_array().expect("expected rows");
            Value::Array(expected.iter().chain(expected).cloned().collect())
        },
    );
}

#[test]
fn multipart_bodies_round_trip_duplicate_fields_and_boundary_like_file_bytes() {
    observe(
        r#"
(async()=>{
  const url = create("target");
  const token = "----dui-form-boundary";
  const bytes = new Uint8Array([0,255,13,10,45,45,
    ...Array.from(token,c=>c.charCodeAt(0)),13,10,128]);
  const form = new FormData();
  form.append("field","a\rb\nc\r\nd");
  form.append("upload",new File([bytes],"data.bin",{type:"application/x-data"}));
  form.append("field","雪");
  for (const message of [
    new Request(url,{method:"POST",body:form}),
    new Response(form)
  ]) {
    const type = message.headers.get("content-type");
    const boundary = /^multipart\/form-data;\s*boundary="?([^";]+)"?$/i.exec(type)?.[1];
    const wire = new Uint8Array(await message.arrayBuffer());
    const text = new TextDecoder().decode(wire);
    record([!!boundary,boundary !== token,
      text.startsWith("--"+boundary+"\r\n"),
      text.endsWith("--"+boundary+"--\r\n"),
      text.includes("\r\n\r\na\r\nb\r\nc\r\nd\r\n")]);
    const parsed = await new Response(wire,{headers:{"Content-Type":type}}).formData();
    const file = parsed.get("upload");
    const actual = await new Response(file).arrayBuffer();
    record([parsed instanceof FormData,[...parsed.keys()],parsed.getAll("field"),
      file instanceof File,file.name,file.type,file.size,
      bytes.length === actual.byteLength &&
        new Uint8Array(actual).every((byte,i)=>byte === bytes[i])]);
  }
})();"#,
        {
            let rows = json!([
                [true, true, true, true, true],
                [
                    true,
                    ["field", "upload", "field"],
                    ["a\r\nb\r\nc\r\nd", "雪"],
                    true,
                    "data.bin",
                    "application/x-data",
                    30,
                    true
                ]
            ]);
            let expected = rows.as_array().expect("expected rows");
            Value::Array(expected.iter().chain(expected).cloned().collect())
        },
    );
}

#[test]
fn inherited_body_conversion_precedes_later_members_and_ignores_spoofed_tags() {
    observe(
        r#"
(async()=>{
  const url = create("target");
  const calls = [];
  const body = {
    [Symbol.toStringTag]:"URLSearchParams",
    toString(){calls.push("string");return "plain + 雪";}
  };
  const init = Object.create({
    get body(){calls.push("body");return body;},
    get cache(){calls.push("cache");return "default";},
    get headers(){calls.push("headers");return new Headers();},
    get method(){calls.push("method");return "POST";}
  });
  const request = new Request(url,init);
  record([calls.slice(),request.headers.get("content-type"),await request.text()]);
  calls.length = 0;
  const response = new Response(body);
  record([calls.slice(),response.headers.get("content-type"),await response.text()]);
})();"#,
        json!([
            [
                ["body", "string", "cache", "headers", "method"],
                "text/plain;charset=UTF-8",
                "plain + 雪"
            ],
            [["string"], "text/plain;charset=UTF-8", "plain + 雪"]
        ]),
    );
}

#[test]
fn signals_are_brand_checked_before_later_dictionary_getters() {
    observe(
        r#"
(async()=>{
  const url=create("target");
  for(const target of ["/x",url]) {
    let calls=0;
    for(const bad of [{},Object.create(AbortSignal.prototype),0,new Proxy(new AbortController().signal,{})]) {
      try {
        new Request(target,{signal:bad,get window(){calls++;throw Error("late read")}});
        record("accepted");
      } catch(error){record(error instanceof TypeError);}
    }
    const signal=new Request(target,{signal:null}).signal;
    const next=new Request(target,{signal,get window(){calls++;return null;}});
    record([calls, next.signal.aborted, next.signal!==signal]);
  }
  let calls=0;
  const controller=new AbortController();
  const signal=controller.signal;
  for(const key of ["aborted","reason","addEventListener"]) {
    Object.defineProperty(signal,key,{get(){calls++;throw Error(key)}});
  }
  const request=new Request(url,{signal});
  const pending=fetch(request);
  controller.abort("stopped");
  record([await pending.then(()=>"accepted",e=>e),calls,request.signal.aborted]);
})();"#,
        json!([
            true,
            true,
            true,
            true,
            [1, false, true],
            true,
            true,
            true,
            true,
            [1, false, true],
            ["stopped", 0, true]
        ]),
    );
}

#[test]
fn request_signals_use_platform_identity_and_follow_the_actual_abort_steps() {
    observe(
        r#"
(async()=>{
  const url=create("target");
  const frame=document.body.appendChild(document.createElement("iframe")).contentWindow;
  const controller=new AbortController();
  controller.signal.addEventListener("abort",e=>e.stopImmediatePropagation());
  const request=new Request(url,{signal:controller.signal});
  const copy=request.clone();
  const local=new frame.Request(request);
  const signal=request.signal;
  record([signal===request.signal, signal!==copy.signal,signal instanceof AbortSignal,
    local.signal instanceof frame.AbortSignal, copy.signal instanceof AbortSignal]);
  for (const target of [url,"/x"]) {
    let reads=0;
    for(const fake of [Object.assign({},signal),Object.create(signal),
      Object.create(Object.getPrototypeOf(signal),Object.getOwnPropertyDescriptors(signal))]) {
      try {
        new Request(target,{signal:fake,get window(){reads++;throw Error("too late")}});
        record("accepted");
      } catch(e){record(e instanceof TypeError);}
    }
    record(reads);
  }
  const reason={stopped:true};
  controller.signal.dispatchEvent(new Event("abort"));
  record(signal.aborted);
  controller.abort(reason);
  record([signal.aborted,signal.reason===reason,copy.signal.reason===reason,
    local.signal.reason===reason,await fetch(copy).then(()=>false,e=>e===reason)]);
})();"#,
        json!([
            [true, true, true, true, true],
            true,
            true,
            true,
            0,
            true,
            true,
            true,
            0,
            false,
            [true, true, true, true, true]
        ]),
    );
}

#[test]
fn a_writable_stream_signal_can_cancel_an_object_url_request() {
    observe(
        r#"
(async()=>{
  let signal;
  const stream=new WritableStream({ start(controller){signal=controller.signal;} });
  const request=new Request(create("target"),{signal});
  record([signal instanceof AbortSignal,request.signal.aborted]);
  await stream.abort("cancelled");
  record([request.signal.aborted,request.signal.reason]);
})();"#,
        json!([[true, false], [true, "cancelled"]]),
    );
}
