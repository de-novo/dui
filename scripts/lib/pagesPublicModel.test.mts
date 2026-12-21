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
