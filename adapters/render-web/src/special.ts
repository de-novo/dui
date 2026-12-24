import type { Cell, Json } from "./cells.js";
import {
  BASELINE_STAGE,
  REFERENCE_STAGE,
  TARGET_STAGE,
  VIEWS,
  baseModel,
  boxScene,
  color,
  decl,
  keyword,
  length,
  listScene,
  overflowScene,
  prepareScene,
  sceneArtifacts,
  sceneHtml,
  textScene,
  type SceneDecl,
  type SceneNode,
} from "./fixturelib.js";

const LOCATION = { file: "src/Fixture.tsx", line: 1, column: 1, start: 0, end: 1 };
const BLUE = "#0000ff";
const RED = "#ff0000";

function clone<T>(value: T): T {
  return JSON.parse(JSON.stringify(value)) as T;
}

function findTarget(node: SceneNode): SceneNode | undefined {
  if (node.target) return node;
  for (const child of node.children ?? []) {
    const found = findTarget(child);
    if (found) return found;
  }
  return undefined;
}

function standardViews(
  model: Json,
  referenceHtml: (view: { width: number; height: number }) => string,
  baselineHtml: string,
  assertions: (active: boolean) => Json[],
  actions: Json[] = [],
  activeForView: (view: { width: number; height: number }) => boolean = () => true,
  input: Json = { fontScale: 1.5 },
): Json[] {
  return VIEWS.map((view) => {
    const active = activeForView(view);
    return {
      width: view.width,
      height: view.height,
      targetStage: TARGET_STAGE,
      referenceStage: REFERENCE_STAGE,
      baselineStage: BASELINE_STAGE,
      input,
      referenceHtml: referenceHtml(view),
      baselineHtml,
      actions,
      assertions: assertions(active),
    };
  });
}

function equalAndPixel(hex: string): Json[] {
  return [
    { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
    { type: "pixel", x: 70, y: 45, color: hex, tolerance: 2 },
  ];
}

/** Cells of a length in percent where the property has no base for a percentage. */
export const PERCENT_WITHOUT_BASE =
  /^style\.(border(Top|Right|Bottom|Left)?Width|backdropBlur|shadow(X|Y|Blur|Spread)|elevation)=length:percent$/;

/** A box whose declared value the adapter cannot draw: it shows the labelled placeholder. */
function placeholderCell(cell: Cell, value: Json, scene: SceneNode): { model: Json; spec: Json } {
  const prepared = prepareScene(scene, decl(cell.property ?? "width", value));
  const artifacts = sceneArtifacts(prepared, VIEWS[0]);
  return {
    model: artifacts.model,
    spec: {
      cell: cell.id,
      input: prepared.input,
      views: standardViews(
        artifacts.model,
        () => "",
        "",
        () => [
          { type: "rectColor", color: "#d97706" },
          { type: "rectColor", color: "#fff7ed" },
        ],
      ),
    },
  };
}

function unresolvedCell(cell: Cell): { model: Json; spec: Json } {
  // For the outline properties the unresolved fixture carries the exact `auto` value
  // the cascade produces: the platform focus-ring appearance and accent color are
  // unproven, so `auto` must stay unresolved rather than be guessed (CSS Basic User
  // Interface 4 §4.3-4.4). Cells that carry their own unresolved value (such as the
  // decoration thickness keywords) keep it; the outline fallback only applies when the
  // cell does not name a value of its own.
  const autoReasons: Record<string, string> = {
    outlineStyle:
      "outline-style auto draws the platform-dependent focus ring whose appearance is not proven",
    outlineColor:
      "outline-color auto computes to currentColor unless outline-style is auto; the platform accent color is not proven",
  };
  const cellValue = cell.value?.kind === "unresolved" ? cell.value : undefined;
  const autoReason = autoReasons[cell.property ?? ""];
  const value = {
    kind: "unresolved",
    text: cellValue?.text ?? (autoReason ? "auto" : `${cell.property}: unresolved fixture`),
    reason: cellValue?.reason ?? autoReason ?? "cell fixture",
    ...(cellValue?.refinement ? { refinement: cellValue.refinement } : {}),
  };
  const scene = ["listStyleType", "listStylePosition", "listStyleImage"].includes(
    cell.property ?? "",
  )
    ? listScene()
    : cell.property === "textDecorationThickness"
      ? textScene([decl("textDecorationLine", keyword("underline"))])
      : boxScene();
  return placeholderCell(cell, value, scene);
}

const TEXT_DECORATION_LONGHANDS = new Set([
  "textDecorationLine",
  "textDecorationStyle",
  "textDecorationColor",
  "textDecorationThickness",
]);

function decorationDecl(property: string, value: Json, shorthand: string): SceneDecl {
  return { property, value, source: `text-decoration:${shorthand};` };
}

function decorationThickness(keywordValue: string, shorthand: string): SceneDecl {
  return decorationDecl(
    "textDecorationThickness",
    {
      kind: "unresolved",
      text: keywordValue,
      reason:
        keywordValue === "auto"
          ? "text-decoration-thickness auto requires user-agent or font metrics to choose a thickness"
          : "text-decoration-thickness from-font requires first-available-font underline metrics",
      refinement: { kind: "keyword", value: keywordValue },
    },
    shorthand,
  );
}

function withoutDecorationLonghands(scene: SceneNode): SceneNode {
  const target = findTarget(scene);
  if (target) {
    target.style = (target.style ?? []).filter(
      (entry) => !TEXT_DECORATION_LONGHANDS.has(entry.property),
    );
  }
  return scene;
}

function decorationInputCell(cell: Cell): { model: Json; spec: Json } | undefined {
  const form = cell.name;
  const shorthand =
    form === "full"
      ? "underline overline wavy #0080ff 0.125em"
      : form === "line-only"
        ? "underline"
        : form === "none"
          ? "none"
          : undefined;
  if (!shorthand) return undefined;
  const declarations =
    form === "full"
      ? [
          decorationDecl("textDecorationLine", keyword("underline overline"), shorthand),
          decorationDecl("textDecorationStyle", keyword("wavy"), shorthand),
          decorationDecl("textDecorationColor", color("#0080ff"), shorthand),
          decorationDecl("textDecorationThickness", length(0.125, "em"), shorthand),
        ]
      : [
          decorationDecl(
            "textDecorationLine",
            keyword(form === "none" ? "none" : "underline"),
            shorthand,
          ),
          decorationDecl("textDecorationStyle", keyword("solid"), shorthand),
          decorationDecl("textDecorationColor", color("#111111"), shorthand),
          decorationThickness("auto", shorthand),
        ];
  const scene = textScene();
  const target = findTarget(scene);
  if (!target) throw new Error("text decoration input scene has no target");
  target.style = [...(target.style ?? []), ...declarations];
  const model = baseModel(scene);
  const referenceScene = withoutDecorationLonghands(clone(scene));
  const referenceTarget = findTarget(referenceScene);
  referenceTarget?.style?.push(decl("textDecoration", keyword(shorthand)));
  const baselineScene = withoutDecorationLonghands(clone(scene));
  if (form === "none") {
    findTarget(baselineScene)?.style?.push(decl("textDecorationLine", keyword("underline")));
  }
  const baselineHtml = sceneHtml(baselineScene, [], VIEWS[0]);
  return {
    model,
    spec: {
      cell: cell.id,
      input: { fontScale: 1.5, unresolvedLabels: false },
      views: standardViews(
        model,
        (view) => sceneHtml(referenceScene, [], view),
        baselineHtml,
        () => [
          { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
          { type: "regionsDiffer", reference: REFERENCE_STAGE, baseline: BASELINE_STAGE },
        ],
        [],
        () => true,
        { fontScale: 1.5, unresolvedLabels: false },
      ),
    },
  };
}

function whenCell(cell: Cell): { model: Json; spec: Json } {
  const kind = cell.id.slice("when.".length);
  const slotId = "src/Fixture.tsx#enabled";
  const condition =
    kind === "minWidth"
      ? { minWidth: { value: 500, unit: "px" } }
      : kind === "maxWidth"
        ? { maxWidth: { value: 500, unit: "px" } }
        : kind === "interaction"
          ? { interaction: "hover" }
          : kind === "colorScheme"
            ? { colorScheme: "dark" }
            : { expr: { kind: "slot", slot: slotId }, equals: true };
  const targetTag = kind === "interaction" ? "button" : "div";
  const base = boxScene({
    targetTag,
    targetStyle: [decl("background", color(RED))],
  });
  const prepared = prepareScene(
    base,
    decl("background", color(BLUE), condition),
    [],
    kind === "colorScheme" ? { colorScheme: "dark" } : {},
  );
  const artifacts = sceneArtifacts(prepared, VIEWS[0]);
  const model = artifacts.model;
  if (kind === "expr") {
    model.components[0].slots = [
      {
        id: slotId,
        name: "enabled",
        kind: "local",
        type: { kind: "boolean" },
        initial: { kind: "literal", value: true },
        origin: "syntax",
        location: LOCATION,
      },
    ];
  }
  const activeScene = clone(prepared.scene);
  const activeTarget = findTarget(activeScene);
  const final = activeTarget?.style?.at(-1);
  if (final) delete final.when;
  const inactiveScene = clone(prepared.scene);
  findTarget(inactiveScene)?.style?.pop();
  const inactiveHtml = sceneHtml(inactiveScene, prepared.tokens, VIEWS[0]);
  const activeForView =
    kind === "minWidth"
      ? (view: { width: number }) => view.width >= 500
      : kind === "maxWidth"
        ? (view: { width: number }) => view.width <= 500
        : () => true;
  const actions =
    kind === "interaction"
      ? [{ type: "mouseMove", x: 10, y: 15 }]
      : kind === "colorScheme"
        ? [{ type: "setEmulatedMedia", name: "prefers-color-scheme", value: "dark" }]
        : [];
  return {
    model,
    spec: {
      cell: cell.id,
      input: prepared.input,
      views: standardViews(
        model,
        (view) =>
          sceneHtml(activeForView(view) ? activeScene : inactiveScene, prepared.tokens, view),
        inactiveHtml,
        (active) => equalAndPixel(active ? BLUE : RED),
        actions,
        activeForView,
        prepared.input,
      ),
    },
  };
}

function roleScene(role: string): SceneNode {
  if (role === "text")
    return boxScene({ targetRole: role, targetTag: "div", targetText: "Role text" });
  if (role === "image") {
    const scene = boxScene({ targetRole: role, targetTag: "div", targetText: undefined });
    const target = findTarget(scene);
    if (target) {
      const svg =
        "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='80' height='50'%3E%3Crect width='80' height='50' fill='%230000ff'/%3E%3C/svg%3E";
      target.props = {
        src: svg,
        assetSrc: svg,
        alt: "",
      };
      target.children = [];
    }
    return scene;
  }
  if (role === "textField") {
    const scene = boxScene({ targetRole: role, targetTag: "div", targetText: undefined });
    const target = findTarget(scene);
    if (target) {
      target.props = { value: "Ag" };
      target.children = [];
    }
    return scene;
  }
  if (role === "list") {
    const scene = boxScene({ targetRole: role, targetTag: "div", targetText: undefined });
    const target = findTarget(scene);
    if (target) {
      target.children = [
        { id: "item-a", tag: "div", text: "one" },
        { id: "item-b", tag: "div", text: "two" },
      ];
    }
    return scene;
  }
  if (role === "listItem") {
    return {
      id: "root",
      tag: "div",
      role: "list",
      style: [
        decl("width", length(160)),
        decl("height", length(100)),
        decl("fontSize", length(20)),
        decl("fontFamily", keyword("serif")),
      ],
      children: [
        {
          id: "target",
          tag: "div",
          role: "listItem",
          target: true,
          text: "List item",
          style: [decl("background", color("#dddddd")), decl("width", length(100))],
        },
      ],
    };
  }
  if (role === "scroll") {
    const scene = overflowScene([decl("overflowY", keyword("scroll"))]);
    const target = findTarget(scene);
    if (target) {
      target.role = "scroll";
      target.tag = "span";
    }
    return scene;
  }
  if (role === "link") {
    const scene = boxScene({ targetRole: role, targetTag: "div", targetText: "Link text" });
    const target = findTarget(scene);
    if (target) target.props = { href: "https://example.invalid/" };
    return scene;
  }
  return boxScene({ targetRole: role, targetTag: role === "container" ? "span" : "div" });
}

function roleCell(cell: Cell): { model: Json; spec: Json } {
  const role = cell.id.slice("role.".length);
  const scene = roleScene(role);
  const input: Json =
    role === "image"
      ? { fontScale: 1.5, assetBaseUrl: "https://fixture.invalid/" }
      : { fontScale: 1.5 };
  const prepared = { scene, tokens: [], input };
  const model = baseModel(scene);
  const baselineScene = clone(scene);
  const target = findTarget(baselineScene);
  if (target) delete target.role;
  const baseline = sceneHtml(baselineScene, [], VIEWS[0]);
  return {
    model,
    spec: {
      cell: cell.id,
      input: prepared.input,
      views: standardViews(
        model,
        (view) => sceneHtml(scene, [], view),
        baseline,
        () => [
          { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
        ],
        [],
        () => true,
        prepared.input,
      ),
    },
  };
}

function layerStyleSource(text: string): Json {
  return { syntax: "inline", text, location: LOCATION };
}

function layerDecl(property: string, value: Json): Json {
  return { property, value, from: layerStyleSource(`${property}: fixture`) };
}

function layerCell(cell: Cell): { model: Json; spec: Json } {
  const layer = (id: string, style: Json[], child: Json) => ({
    kind: "layer",
    id,
    location: LOCATION,
    style,
    from: layerStyleSource("layer fixture"),
    children: [child],
  });
  const child = {
    kind: "element",
    id: "child",
    tag: "div",
    location: LOCATION,
    style: [
      { property: "width", value: length(20) },
      { property: "height", value: length(20) },
      { property: "background", color: undefined, value: color("#0000ff") },
    ].map(({ property, value }) => layerDecl(property, value)),
    props: {},
    children: [],
  };
  const outerStyle = [layerDecl("paddingTop", length(10)), layerDecl("paddingStart", length(10))];
  const innerStyle = [
    layerDecl("background", color("#ff0000")),
    layerDecl("width", length(40)),
    layerDecl("height", length(40)),
  ];
  const rootLayer = layer("outer", outerStyle, layer("inner", innerStyle, child));
  const root = {
    kind: "element",
    id: "root",
    tag: "div",
    location: LOCATION,
    style: [
      layerDecl("width", length(160)),
      layerDecl("height", length(100)),
      layerDecl("background", color("#ffffff")),
    ],
    props: {},
    children: [rootLayer],
  };
  const model = baseModel({ id: "unused", tag: "div" });
  model.components[0].root = root;
  const correct = `<div style="width: 160px; height: 100px; background-color: #ffffff"><div style="padding-top: 10px; padding-left: 10px"><div style="background-color: #ff0000; width: 40px; height: 40px"><div style="width: 20px; height: 20px; background-color: #0000ff"></div></div></div></div>`;
  const reversed = `<div style="width: 160px; height: 100px; background-color: #ffffff"><div style="background-color: #ff0000; width: 40px; height: 40px"><div style="padding-top: 10px; padding-left: 10px"><div style="width: 20px; height: 20px; background-color: #0000ff"></div></div></div></div>`;
  return {
    model,
    spec: {
      cell: cell.id,
      input: { fontScale: 1.5 },
      views: standardViews(
        model,
        () => correct,
        reversed,
        () => [
          { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
        ],
      ),
    },
  };
}

function cubicBezier(x1: number, y1: number, x2: number, y2: number, x: number): number {
  const sample = (t: number) => {
    const u = 1 - t;
    return {
      x: 3 * u * u * t * x1 + 3 * u * t * t * x2 + t * t * t,
      y: 3 * u * u * t * y1 + 3 * u * t * t * y2 + t * t * t,
    };
  };
  let low = 0;
  let high = 1;
  let t = x;
  for (let index = 0; index < 40; index += 1) {
    t = (low + high) / 2;
    if (sample(t).x < x) low = t;
    else high = t;
  }
  return sample(t).y;
}

function easingProgress(easing: any, time: number, duration: number): number {
  const x = time / duration;
  if ((typeof easing === "string" ? easing : easing.kind) === "linear") return x;
  const curves: Record<string, [number, number, number, number]> = {
    ease: [0.25, 0.1, 0.25, 1],
    "ease-in": [0.42, 0, 1, 1],
    "ease-out": [0, 0, 0.58, 1],
    "ease-in-out": [0.42, 0, 0.58, 1],
  };
  const name = typeof easing === "string" ? easing : easing.kind;
  const curve = easing.kind === "cubicBezier" ? easing.points : curves[name];
  return cubicBezier(curve[0], curve[1], curve[2], curve[3], x);
}

function motionCell(cell: Cell): { model: Json; spec: Json } {
  const isTrigger = cell.id.startsWith("motion.trigger.");
  const triggerKind = isTrigger ? cell.id.slice("motion.trigger.".length) : "presence";
  const easing = isTrigger ? "linear" : cell.id.slice("motion.easing.".length);
  const scene = boxScene({
    targetText: "",
    child: false,
    targetStyle: [
      decl("width", length(20)),
      decl("height", length(30)),
      decl("background", color(BLUE)),
    ],
  });
  if (triggerKind === "scroll") {
    const target = findTarget(scene);
    target?.style?.push(decl("overflowY", keyword("scroll")));
    target?.children?.push({ id: "tall", tag: "div", style: [decl("height", length(120))] });
  }
  const model = baseModel(scene);
  const trigger =
    triggerKind === "state"
      ? { kind: "state", condition: { interaction: "hover" } }
      : triggerKind === "presence"
        ? { kind: "presence", phase: "enter" }
        : { kind: triggerKind };
  model.motion = [
    {
      id: "motion-cell",
      target: "target",
      property: "width",
      trigger,
      from: length(20),
      to: length(100),
      durationMs: 1000,
      easing:
        easing === "cubicBezier"
          ? { kind: "cubicBezier", points: [0.2, 0, 0, 1] }
          : { kind: easing },
      location: LOCATION,
    },
  ];
  const time = 500;
  const easingValue = model.motion[0].easing;
  const progress = easingProgress(easingValue, time, 1000);
  const expectedWidth = 20 + 80 * progress;
  const referenceScene = clone(scene);
  const target = findTarget(referenceScene);
  if (target) {
    target.style = (target.style ?? []).filter((entry) => entry.property !== "width");
    target.style.push(decl("width", length(expectedWidth)));
  }
  const baseline = sceneHtml(scene, [], VIEWS[0]);
  const actions: Json[] = [];
  if (triggerKind === "state") actions.push({ type: "mouseMove", x: 10, y: 15 });
  if (triggerKind === "gesture")
    actions.push({ type: "mouseDown", x: 10, y: 15 }, { type: "mouseUp", x: 10, y: 15 });
  if (triggerKind === "scroll")
    actions.push(
      {
        type: "evaluate",
        expression: "document.querySelector('[data-dui-node=\\\"target\\\"]').scrollTop = 20",
      },
      { type: "waitFrame" },
    );
  actions.push({ type: "setMotionTime", id: "motion-cell", time });
  return {
    model,
    spec: {
      cell: cell.id,
      input: { fontScale: 1.5 },
      views: standardViews(
        model,
        (view) => sceneHtml(referenceScene, [], view),
        baseline,
        () => [
          { type: "regionEqual", target: TARGET_STAGE, reference: REFERENCE_STAGE, tolerance: 2 },
        ],
        actions,
      ),
    },
  };
}

export function buildSpecialCell(
  cell: Cell,
): { model: Json; spec: Json; mapping: string } | undefined {
  if (PERCENT_WITHOUT_BASE.test(cell.id))
    return {
      ...placeholderCell(cell, { kind: "length", value: 30, unit: "percent" }, boxScene()),
      mapping:
        "adapter reports a percentage the property has no base for and draws a labelled placeholder",
    };
  if (cell.group === "style" && cell.value?.kind === "unresolved") {
    return {
      ...unresolvedCell(cell),
      mapping: "adapter draws an explicit labelled unresolved placeholder",
    };
  }
  if (cell.group === "input") {
    const built = decorationInputCell(cell);
    if (built) {
      return {
        ...built,
        mapping:
          "CSS input decomposes the text-decoration shorthand into modeled longhands; the adapter paints those longhands and leaves font-dependent thickness unresolved",
      };
    }
  }
  if (cell.group === "when")
    return {
      ...whenCell(cell),
      mapping:
        "adapter evaluates the source-model condition and applies the declaration only when it holds",
    };
  if (cell.group === "role")
    return {
      ...roleCell(cell),
      mapping: "adapter maps the neutral role to the corresponding standard HTML element",
    };
  if (cell.group === "node")
    return {
      ...layerCell(cell),
      mapping: "adapter renders nested layer nodes as nested boxes in model order",
    };
  if (cell.group === "motion.trigger" || cell.group === "motion.easing") {
    return {
      ...motionCell(cell),
      mapping:
        "adapter implements the motion trigger with Web Animations and fixture-controlled animation time",
    };
  }
  return undefined;
}
