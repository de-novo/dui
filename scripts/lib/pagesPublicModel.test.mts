import assert from "node:assert/strict";
import test from "node:test";
import { assertPublicModel, preparePublicModel } from "./pagesPublicModel.ts";

test("Pages keeps inert script identities across arms and templates", () => {
  const script = {
    tag: "SCRIPT",
    id: "s",
    props: { src: "local.js" },
    propSources: { src: "local.js" },
    children: [{ text: "payload" }],
  };
  const model = {
    arms: [{ template: script }],
    diagnostics: [{ code: "unverified" }],
    props: { title: "title", dangerouslySetInnerHTML: { __html: "payload" } },
  };
  assert.throws(() => assertPublicModel(model));
  preparePublicModel(model);
  assertPublicModel(model);
  assert.deepEqual(model, {
    arms: [{ template: { tag: "SCRIPT", id: "s" } }],
    diagnostics: [{ code: "unverified" }],
    props: { title: "title" },
  });
});
test("Pages rejects residual script data, runtime inputs and private paths", () => {
  for (const key of ["propSources", "props", "attributes", "text", "children"])
    assert.throws(() => assertPublicModel([{ tag: "script", [key]: {} }]));
  for (const item of [
    { executedDocument: {} },
    { bootstrapJs: "code" },
    { artifactRoot: "local" },
    { routeShells: {} },
    { __html: "code" },
    "file:///local",
    "/tmp/run",
    "<script src='x'>",
    "asset /build/home/a",
  ])
    assert.throws(() => assertPublicModel({ nested: [item] }, ["/build/home"]));
});

test("capture code preserves a literal script tag through JSON round trips", () => {
  const capture = { cells: [{ renderTree: [{ tag: "code", text: "<script>", attributes: {} }] }] };
  const original = JSON.stringify(capture);
  assertPublicModel(capture);
  assert.equal(JSON.stringify(capture), original);
  assertPublicModel(JSON.parse(original));
  assert.throws(() => assertPublicModel(capture, ["script"]));
});

test("only the exact token in captured code text is inert", () => {
  for (const node of [
    { tag: "script", text: "<script>" },
    { tag: "div", text: "<script>" },
    { tag: "code", text: "<script>run()</script>" },
    { tag: "code", text: "<script src='local.js'>" },
    { tag: "code", text: "<script>", attributes: { title: "<script>" } },
    { tag: "code", text: "<script>", children: [{ tag: "script", props: { src: "local.js" } }] },
    { tag: "code", text: "/tmp/private" },
  ])
    assert.throws(() => assertPublicModel({ cells: [{ renderTree: [node] }] }));
  assert.throws(() => assertPublicModel({ tag: "code", text: "<script>" }));
  assert.throws(
    () =>
      assertPublicModel({
        cells: [
          {
            renderTree: [
              { tag: "code", text: "<script>", attributes: { "/private/key": "/tmp/secret" } },
            ],
          },
        ],
      }),
    { message: "Private path or script in Pages model at $.cells[].renderTree[].attributes.*" },
  );
});

test("source and expanded models preserve only a complete literal code example", () => {
  const part = { kind: "literal", value: "<script>" };
  const text = { kind: "text", parts: [part] };
  const code = { kind: "element", tag: "code", children: [text] };
  const model = (node: unknown) => ({
    components: [{ root: { kind: "fragment", children: [node] } }],
  });
  const example = model(code);
  const original = JSON.stringify(example);
  preparePublicModel(example);
  assertPublicModel(example);
  assert.equal(JSON.stringify(example), original);
  assertPublicModel(JSON.parse(original));
  assert.throws(() => assertPublicModel(example, ["script"]));
  for (const node of [
    { ...code, kind: "instance" },
    { ...code, tag: "div" },
    { ...code, tag: "script" },
    { ...code, props: { title: "<script>" } },
    { ...code, props: { src: "/tmp/secret" } },
    { ...code, children: [text, text] },
    { ...code, children: [[text]] },
    { ...code, children: [{ ...text, kind: "expression" }] },
    { ...code, children: [{ ...text, parts: [part, { kind: "literal", value: "run()" }] }] },
    { ...code, children: [{ ...text, parts: [{ ...part, kind: "binding" }] }] },
    { ...code, children: [{ ...text, parts: [{ ...part, value: "<script>run()</script>" }] }] },
    { ...code, children: [{ ...text, parts: [{ ...part, value: "file:///private" }] }] },
    { kind: "element", tag: "div", props: { code } },
  ])
    assert.throws(() => assertPublicModel(model(node)));
});
