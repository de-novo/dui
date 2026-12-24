// The versioned source model (docs/en/source-model.md, #353): the reference model of
// fixtures/source-model validates against schemas/source-model.v1.schema.json, bad shapes
// are rejected, and the Rust reader's own rules (references, order, style values) pass
// their tests. Needs no browser.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { Ajv2020 } from "ajv/dist/2020.js";

const root = resolve(import.meta.dirname, "..");
const readJson = (path: string): unknown => JSON.parse(readFileSync(join(root, path), "utf8"));

// `strictRequired` is off because the schema lists `kind` as required next to `oneOf`
// branches that define it; every other strict check stays on.
const ajv = new Ajv2020({ allErrors: true, strict: true, strictRequired: false });
const validate = ajv.compile(readJson("schemas/source-model.v1.schema.json") as object);

type Json = Record<string, any>;
const reference = (): Json => readJson("fixtures/source-model/model.json") as Json;

const ok = validate(reference());
assert.ok(ok, `reference model: ${ajv.errorsText(validate.errors, { separator: "\n" })}`);

// Static document resources use the same provenance as executed resources.
const stylesheet = {
  url: "https://example.org/style.css",
  finalUrl: "https://example.org/style.css",
  kind: "stylesheet",
  sha256: "a".repeat(64),
  bytes: 42,
  fetchedAt: "2026-01-01T00:00:00Z",
  asset: "remote-" + "a".repeat(64),
};
const withResources = (remoteResources: unknown) => ({
  ...reference(),
  documentStyle: { externalStylesheets: [stylesheet.url], remoteResources },
});
assert.ok(validate(withResources([stylesheet])));
for (const invalid of [
  stylesheet,
  [{ ...stylesheet, bytes: -1 }],
  [{ ...stylesheet, asset: "local.css" }],
  [{ ...stylesheet, kind: "script" }],
  [{ ...stylesheet, privatePath: "local" }],
  [{}],
]) {
  assert.equal(validate(withResources(invalid)), false);
}

const pageSource = { file: "index.html", css: "p {}", offset: { byte: 0, line: 1, column: 1 } };
const group = { documents: ["index.html"], order: [0] };
const withPages = (sources: unknown[], groups: unknown[]) => ({
  ...reference(),
  documentStyle: { pageStyles: { sources, groups } },
});
assert.ok(validate(withPages([pageSource], [group])));
assert.ok(validate(withPages([{ file: "site.css", css: "" }], [group])));
assert.equal(
  validate(withPages([{ ...pageSource, offset: { ...pageSource.offset, line: 0 } }], [group])),
  false,
);
for (const invalid of [
  { ...group, order: [-1] },
  { ...group, order: Array(257).fill(0) },
  { ...group, documents: [] },
  { ...group, unknown: true },
]) {
  assert.equal(validate(withPages([pageSource], [invalid])), false);
}

const condition = ajv.getSchema(
  "https://github.com/de-novo/dui/blob/main/schemas/source-model.v1.schema.json#/$defs/builtCssContainerCondition",
);
assert.ok(condition);
const width = { type: "width", maxWidth: { value: 7.5, unit: "rem" }, maxWidthExclusive: true };
const query = { type: "not", query: width };
const logic = {
  type: "or",
  queries: [
    query,
    { type: "and", queries: [width, { type: "unsupported", reason: "orientation" }] },
  ],
};
assert.ok(condition({ query: "(width < 7.5rem)", logic: width }));
assert.ok(condition({ query: "nested", logic }));
for (const invalid of [
  { ...width, maxWidth: "7.5rem" },
  { ...width, query },
  { type: "not" },
  { type: "unsupported" },
  { type: "and", queries: [{ type: "not", query: { type: "invalid" } }] },
  { type: "or", queries: width },
]) {
  assert.equal(condition({ query: "invalid", logic: invalid }), false);
}

// Shapes the schema must reject. The Rust reader rejects the same ones (reader_rejects_bad_shapes).
const rejected: [string, (model: Json) => void][] = [
  ["schema version", (m) => (m.schemaVersion = 2)],
  ["unknown field", (m) => (m.generatedAt = 0)],
  ["missing files", (m) => delete m.files],
  ["uppercase color", (m) => (m.tokens[0].value.value = "#1D4ED8")],
  ["unknown style property", (m) => (m.components[0].root.style[0].property = "unknownStyleProbe")],
  ["unknown node kind", (m) => (m.components[0].root.kind = "view")],
  ["absolute path", (m) => (m.files[0].path = "/src/App.tsx")],
  ["parent path", (m) => (m.files[0].path = "../App.tsx")],
  ["bad hash", (m) => (m.files[0].sha256 = "abc")],
  ["zero line", (m) => (m.screens[0].location.line = 0)],
  ["empty enum", (m) => (m.components[0].slots[1].type.values = [])],
  ["route without slash", (m) => (m.screens[1].route = "settings")],
  ["token without location or package", (m) => delete m.tokens[4].package],
];
for (const [name, mutate] of rejected) {
  const model = reference();
  mutate(model);
  assert.equal(validate(model), false, `schema accepted ${name}`);
}

// Rules only the reader checks: the schema accepts these, the Rust tests reject them.
const readerOnly: [string, (model: Json) => void][] = [
  ["unsorted components", (m) => m.components.reverse()],
  ["dangling slot", (m) => (m.components[0].root.children[2].on.slot = "src/Missing.tsx#X.y")],
  ["wrong keyword", (m) => (m.components[0].root.style[0].value.value = "diagonal")],
];
for (const [name, mutate] of readerOnly) {
  const model = reference();
  mutate(model);
  assert.equal(validate(model), true, `schema should leave ${name} to the reader`);
}

// Additive v1 shapes: old readers still see the unresolved fallback while new readers
// can use document typography and typed viewport/clamp refinements.
const evolved = reference();
evolved.documentStyle = {
  root: {
    style: [
      {
        property: "fontSize",
        value: { kind: "length", value: 62.5, unit: "percent" },
        from: {
          syntax: "class",
          text: "font-size: 62.5%;",
          location: evolved.components[0].root.location,
        },
      },
    ],
  },
};
evolved.components[0].root.style = [
  {
    property: "width",
    value: {
      kind: "unresolved",
      text: "width: clamp(60px, 12vw, 150px);",
      reason: "Viewport or clamp length is only available as a typed refinement",
      refinement: {
        kind: "clamp",
        min: { value: 60, unit: "px" },
        preferred: { value: 12, unit: "vw" },
        max: { value: 150, unit: "px" },
      },
    },
    from: {
      syntax: "class",
      text: "width: clamp(60px, 12vw, 150px);",
      location: evolved.components[0].root.location,
    },
  },
];
assert.equal(validate(evolved), true, JSON.stringify(validate.errors));

// The additive v1 gap shapes: new properties, `sp`, ordered tracks and
// transforms, layer, element roles, and the four motion triggers/easing values.
const additive = reference();
const at = additive.components[0].root.location;
const target = additive.components[0].root.id;
const source = { syntax: "modifier", text: "additive fixture", location: at };
const declaration = (property: string, value: unknown) => ({ property, value, from: source });
const length = (value: number, unit: string) => ({ kind: "length", value, unit });
additive.components[0].root.role = "container";
const spacing = {
  cssProperty: "outline-width",
  syntax: "stylesheet",
  text: "outline-width: var(--gap)",
  affectsPaint: true,
  affectsLayout: true,
  location: at,
};
additive.components[0].root.unmodeledStyle = [spacing, { ...spacing, substitutedValue: "2px" }];
// A path arc names its flag `largeArc`, as the Rust writer writes it.
const arc = (flag: string) => ({
  kind: "clipShape",
  clips: [
    {
      shape: {
        path: {
          segments: [
            { kind: "move", x: 0, y: 10 },
            { kind: "arc", rx: 10, ry: 10, rotation: 0, [flag]: true, sweep: true, x: 20, y: 10 },
            { kind: "close" },
          ],
        },
      },
    },
  ],
});
additive.components[0].root.style.push(
  declaration("clipShape", arc("largeArc")),
  declaration("backgroundClip", { kind: "keyword", value: "padding-box" }),
  declaration("overflowY", { kind: "keyword", value: "scroll" }),
  declaration("writingDirection", { kind: "keyword", value: "rtl" }),
  declaration("boxSizing", { kind: "keyword", value: "border-box" }),
  declaration("gridAutoFlow", { kind: "keyword", value: "column" }),
  declaration("gridAutoColumns", { kind: "tracks", tracks: ["min-content"] }),
  declaration("gridAutoRows", { kind: "tracks", tracks: ["auto", { value: 24, unit: "px" }] }),
  declaration("gridTemplateColumns", {
    kind: "tracks",
    tracks: [
      { value: 120, unit: "px" },
      { fr: 1 },
      "auto",
      "min-content",
      "max-content",
      { min: { value: 10, unit: "sp" }, max: { fr: 2 } },
    ],
  }),
  declaration("gridTemplateRows", { kind: "tracks", tracks: [{ min: "auto", max: { fr: 1 } }] }),
  declaration("gridTemplateAreas", {
    kind: "gridAreas",
    rows: [
      [null, "scrollbar-y"],
      ["scrollbar-x", null],
    ],
  }),
  declaration("gridColumnStart", { kind: "gridLine", name: "scrollbar-y" }),
  declaration("gridColumnEnd", { kind: "gridLine", name: "scrollbar-y", index: -1 }),
  declaration("gridColumnSpan", { kind: "number", value: 2 }),
  declaration("gridRowStart", { kind: "gridLine", name: "scrollbar-y", span: true, index: 2 }),
  declaration("gridRowEnd", { kind: "keyword", value: "auto" }),
  declaration("gridRowSpan", { kind: "number", value: 1 }),
  declaration("transform", {
    kind: "transforms",
    operations: [
      { translate: { x: { value: 2, unit: "sp" }, y: { value: 4, unit: "px" } } },
      { scale: { x: 1, y: 1.5 } },
      { rotate: { degrees: 15 } },
    ],
  }),
  declaration("transformOriginX", length(50, "percent")),
  declaration("transformOriginY", length(8, "sp")),
  declaration("isolation", { kind: "keyword", value: "isolate" }),
  declaration("fontOpticalSize", { kind: "keyword", value: "auto" }),
  declaration("fontFeatures", {
    kind: "fontFeatures",
    settings: [
      { tag: "liga", value: 0 },
      { tag: "tnum", value: 1 },
    ],
  }),
  declaration("fontVariationAxes", {
    kind: "fontVariationAxes",
    axes: [
      { tag: "opsz", value: 14, origin: "optical-sizing" },
      { tag: "wght", value: 650, origin: "font-matching" },
    ],
  }),
  declaration("lineSpacing", length(1.5, "sp")),
  declaration("tableLayout", { kind: "keyword", value: "fixed" }),
  declaration("borderSpacing", {
    kind: "borderSpacing",
    horizontal: { kind: "dimension", value: 2, unit: "px" },
    vertical: { kind: "dimension", value: 4, unit: "px" },
  }),
  declaration("justifyItems", { kind: "keyword", value: "center" }),
  declaration("justifySelf", { kind: "keyword", value: "auto" }),
  declaration("alignSelf", { kind: "keyword", value: "end" }),
  declaration("alignContent", { kind: "keyword", value: "spaceBetween" }),
);
additive.components[0].root.children.push({
  kind: "layer",
  id: `${target}/layer`,
  style: [declaration("isolation", { kind: "keyword", value: "isolate" })],
  from: { syntax: "modifier", text: "padding(8)", location: at },
  children: [
    { kind: "element", id: `${target}/layer/box`, tag: "div", role: "button", location: at },
  ],
  location: at,
});
const motion = (id: string, trigger: unknown, easing: unknown) => ({
  id,
  target,
  property: "width",
  trigger,
  from: length(10, "px"),
  to: length(20, "sp"),
  durationMs: 300,
  delayMs: 25,
  easing,
  iterations: 2,
  reducedMotion: { kind: "replacement", value: length(20, "px") },
  location: at,
});
const state = additive.components[0].root.children.find((node: Json) => node.kind === "branch").on;
additive.motion = [
  motion("motion-01-gesture", { kind: "gesture" }, { kind: "linear" }),
  motion("motion-02-presence", { kind: "presence", phase: "enter" }, { kind: "ease" }),
  motion("motion-03-scroll", { kind: "scroll" }, { kind: "ease-in" }),
  motion("motion-04-state", { kind: "state", condition: { expr: state } }, { kind: "ease-out" }),
  motion("motion-05-curve", { kind: "presence", phase: "exit" }, { kind: "ease-in-out" }),
  motion("motion-06-bezier", { kind: "gesture" }, { kind: "cubicBezier", points: [0.2, 0, 0, 1] }),
];
const zeroDigest = "0".repeat(64);
const ancestryParent = additive.components[0].root;
const ancestryChild = additive.components[0].root.children[0];
additive.documentAncestry = [
  {
    identity: "build-element-mapping",
    app: ".",
    route: "/",
    initialState: "default",
    output: "dist/index.html",
    documentSha256: zeroDigest,
    build: {
      idSha256: zeroDigest,
      mappingSha256: zeroDigest,
      inputs: [{ path: additive.files[0].path, sha256: additive.files[0].sha256 }],
    },
    parent: { element: ancestryParent.id, document: "/html[1]/body[1]" },
    child: { element: ancestryChild.id, document: "/html[1]/body[1]/main[1]" },
    sourceInstancePath: [ancestryParent.id, ancestryChild.id],
    documentPath: ["/html[1]/body[1]", "/html[1]/body[1]/main[1]"],
  },
];
ancestryChild.omittedComponentAncestors = [
  {
    id: "boundary-package#Alpha",
    tag: "Alpha",
    module: "boundary-package",
    location: at,
  },
];
assert.equal(validate(additive), true, JSON.stringify(validate.errors));

for (const role of [
  "container",
  "text",
  "image",
  "button",
  "textField",
  "list",
  "listItem",
  "scroll",
  "link",
]) {
  const model = reference();
  model.components[0].root.role = role;
  assert.equal(validate(model), true, `schema rejected role ${role}`);
}

const additiveRejected: [string, (model: Json) => void][] = [
  ...[123, "x".repeat(513)].map((value): [string, (model: Json) => void] => [
    "invalid spacing substitution",
    (m) => {
      m.components[0].root.unmodeledStyle = [{ ...spacing, substitutedValue: value }];
    },
  ]),
  [
    "unknown evidence field",
    (m) => {
      m.components[0].root.unmodeledStyle = [{ ...spacing, unknown: true }];
    },
  ],
  ["unknown role", (m) => (m.components[0].root.role = "field")],
  [
    "layer with two children",
    (m) => {
      m.components[0].root.children.push({
        kind: "layer",
        id: "x#layer",
        from: { syntax: "modifier", text: "x", location: at },
        children: [
          { kind: "placeholder", id: "x#a", reason: "x", location: at },
          { kind: "placeholder", id: "x#b", reason: "x", location: at },
        ],
        location: at,
      });
    },
  ],
  [
    "unknown trigger",
    (m) => {
      m.motion = [{ ...structuredClone(additive.motion[0]), trigger: { kind: "hover" } }];
    },
  ],
  [
    "unknown easing",
    (m) => {
      m.motion = [{ ...structuredClone(additive.motion[0]), easing: { kind: "spring" } }];
    },
  ],
  [
    "stretch past the whole length",
    (m) => {
      m.components[0].root.style[0] = declaration("filter", {
        kind: "filters",
        operations: [{ kind: "edgeStretch", x: 0, y: 1.5 }],
      });
    },
  ],
  [
    "empty tracks",
    (m) => {
      m.components[0].root.style[0] = declaration("gridTemplateColumns", {
        kind: "tracks",
        tracks: [],
      });
    },
  ],
  [
    "unknown track keyword",
    (m) => {
      m.components[0].root.style[0] = declaration("gridTemplateColumns", {
        kind: "tracks",
        tracks: ["fit-content"],
      });
    },
  ],
  [
    "snake-case arc flag",
    (m) => {
      m.components[0].root.style[0] = declaration("clipShape", arc("large_arc"));
    },
  ],
  [
    "unknown transform operation",
    (m) => {
      m.components[0].root.style[0] = declaration("transform", {
        kind: "transforms",
        operations: [{ fold: { x: 1, y: 2 } }],
      });
    },
  ],
  [
    "empty transforms",
    (m) => {
      m.components[0].root.style[0] = declaration("transform", {
        kind: "transforms",
        operations: [],
      });
    },
  ],
  [
    "unknown document ancestry identity",
    (m) => {
      m.documentAncestry = structuredClone(additive.documentAncestry);
      m.documentAncestry[0].identity = "tag-shape";
    },
  ],
  [
    "document ancestry parent path input",
    (m) => {
      m.documentAncestry = structuredClone(additive.documentAncestry);
      m.documentAncestry[0].build.inputs[0].path = "../src/App.tsx";
    },
  ],
  [
    "document ancestry xpath leading zero",
    (m) => {
      m.documentAncestry = structuredClone(additive.documentAncestry);
      m.documentAncestry[0].child.document = "/html[1]/body[01]";
    },
  ],
  [
    "omitted ancestor without module",
    (m) => {
      m.components[0].root.children[0].omittedComponentAncestors = structuredClone(
        additive.components[0].root.children[0].omittedComponentAncestors,
      );
      delete m.components[0].root.children[0].omittedComponentAncestors[0].module;
    },
  ],
];
for (const [name, mutate] of additiveRejected) {
  const model = reference();
  mutate(model);
  assert.equal(validate(model), false, `schema accepted ${name}`);
}

execFileSync("cargo", ["test", "--locked", "--quiet", "-p", "dui-core", "source_model"], {
  cwd: root,
  stdio: ["ignore", "inherit", "inherit"],
});

console.log(
  JSON.stringify({
    ok: true,
    schemaRejects: rejected.length,
    additiveRejects: additiveRejected.length,
    readerOnly: readerOnly.length,
  }),
);
