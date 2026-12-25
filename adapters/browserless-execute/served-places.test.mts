// The place in the project's source that a development build keeps for an element.
import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { test } from "node:test";
import { open, serve } from "./test-support/served-page.mts";

type Node = {
  attributes?: { id?: string };
  provenance?: { original?: object; generated?: object };
  children?: Node[];
};

function find(node: Node, id: string): Node | undefined {
  if (node.attributes?.id === id) return node;
  for (const child of node.children ?? []) {
    const found = find(child, id);
    if (found) return found;
  }
  return undefined;
}

test("an element is where the developer wrote it, or the component of a library around it", async (context) => {
  const project = realpathSync(mkdtempSync(path.join(tmpdir(), "dui-places-")));
  context.after(() => rmSync(project, { recursive: true }));
  mkdirSync(path.join(project, "src"));
  writeFileSync(path.join(project, "src/App.tsx"), "");
  // The second line of the script is line 5, column 3 of the file it was made of.
  const map = { version: 3, sources: ["App.tsx"], names: [], mappings: ";AAIE" };
  const server = await serve(context, {
    "/": [
      "text/html",
      '<!doctype html><p id="own"></p><p id="sibling"></p><p id="library"></p><p id="svelte"></p><script type="module" src="/src/App.tsx"></script>',
    ],
    "/src/App.tsx": [
      "text/javascript",
      `const jsx = () => Error("react-stack-top-frame");
function App() { return jsx(); }
const at = (id, fields) => Object.assign(document.getElementById(id), fields);
document.body.append(...[...document.querySelectorAll('p')].map((p) => {
  const made = document.createElement('p'); made.id = p.id; p.remove(); return made;
}));
const own = { _debugStack: App(), _debugOwner: null };
at("own", { __reactFiber$1: own });
at("sibling", { __reactFiber$1: { ...own } });
at("library", { __reactFiber$1: { _debugStack: "Error\\n at lib.js:1:1", _debugOwner: own } });
at("svelte", { __svelte_meta: { loc: { file: "src/App.svelte", line: 3, column: 4 } } });
//# sourceMappingURL=data:application/json;base64,${Buffer.from(JSON.stringify(map)).toString("base64")}`,
    ],
  });
  const page = open(context, server.origin, false, {}, ["--project-root", project]);
  await page.ended;
  const { tree } = page.result() as { tree: Node };
  const original = (id: string) => find(tree, id)?.provenance?.original;
  const file = path.join(project, "src/App.tsx");
  assert.deepEqual(original("own"), { file, line: 5, column: 3 });
  assert.deepEqual(original("sibling"), original("own"));
  assert.deepEqual(original("library"), { file, line: 5, column: 3 });
  assert.deepEqual(original("svelte"), {
    file: path.join(project, "src/App.svelte"),
    line: 3,
    column: 5,
  });
});

test("an element that only a script names is at the script's address, the same in every run", async (context) => {
  // Regression: the place was the temporary file of the run, so no two runs gave the same model.
  const server = await serve(context, {
    "/": ["text/html", '<!doctype html><script type="module" src="/lib/toast.js"></script>'],
    "/lib/toast.js": [
      "text/javascript",
      "const made = document.createElement('p');\nmade.id = 'toast';\ndocument.body.append(made);",
    ],
  });
  const page = open(context, server.origin, false);
  await page.ended;
  const { tree } = page.result() as { tree: Node };
  assert.deepEqual(find(tree, "toast")?.provenance?.generated, {
    file: "/lib/toast.js",
    line: 1,
    column: 23,
  });
});
