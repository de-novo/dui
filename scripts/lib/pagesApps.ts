import assert from "node:assert/strict";

type Node = {
  kind: string;
  tag?: string;
  children?: Node[];
  parts?: { kind: string; value?: string }[];
};

export type HeadingModel = {
  screens?: { route?: string; component: string }[];
  components?: { id: string; root?: Node }[];
};

type Element = {
  children?: Element[];
  parts?: { kind: string; value?: string }[];
  location?: { file: string };
  props?: Record<string, { value?: string }>;
};

// Regression evidence for the pinned fixture. Only inspect the root GPUI loads,
// since the static slots also contain every integration name.
export function verifyApps(model: HeadingModel, name: string) {
  const screens = model.screens ?? [];
  assert.equal(screens.length, 12, name);
  const roots = new Map(model.components?.map((c) => [c.id, c.root as Element | undefined]));
  for (const screen of screens) {
    const root = roots.get(screen.component);
    assert(
      root?.location?.file.startsWith("browserless-dom-"),
      name + " static fallback " + screen.route,
    );
  }
  const apps = screens.find((s) => s.route === "/apps");
  assert(apps, name + " missing /apps");
  const text: string[] = [];
  const filters: string[] = [];
  function visit(node: Element) {
    if (node.props?.role?.value === "combobox")
      filters.push(node.props["aria-expanded"]?.value ?? "");
    for (const part of node.parts ?? [])
      if (part.kind === "literal" && part.value) text.push(part.value);
    node.children?.forEach(visit);
  }
  visit(roots.get(apps.component)!);
  assert.deepEqual(filters, ["false", "false"], name + " /apps filters");
  assert(text.includes("Here's a list of your apps for the integration!"), name + " /apps intro");
  assert.equal(
    text.filter((t) => t === "Connect" || t === "Connected").length,
    15,
    name + " /apps integrations",
  );
}
