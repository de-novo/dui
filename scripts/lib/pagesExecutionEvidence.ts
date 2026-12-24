import assert from "node:assert/strict";

type Screen = {
  id: string;
  component: string;
  route?: string;
  routeTemplate?: string;
  location: unknown;
};
type Node = {
  kind: string;
  location?: { file: string };
  tag?: string;
  role?: string;
  children?: Node[];
};
type Archive = {
  screens: Screen[];
  files: { path: string; sha256: string }[];
  components: { id: string; root: Node }[];
  diagnostics?: { code: string; message: string; location?: unknown }[];
};

// Validate the public model boundary without changing CLI fallback behavior.
export function requireExecutedScreens(source: Screen[], model: Archive, label: string) {
  const expected = new Map(source.map((s) => [s.id, s]));
  assert(source.length && source.length === expected.size, label + " invalid source IDs");
  const roots = new Map(model.components.map((c) => [c.id, c.root]));
  assert.equal(roots.size, model.components.length, label + " duplicate component");
  const outcomes = new Map<string, boolean>();
  for (const d of model.diagnostics ?? []) {
    const match =
      /^(.+): (executed|executed, unverified|execution unavailable or failed, static fallback)$/.exec(
        d.message,
      );
    assert(d.code !== "execution-failed", label + " static fallback " + d.message);
    if (!match) {
      assert(d.code !== "browserless-execution", label + " malformed execution status");
      continue;
    }
    const id = match[1]!;
    const screen = expected.get(id);
    assert(screen && !outcomes.has(id), label + " unexpected or duplicate outcome " + id);
    assert.deepEqual(d.location, screen.location, label + " misassigned outcome " + id);
    const unverified = match[2] === "executed, unverified";
    assert(
      unverified
        ? d.code.trim() && d.code !== "browserless-execution"
        : match[2] === "executed" && d.code === "browserless-execution",
      label + " invalid outcome " + id,
    );
    outcomes.set(id, unverified);
  }
  const files = new Map(model.files.map((f) => [f.path, f.sha256]));
  assert.equal(files.size, model.files.length, label + " duplicate file");
  for (const s of model.screens) {
    const original = expected.get(s.id);
    assert(original && expected.delete(s.id), label + " unexpected or duplicate screen " + s.id);
    assert.deepEqual(
      [s.component, s.route, s.routeTemplate, s.location],
      [original.component, original.route, original.routeTemplate, original.location],
      label + " misassigned screen " + s.id,
    );
    assert(outcomes.has(s.id), label + " missing execution " + s.id);
    const root = roots.get(s.component);
    assert(root?.kind === "element", label + " missing rendered element " + s.id);
    let file = root.location?.file ?? "";
    // Fragment expansion wraps the settled siblings in a source-owned container.
    // A single unrelated DOM node in a static tree cannot establish execution.
    if (!file.startsWith("browserless-dom-")) {
      assert(
        root.tag === "div" &&
          root.role === "container" &&
          file &&
          root.children &&
          root.children.length >= 2,
        label + " missing source wrapper " + s.id,
      );
      assert.deepEqual(root.location, original.location, label + " misassigned wrapper " + s.id);
      file = root.children[0]!.location?.file ?? "";
      assert(
        root.children.every((child) => child.kind === "element" && child.location?.file === file),
        label + " mixed wrapper evidence " + s.id,
      );
    }
    const digest = /^browserless-dom-([a-f0-9]{64})\.json$/.exec(file)?.[1];
    assert(digest && files.get(file) === digest, label + " missing browserless root " + s.id);
  }
  assert.equal(expected.size, 0, label + " dropped IDs " + [...expected.keys()].join(", "));
  return { executed: outcomes.size, unverified: [...outcomes.values()].filter(Boolean).length };
}
