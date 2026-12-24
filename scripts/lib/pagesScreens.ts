import assert from "node:assert/strict";

type Model = {
  screens: {
    id: string;
    name: string;
    route?: string;
    routeTemplate?: string;
    component: string;
  }[];
  components: { id: string; root: { kind: string; location?: { file: string } } }[];
  diagnostics?: { code: string; message: string }[];
};

export function screenRecords(model: Model) {
  const roots = new Map(model.components.map((c) => [c.id, c.root]));
  assert.equal(roots.size, model.components.length, "Duplicate component IDs");
  assert.equal(
    new Set(model.screens.map((s) => s.id)).size,
    model.screens.length,
    "Duplicate screen IDs",
  );
  return model.screens.map((s) => {
    const root = roots.get(s.component);
    assert(root && s.id && s.component, "Missing component for " + s.id);
    const route = s.route ?? s.routeTemplate ?? s.name;
    assert(route, "Missing screen label for " + s.id);
    const unverified = model.diagnostics?.find(
      (d) => d.message === s.id + ": executed, unverified",
    );
    const fallback = model.diagnostics?.some(
      (d) =>
        d.code === "execution-failed" &&
        d.message.replace(/ \([a-z][a-z0-9-]*\)$/, "") ===
          s.id + ": execution unavailable or failed, static fallback",
    );
    const executed = model.diagnostics?.some(
      (d) => d.code === "browserless-execution" && d.message === s.id + ": executed",
    );
    return {
      id: s.id,
      component: s.component,
      route,
      name: s.name,
      kind: root.kind,
      provenance: fallback
        ? "static fallback"
        : unverified
          ? "executed, unverified: " + unverified.code
          : executed
            ? "executed"
            : /^browserless-dom(?:-[a-f0-9]+)?\.json$/.test(root.location?.file ?? "")
              ? "browserless DOM, verification unknown"
              : "static or unverified",
    };
  });
}
export type Screen = ReturnType<typeof screenRecords>[number];

// GPUI joins companions by ID and keeps the primary model's card order.
// Its select command resolves a route or name before trying an integer.
export function screenPlan(primary: Screen[], variant: Screen[]) {
  const byId = new Map(variant.map((s) => [s.id, s]));
  assert.equal(byId.size, primary.length, "Viewport screen count mismatch");
  return primary.map((screen, index) => {
    const other = byId.get(screen.id);
    assert(
      other && other.component === screen.component && other.route === screen.route,
      "Viewport mismatch for " + screen.id,
    );
    const value = "+" + index;
    assert(
      !primary.some((s) => s.route === value || s.name === value),
      "Ambiguous card index " + value,
    );
    return { ...other, index, value };
  });
}

export type SelectedFrame = {
  selected?: number;
  selection?: { route: string; error?: string };
  selectedBounds?: number[];
  railWidth: number;
  inspectorOpen: boolean;
};
export function bodyClip(
  state: SelectedFrame,
  screen: Screen & { index: number },
  width: number,
  height: number,
) {
  assert.equal(state.selected, screen.index, "Wrong card for " + screen.id);
  assert.equal(state.selection?.route, screen.route, "Wrong route for " + screen.id);
  assert(!state.selection?.error, screen.id + " frame error: " + state.selection?.error);
  assert(
    state.selectedBounds?.length === 4 && state.selectedBounds.every(Number.isFinite),
    "Missing bounds for " + screen.id,
  );
  const [x, y, w, h] = state.selectedBounds as [number, number, number, number];
  // Exclude GPUI's title, rail, tools, inspector, rounded shell and selection stroke.
  const mobile = width < 760;
  assert(!mobile || !state.inspectorOpen, "Mobile inspector covers selected body");
  // GPUI caps the corner radius at 9px and paints a 2px selection stroke.
  // Its inner arc reaches 9 - 7/sqrt(2) = 4.06px along the diagonal.
  // Leave another pixel for antialiasing without clipping small first lines.
  const inset = 6;
  const left = Math.ceil(Math.max(x + inset, mobile ? 0 : state.railWidth + 70));
  const top = Math.ceil(Math.max(y + inset, 60));
  const right = Math.floor(Math.min(x + w - inset, width - (state.inspectorOpen ? 358 : 10)));
  const bottom = Math.floor(Math.min(y + h - inset, height - (mobile ? 60 : 10)));
  assert(right - left >= 16 && bottom - top >= 16, "No visible body for " + screen.id);
  return { x: left, y: top, width: right - left, height: bottom - top, scale: 1 };
}

// Serialized for use in the verification page. Count local transitions, not
// unique colors, so a smooth gradient alone cannot pass as screen content.
export function hasBodyDetail(data: Uint8ClampedArray, width: number) {
  let edges = 0;
  for (let i = 4; i < data.length; i += 4) {
    if ((i / 4) % width === 0) continue;
    for (let c = 0; c < 3; c++)
      if (Math.abs(data[i + c]! - data[i + c - 4]!) >= 16) {
        if (++edges >= 16) return true;
        break;
      }
  }
  return false;
}

export function assertGraphScreens(
  graph: { nodes?: unknown[] },
  screens: { id: string }[],
  label: string,
) {
  const ids = (graph.nodes ?? []).flatMap((node) => {
    if (!node || typeof node !== "object" || !("kind" in node) || node.kind !== "screen") return [];
    assert("id" in node && typeof node.id === "string", label + " missing graph screen ID");
    return [node.id];
  });
  assert.equal(new Set(ids).size, ids.length, label + " duplicate graph screen ID");
  assert.deepEqual(
    ids.sort(),
    screens.map((s) => s.id).sort(),
    label + " graph/model screen ID mismatch",
  );
}
