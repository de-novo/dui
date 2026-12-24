import assert from "node:assert/strict";
import test from "node:test";
import { requireExecutedScreens } from "./lib/pagesExecutionEvidence.ts";

const source = ["route:/", "route:/#overlay:details"].map((id, i) => ({
  id,
  component: "doc" + i,
  route: id.substring(6),
  location: { file: "index.html", start: i },
}));
function fixture() {
  const files = source.map((_, i) => {
    const sha256 = String(i).repeat(64);
    return { path: "browserless-dom-" + sha256 + ".json", sha256 };
  });
  return {
    screens: structuredClone(source),
    files,
    components: source.map((s, i) => ({
      id: s.component,
      root: { kind: "element", location: { file: files[i]!.path } },
    })),
    diagnostics: source.map((s, i) => ({
      code: i ? "dialog-presentation-unverified" : "browserless-execution",
      message: s.id + (i ? ": executed, unverified" : ": executed"),
      location: s.location,
    })),
  };
}
test("execution evidence counts the overlay separately in either order", () => {
  const model = fixture();
  model.screens.reverse();
  assert.deepEqual(requireExecutedScreens(source, model, "arbitrary"), {
    executed: 2,
    unverified: 1,
  });
});
const mutations: Record<string, (m: ReturnType<typeof fixture>) => void> = {
  dropped: (m) => m.screens.pop(),
  duplicate: (m) => m.screens.push(m.screens[0]!),
  missing: (m) => m.diagnostics.pop(),
  repeated: (m) => m.diagnostics.push(m.diagnostics[0]!),
  misassigned: (m) => (m.diagnostics[0]!.location = m.screens[1]!.location),
  unknown: (m) => (m.diagnostics[0]!.message = "other: executed"),
  swapped: (m) => (m.screens[0]!.component = m.screens[1]!.component),
  fallback: (m) => (m.diagnostics[1]!.code = "execution-failed"),
  static: (m) => (m.components[0]!.root.location.file = "index.html"),
  absent: (m) => m.files.pop(),
  mismatch: (m) => (m.files[0]!.sha256 = m.files[1]!.sha256),
  placeholder: (m) => (m.components[1]!.root.kind = "placeholder"),
};
for (const [name, mutate] of Object.entries(mutations))
  test("rejects " + name + " evidence", () => {
    const m = fixture();
    mutate(m);
    assert.throws(() => requireExecutedScreens(source, m, "future"));
  });

test("a source container requires multiple settled siblings from one registered DOM", () => {
  const model = fixture();
  const child = model.components[0]!.root;
  const wrapper = {
    kind: "element",
    tag: "div",
    role: "container",
    location: source[0]!.location,
    children: [child, structuredClone(child)],
  };
  model.components[0]!.root = wrapper;
  const check = () => requireExecutedScreens(source, model, "unknown");
  assert.equal(check().executed, 2);
  wrapper.location = source[1]!.location;
  assert.throws(check, /misassigned wrapper/);
  wrapper.location = source[0]!.location;
  wrapper.children[1] = model.components[1]!.root;
  assert.throws(check, /mixed wrapper/);
  wrapper.children[1] = { kind: "element", location: { file: "source.html" } };
  assert.throws(check, /mixed wrapper/);
  wrapper.children.pop();
  assert.throws(check, /missing source wrapper/);
});
