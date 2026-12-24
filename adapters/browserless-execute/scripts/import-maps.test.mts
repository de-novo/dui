// The rules of HTML's "import maps", on the pure resolution.
import assert from "node:assert/strict";
import { test } from "node:test";
import { mergeImportMap, parseImportMap, resolveImport } from "./import-maps.mts";

const PAGE = "http://page.test/app/index.html";
const map = (value: object) => parseImportMap(JSON.stringify(value), PAGE);

test("a bare specifier stands for its address, and without one it is an error", () => {
  const imports = map({
    imports: { moment: "/node_modules/moment/index.js", lodash: "./lodash.js" },
  });
  assert.equal(
    resolveImport(imports, "moment", PAGE),
    "http://page.test/node_modules/moment/index.js",
  );
  assert.equal(resolveImport(imports, "lodash", PAGE), "http://page.test/app/lodash.js");
  assert.throws(() => resolveImport(imports, "react", PAGE), TypeError);
  assert.equal(
    resolveImport(imports, "./a.js", "http://page.test/lib/b.js"),
    "http://page.test/lib/a.js",
  );
});

test("a key with a slash stands for everything below it, the longest key first", () => {
  const imports = map({ imports: { "a/": "/1/", "a/b/": "/2/", "a/b/c": "/3.js" } });
  assert.equal(resolveImport(imports, "a/x.js", PAGE), "http://page.test/1/x.js");
  assert.equal(resolveImport(imports, "a/b/x.js", PAGE), "http://page.test/2/x.js");
  assert.equal(resolveImport(imports, "a/b/c", PAGE), "http://page.test/3.js");
  assert.throws(() => resolveImport(imports, "a/../../x.js", PAGE), TypeError);
});

test("an address can stand for another address", () => {
  const imports = map({ imports: { "./old.js": "./new.js", "http://other.test/x.js": "/x.js" } });
  assert.equal(
    resolveImport(imports, "/app/old.js", "http://page.test/z.js"),
    "http://page.test/app/new.js",
  );
  assert.equal(resolveImport(imports, "http://other.test/x.js", PAGE), "http://page.test/x.js");
});

test("a scope holds for the scripts below it, and falls back to the whole map", () => {
  const imports = map({
    imports: { a: "/a-1.js", b: "/b-1.js" },
    scopes: { "/scope2/": { a: "/a-2.js" }, "/scope2/scope3/": { b: "/b-3.js" } },
  });
  assert.equal(
    resolveImport(imports, "a", "http://page.test/scope1/foo.js"),
    "http://page.test/a-1.js",
  );
  assert.equal(
    resolveImport(imports, "a", "http://page.test/scope2/foo.js"),
    "http://page.test/a-2.js",
  );
  assert.equal(
    resolveImport(imports, "b", "http://page.test/scope2/foo.js"),
    "http://page.test/b-1.js",
  );
  assert.equal(
    resolveImport(imports, "b", "http://page.test/scope2/scope3/foo.js"),
    "http://page.test/b-3.js",
  );
});

test("an entry without a usable address blocks its specifier", () => {
  const imports = map({
    imports: { none: null, bare: "other", "folder/": "/no-slash", "": "/empty.js" },
  });
  for (const specifier of ["none", "bare", "folder/x.js"]) {
    assert.throws(() => resolveImport(imports, specifier, PAGE), TypeError);
  }
  assert.equal(imports.imports.has(""), false);
});

test("a later map adds, and does not change what is there", () => {
  const imports = map({ imports: { a: "/a.js" }, scopes: { "/s/": { x: "/x.js" } } });
  mergeImportMap(
    imports,
    map({
      imports: { a: "/late.js", b: "/b.js" },
      scopes: { "/s/": { x: "/late.js", y: "/y.js" } },
    }),
  );
  assert.equal(resolveImport(imports, "a", PAGE), "http://page.test/a.js");
  assert.equal(resolveImport(imports, "b", PAGE), "http://page.test/b.js");
  assert.equal(resolveImport(imports, "x", "http://page.test/s/m.js"), "http://page.test/x.js");
  assert.equal(resolveImport(imports, "y", "http://page.test/s/m.js"), "http://page.test/y.js");
});

test("a text of another shape is no import map", () => {
  assert.throws(() => parseImportMap("{", PAGE), SyntaxError);
  for (const text of ["[]", '{"imports":[]}', '{"scopes":1}', '{"scopes":{"/a/":null}}']) {
    assert.throws(() => parseImportMap(text, PAGE), TypeError);
  }
});
