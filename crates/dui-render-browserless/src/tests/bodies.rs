//! Bytes, metadata and object identity observed through the actual worker.
use super::evaluate;
use serde_json::json;

#[test]
fn stream_chunks() {
    let value = evaluate(
        r#"
    const chunks = async (blob) => {
      const reader = blob.stream().getReader();
      const sizes = [];
      for (let part = await reader.read(); !part.done; part = await reader.read()) sizes.push(part.value.byteLength);
      return sizes;
    };
    const blob = new Blob(['abc', new Uint8Array([100])]);
    const partial = await blob.stream().getReader({ mode: 'byob' }).read(new Uint8Array(2));
    return {
      text: await new Response(blob.stream()).text(),
      again: await new Response(blob.stream()).text(),
      piped: await new Response(new File(['zip'], 'a').stream().pipeThrough(new CompressionStream('gzip'))
        .pipeThrough(new DecompressionStream('gzip'))).text(),
      sliced: await new Response(blob.slice(1, 3).stream()).text(),
      partial: [...partial.value],
      sizes: [await chunks(new Blob([])), await chunks(new Blob([new Uint8Array(150_000)]))],
      is: blob.stream() instanceof ReadableStream,
      illegal: (() => { try { Blob.prototype.stream.call({}); } catch (error) { return error instanceof TypeError; } })(),
    };"#,
    );
    assert_eq!(
        value,
        json!({"text":"abcd","again":"abcd","piped":"zip","sliced":"bc","partial":[97,98],"sizes":[[],[65536,65536,18928]],"is":true,"illegal":true})
    );
}

#[test]
fn multipart_bytes() {
    let value = evaluate(
        r#"const read = async (message) => [message.headers.get("content-type"), await message.text()];
    const form = new FormData();
    form.append('say "hi"\n', 'one\ntwo');
    form.append('file', new File(['h\u00e9'], 'a".txt', { type: 'text/plain' }));
    form.append('blob', new Blob([new Uint8Array([122])]));
    return [await read(new Request('/upload', { method: 'POST', body: form })), await read(new Response(form))];"#,
    );
    let body = [
        "------dui-form-boundary",
        r#"Content-Disposition: form-data; name="say %22hi%22%0D%0A""#,
        "",
        "one\r\ntwo",
        "------dui-form-boundary",
        r#"Content-Disposition: form-data; name="file"; filename="a%22.txt""#,
        "Content-Type: text/plain",
        "",
        "hé",
        "------dui-form-boundary",
        r#"Content-Disposition: form-data; name="blob"; filename="blob""#,
        "Content-Type: application/octet-stream",
        "",
        "z",
        "------dui-form-boundary--",
        "",
    ]
    .join("\r\n");
    let expected = json!(["multipart/form-data; boundary=----dui-form-boundary", body]);
    assert_eq!(value, json!([expected, expected]));
}

#[test]
fn boundary_collision() {
    let value = evaluate(
        r#"
    const form = new FormData();
    form.append('a', 'x----dui-form-boundary-x');
    const response = new Response(form);
    const type = response.headers.get('content-type');
    return [type, [...await response.formData()], await new Response(new FormData()).text()];"#,
    );
    assert_eq!(
        value,
        json!([
            "multipart/form-data; boundary=----dui-form-boundary--",
            [["a", "x----dui-form-boundary-x"]],
            "------dui-form-boundary--\r\n"
        ])
    );
}

#[test]
fn content_types() {
    let value = evaluate(
        r#"const read = async (message) => [message.headers.get("content-type"), await message.text()];
    return [
      await read(new Response(new Blob(['b'], { type: 'x/y' }))),
      await read(new Response(new Blob(['c']))),
      await read(new Request('/x', { method: 'POST', body: new URLSearchParams('a=1&b=2') })),
      await read(new Request('/x', { method: 'POST', body: new Blob(['d'], { type: 'x/y' }), headers: { 'content-type': 'z/z' } })),
      await read(new Response('text')),
      new Response('').constructor === Response && new Request('/x').constructor === Request,
    ];"#,
    );
    assert_eq!(
        value,
        json!([
            ["x/y", "b"],
            [null, "c"],
            ["application/x-www-form-urlencoded;charset=UTF-8", "a=1&b=2"],
            ["z/z", "d"],
            ["text/plain;charset=UTF-8", "text"],
            true
        ])
    );
}

#[test]
fn realm_and_body_reuse() {
    let value = evaluate(
        r#"
    const form = new FormData();
    form.append('text', 'one');
    form.append('file', new File(['h\u00e9'], 'a.txt', { type: 'text/plain' }));
    const blob = await new Response('abc', { headers: { 'content-type': 'x/y' } }).blob();
    const sent = await new Request('/x', { method: 'POST', body: 'def' }).blob();
    const read = await new Response(form).formData();
    const file = read.get('file');
    const again = new FormData();
    again.append('blob', blob);
    const used = new Response('');
    await used.text();
    return {
      blobs: [blob instanceof Blob, blob.type, blob.size, await blob.text(), sent instanceof Blob, sent.type],
      form: [read instanceof FormData, read.get('text'), file instanceof File, file.name, file.type, await file.text()],
      reused: again.get('blob') instanceof File,
      failures: [await used.blob().catch((error) => error.name), await new Response('x').formData().catch((error) => error.name)],
      names: [Response.prototype.blob.name, Request.prototype.formData.name, Response.prototype.blob.length],
    };"#,
    );
    assert_eq!(
        value,
        json!({"blobs":[true,"x/y",3,"abc",true,"text/plain;charset=utf-8"],"form":[true,"one",true,"a.txt","text/plain","hé"],"reused":true,"failures":["TypeError","TypeError"],"names":["blob","formData",0]})
    );
}
