import { test } from "node:test";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { existsSync, mkdtempSync, rmSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { packageScripts } from "./package-viewer-scripts.mjs";

const digest = (value) => createHash("sha256").update(value).digest("hex");
const url = "https://cdn.example/pkg.js?v=1";
const body = 'throw Error("must never execute during packaging")';
const sri = "sha384-" + createHash("sha384").update(body).digest("base64");
const valid =
  "HTTP/2 200\r\nAccess-Control-Allow-Origin: *\r\nContent-Type: text/javascript; charset=utf-8\r\nX-Ignored: private\r\n\r\n";
const script =
  '<script src="' + url + '" crossorigin="anonymous" integrity="' + sri + '"></script>';
function fixture(t) {
  const root = mkdtempSync(join(tmpdir(), "dui-package-"));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const prefix = join(root, digest(url));
  writeFileSync(prefix + ".url", url);
  writeFileSync(prefix + ".headers", valid);
  writeFileSync(prefix + ".body", body);
  const output = join(root, "dui-scripts");
  function page(text) {
    const html = join(root, digest(text) + ".html");
    writeFileSync(html, text);
    return { html, url: "https://example.org/demo/" };
  }
  return { root, prefix, output, page };
}

test("bind exact HTML, share verified bodies and leave unrelated headers out", (t) => {
  const { root, output, page } = fixture(t);
  const first =
    '<script src="/local.js"></script><base href="https://cdn.example/">' +
    '<script src="pkg.js?v=1" crossorigin="anonymous"></script>' +
    script;
  const second = '<template><script src="https://other.example/x"></script></template>' + script;
  const pages = [page(first), page(second)];
  assert.deepEqual(packageScripts(root, output, pages), {
    documents: 2,
    requests: 3,
    withIntegrity: 2,
    distinctUrls: 1,
    files: 3,
  });
  assert.equal(readdirSync(output).length, 3);
  assert.equal(readFileSync(join(output, digest(body) + ".js"), "utf8"), body);
  for (const doc of [first, second]) {
    const text = readFileSync(join(output, digest(doc) + ".json"), "utf8");
    assert.ok(!text.includes("private"));
    const manifest = JSON.parse(text);
    assert.equal(manifest.htmlSha256, digest(doc));
    assert.equal(manifest.responses.length, 1);
    assert.equal(manifest.responses[0].url, url);
    assert.equal(manifest.responses[0].sha256, digest(body));
  }
  assert.throws(() => packageScripts(root, output, pages), { code: "EEXIST" });
  assert.equal(readdirSync(output).length, 3);
});

test("reject uncertain script and response facts before publishing any document", (t) => {
  const { root, output, prefix, page } = fixture(t);
  const ok = page(script);
  for (const bad of [
    script.replace("anonymous", "use-credentials"),
    script.replace("v=1", "v=2"),
    script.replace(sri, "sha384-AQ=="),
    script.replace("src=", "async src="),
    script.replace("src=", "defer src="),
    script.repeat(33),
  ]) {
    assert.throws(() => packageScripts(root, output, [ok, page(bad)]));
    assert.ok(!existsSync(output));
  }
  for (const headers of [
    valid.replace("200", "404"),
    valid.replace("*", "https://example.org"),
    valid.replace("text/javascript", "text/plain"),
    "HTTP/2 302\r\n\r\n" + valid,
    valid.replace("X-Ignored", "Content-Type"),
    valid.replace("X-Ignored", "Set-Cookie"),
    valid.replace("X-Ignored", "Content-Encoding"),
    valid.replace("X-Ignored", "Content-Length"),
    valid.trim(),
  ]) {
    writeFileSync(prefix + ".headers", headers);
    assert.throws(() => packageScripts(root, output, [ok]));
    assert.ok(!existsSync(output));
  }
  writeFileSync(prefix + ".headers", valid);
  writeFileSync(prefix + ".body", "modified");
  assert.throws(() => packageScripts(root, output, [ok]), /integrity-mismatch/);
  writeFileSync(prefix + ".url", "https://other.example");
  assert.throws(() => packageScripts(root, output, [ok]), /URL mismatch/);
});
