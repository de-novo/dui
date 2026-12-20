import assert from "node:assert/strict";
import { test } from "node:test";
import { restoreElementScroll } from "../../../adapters/render-web/src/element-scroll.ts";
import {
  createDomModelRenderer,
  drawModel,
  safeModelElementTag,
  type Model,
  type ModelNode,
} from "../src/features/model/modelDocument.ts";

function escapeHtml(text: string): string {
  return text.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function escapeAttr(text: string): string {
  return escapeHtml(text).replaceAll('"', "&quot;");
}

function camelToKebab(name: string): string {
  return name.replace(/[A-Z]/g, (ch) => "-" + ch.toLowerCase());
}

class FakeFragment {
  children: (FakeElement | string)[] = [];
  append(...nodes: (FakeElement | FakeFragment | string)[]) {
    for (const node of nodes) {
      if (node instanceof FakeFragment) this.children.push(...node.children);
      else this.children.push(node);
    }
  }
}

class FakeStyle {
  private entries = new Map<string, string>();
  setProperty(key: string, value: string) {
    this.entries.set(key, value);
  }
  removeProperty(key: string) {
    const value = this.entries.get(key) ?? "";
    this.entries.delete(key);
    return value;
  }
  getPropertyValue(key: string) {
    return this.entries.get(key) ?? "";
  }
  toCssText(): string {
    return [...this.entries.entries()].map(([k, v]) => `${k}:${v}`).join(";");
  }
}

function makeStyleProxy(backing: FakeStyle): Record<string, unknown> {
  return new Proxy(backing, {
    get(target, prop, receiver) {
      if (prop in target) return Reflect.get(target, prop, receiver);
      if (typeof prop === "string") return target.getPropertyValue(camelToKebab(prop));
      return undefined;
    },
    set(target, prop, value) {
      if (typeof prop === "string" && typeof value === "string") {
        target.setProperty(camelToKebab(prop), value);
        return true;
      }
      return false;
    },
  }) as unknown as Record<string, unknown>;
}

const voidTags = new Set(["meta", "br", "hr", "img", "input"]);

class FakeElement {
  tagName: string;
  attrs = new Map<string, string>();
  classes = new Set<string>();
  children: (FakeElement | string)[] = [];
  private styleBacking = new FakeStyle();
  style = makeStyleProxy(this.styleBacking);
  dataset: Record<string, string>;
  classList = {
    add: (...names: string[]) => {
      for (const name of names) if (name) this.classes.add(name);
    },
  };
  tabIndex = 0;

  constructor(tag: string) {
    this.tagName = tag;
    this.dataset = new Proxy<Record<string, string>>(
      {},
      {
        set: (_target, prop, value) => {
          if (typeof prop === "string") {
            this.attrs.set("data-" + camelToKebab(prop), String(value));
            return true;
          }
          return false;
        },
        get: (_target, prop) =>
          typeof prop === "string" ? this.attrs.get("data-" + camelToKebab(prop)) : undefined,
      },
    );
  }

  get className() {
    return [...this.classes].join(" ");
  }
  set className(value: string) {
    this.classes = new Set(value.split(/\s+/).filter(Boolean));
  }
  get httpEquiv() {
    return this.attrs.get("http-equiv") ?? "";
  }
  set httpEquiv(value: string) {
    this.attrs.set("http-equiv", value);
  }
  get content() {
    return this.attrs.get("content") ?? "";
  }
  set content(value: string) {
    this.attrs.set("content", value);
  }
  get src() {
    return this.attrs.get("src") ?? "";
  }
  set src(value: string) {
    this.attrs.set("src", value);
  }
  get textContent(): string {
    return this.children.map((c) => (typeof c === "string" ? c : c.textContent)).join("");
  }
  set textContent(value: string) {
    this.children = value ? [value] : [];
  }

  getAttribute(name: string) {
    return this.attrs.get(name) ?? null;
  }

  setAttribute(name: string, value: string) {
    if (name === "class") this.className = value;
    else this.attrs.set(name, value);
  }

  append(...nodes: (FakeElement | FakeFragment | string)[]) {
    for (const node of nodes) {
      if (node instanceof FakeFragment) this.children.push(...node.children);
      else this.children.push(node);
    }
  }

  get innerHTML(): string {
    return this.children
      .map((child) => {
        if (typeof child === "string") {
          return this.tagName === "style" ? child : escapeHtml(child);
        }
        return child.outerHTML;
      })
      .join("");
  }

  get outerHTML(): string {
    const attrs = new Map(this.attrs);
    if (this.classes.size) attrs.set("class", [...this.classes].join(" "));
    const styleText = this.styleBacking.toCssText();
    if (styleText) attrs.set("style", styleText);
    const attrStr = [...attrs.entries()].map(([k, v]) => ` ${k}="${escapeAttr(v)}"`).join("");
    if (voidTags.has(this.tagName)) return `<${this.tagName}${attrStr}>`;
    return `<${this.tagName}${attrStr}>${this.innerHTML}</${this.tagName}>`;
  }
}

class FakeImageElement extends FakeElement {}
class FakeInputElement extends FakeElement {}
class FakeButtonElement extends FakeElement {}

function createFakeDocument() {
  const html = new FakeElement("html");
  const head = new FakeElement("head");
  const body = new FakeElement("body");
  html.append(head, body);
  return {
    documentElement: html,
    head,
    body,
    createElement(tag: string) {
      if (tag === "img") return new FakeImageElement(tag);
      if (tag === "input") return new FakeInputElement(tag);
      if (tag === "button") return new FakeButtonElement(tag);
      return new FakeElement(tag);
    },
    createElementNS(_ns: string, tag: string) {
      return new FakeElement(tag);
    },
    createDocumentFragment() {
      return new FakeFragment();
    },
  };
}

function withMockDom<T>(fn: () => T): T {
  const g = globalThis as Record<string, unknown>;
  const saved = {
    document: g.document,
    getComputedStyle: g.getComputedStyle,
    CSS: g.CSS,
    HTMLImageElement: g.HTMLImageElement,
    HTMLInputElement: g.HTMLInputElement,
    HTMLButtonElement: g.HTMLButtonElement,
  };
  g.document = {
    documentElement: new FakeElement("html"),
    implementation: { createHTMLDocument: () => createFakeDocument() },
  };
  g.getComputedStyle = () => ({ fontSize: "16px" });
  g.CSS = { supports: () => true };
  g.HTMLImageElement = FakeImageElement;
  g.HTMLInputElement = FakeInputElement;
  g.HTMLButtonElement = FakeButtonElement;
  try {
    return fn();
  } finally {
    for (const [key, value] of Object.entries(saved)) {
      if (value === undefined) delete g[key];
      else g[key] = value;
    }
  }
}

function modelWithRoot(root: ModelNode, documentStyle?: Model["documentStyle"]): Model {
  return {
    schemaVersion: 1,
    documentStyle: { colorScheme: "light", ...documentStyle },
    components: [{ id: "src/Page.tsx#Page", name: "Page", root }],
  };
}

test("both documents replay recorded text on a canvas with a live font environment", () => {
  const model = modelWithRoot({
    id: "series",
    kind: "element",
    tag: "canvas",
    props: {
      "data-dui-canvas-status": { kind: "literal", value: "recorded" },
      "data-dui-canvas-frame": {
        kind: "literal",
        value: { version: 1, width: 80, height: 40, commands: [["fillText", "March", 4, 16]] },
      },
    },
  });
  const calls: unknown[][] = [];
  withMockDom(() => {
    Object.assign(document, {
      createElement(tag: string) {
        assert.equal(tag, "canvas");
        return {
          getContext: () => ({
            fillText(...args: unknown[]) {
              calls.push(args);
            },
          }),
          toDataURL: () => "data:image/png;base64,test",
        };
      },
    });
    drawModel(model, "src/Page.tsx#Page", { width: 390 });
  });
  assert.deepEqual(calls, [
    ["March", 4, 16],
    ["March", 4, 16],
  ]);
});

test("both documents replay an empty recorded frame as transparent image data", () => {
  const model = modelWithRoot({
    id: "empty-canvas",
    kind: "element",
    tag: "canvas",
    props: {
      "data-dui-canvas-status": { kind: "literal", value: "recorded" },
      "data-dui-canvas-frame": {
        kind: "literal",
        value: { version: 1, width: 80, height: 40, commands: [] },
      },
    },
  });
  let replayed = 0;
  const rendered = withMockDom(() => {
    Object.assign(document, {
      createElement(tag: string) {
        assert.equal(tag, "canvas");
        replayed += 1;
        return {
          width: 0,
          height: 0,
          getContext: () => ({}),
          toDataURL: () => "data:image/png;base64,transparent",
        };
      },
    });
    return drawModel(model, "src/Page.tsx#Page", { width: 390 });
  });
  assert.equal(replayed, 2);
  for (const markup of [rendered.markup, rendered.html]) {
    assert.match(markup, /<img[^>]*data:image\/png;base64,transparent/);
    assert.doesNotMatch(markup, /<[^>]+class="[^"]*dui-placeholder/);
  }
});

test("safeModelElementTag maps body to a safe div container and rejects document and unknown tags", () => {
  assert.equal(safeModelElementTag("body"), "div");
  for (const safe of [
    "header",
    "nav",
    "main",
    "section",
    "article",
    "table",
    "thead",
    "tbody",
    "tr",
    "th",
    "td",
    "dialog",
    "footer",
    "div",
    "p",
    "a",
  ]) {
    assert.equal(safeModelElementTag(safe), safe);
  }
  for (const rejected of [
    "html",
    "head",
    "script",
    "style",
    "iframe",
    "object",
    "embed",
    "meta",
    "link",
    "base",
    "canvas",
    "x-widget",
    "CustomCard",
    "BODY",
    "",
    undefined,
  ]) {
    assert.equal(safeModelElementTag(rejected), undefined, String(rejected));
  }
});

test("modeled body root preserves children, styles, and props as a safe div in iframe and shadow markup", () => {
  const model = modelWithRoot({
    id: "Page@0",
    kind: "element",
    tag: "body",
    props: { "data-page": { kind: "literal", value: "examples" } },
    style: [
      {
        property: "background",
        value: { kind: "color", value: "#0b0b0e" },
        from: { text: "background-color: #0b0b0e;" },
      },
      {
        property: "color",
        value: { kind: "color", value: "#f4f4f6" },
        from: { text: "color: #f4f4f6;" },
      },
    ],
    children: [
      {
        id: "Page@0.0",
        kind: "element",
        tag: "header",
        children: [{ id: "Page@0.0.0", kind: "text", parts: [{ kind: "literal", value: "Nav" }] }],
      },
      {
        id: "Page@0.1",
        kind: "element",
        tag: "main",
        children: [
          {
            id: "Page@0.1.0",
            kind: "element",
            tag: "h1",
            children: [
              {
                id: "Page@0.1.0.0",
                kind: "text",
                parts: [{ kind: "literal", value: "Real-world examples" }],
              },
            ],
          },
        ],
      },
      {
        id: "Page@0.2",
        kind: "element",
        tag: "footer",
        children: [{ id: "Page@0.2.0", kind: "text", parts: [{ kind: "literal", value: "End" }] }],
      },
    ],
  });

  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  assert.deepEqual(result.unresolved, []);
  assert.doesNotMatch(result.markup, /\[body\]/);
  assert.doesNotMatch(result.html, /\[body\]/);
  assert.doesNotMatch(result.markup, /<body\b/i);
  assert.match(result.markup, /<div class="dui-document-body"><div data-model-node="Page@0"/);
  assert.match(result.markup, /data-page="examples"/);
  assert.match(result.markup, /<header data-model-node="Page@0\.0">Nav<\/header>/);
  assert.match(result.markup, /<h1 data-model-node="Page@0\.1\.0">Real-world examples<\/h1>/);
  assert.match(result.markup, /<footer data-model-node="Page@0\.2">End<\/footer>/);
  // Iframe html has exactly one outer <body> with margin:0 and the modeled body as an inner <div>.
  assert.equal((result.html.match(/<body\b/gi) ?? []).length, 1);
  assert.match(result.html, /body\{margin:0\}/);
  assert.match(result.html, /<body><div data-model-node="Page@0"/);
  assert.match(result.html, /<h1 data-model-node="Page@0\.1\.0">Real-world examples<\/h1>/);
});

test("html/head/script wrappers unwrap body children safely and createElement body never emits raw body", () => {
  const htmlDocModel = modelWithRoot({
    id: "Doc@0",
    kind: "element",
    tag: "html",
    children: [
      {
        id: "Doc@0.0",
        kind: "element",
        tag: "head",
        children: [
          {
            id: "Doc@0.0.0",
            kind: "element",
            tag: "title",
            children: [
              {
                id: "Doc@0.0.0.0",
                kind: "text",
                parts: [{ kind: "literal", value: "HeadTitle" }],
              },
            ],
          },
        ],
      },
      {
        id: "Doc@0.1",
        kind: "element",
        tag: "body",
        children: [
          {
            id: "Doc@0.1.0",
            kind: "element",
            tag: "main",
            children: [
              { id: "Doc@0.1.0.0", kind: "text", parts: [{ kind: "literal", value: "Visible" }] },
            ],
          },
          {
            id: "Doc@0.1.1",
            kind: "element",
            tag: "script",
            children: [
              {
                id: "Doc@0.1.1.0",
                kind: "text",
                parts: [{ kind: "literal", value: "alert(1)" }],
              },
            ],
          },
        ],
      },
    ],
  });

  const docRes = withMockDom(() => drawModel(htmlDocModel, "src/Page.tsx#Page", { width: 1440 }));
  assert.deepEqual(docRes.unresolved, []);
  assert.doesNotMatch(docRes.markup, /<html\b|<head\b|<body\b|<script\b/i);
  assert.doesNotMatch(docRes.markup, /HeadTitle|alert\(1\)/);
  assert.match(
    docRes.markup,
    /<div data-model-node="Doc@0\.1"><main data-model-node="Doc@0\.1\.0">Visible<\/main><\/div>/,
  );
  assert.equal((docRes.html.match(/<body\b/gi) ?? []).length, 1);

  const propsChildrenModel = modelWithRoot({
    id: "BodyProp@0",
    kind: "element",
    tag: "body",
    props: {
      children: {
        kind: "nodeValue",
        node: {
          id: "BodyProp@0.prop",
          kind: "element",
          tag: "section",
          children: [
            {
              id: "BodyProp@0.prop.0",
              kind: "text",
              parts: [{ kind: "literal", value: "FromChildrenProp" }],
            },
          ],
        },
      },
    },
  });
  const propRes = withMockDom(() =>
    drawModel(propsChildrenModel, "src/Page.tsx#Page", { width: 390 }),
  );
  assert.deepEqual(propRes.unresolved, []);
  assert.match(
    propRes.markup,
    /<div data-model-node="BodyProp@0"><section data-model-node="BodyProp@0\.prop">FromChildrenProp<\/section><\/div>/,
  );
  assert.equal((propRes.html.match(/<body\b/gi) ?? []).length, 1);

  const createElModel = modelWithRoot({
    id: "Ce@0",
    kind: "createElement",
    tag: { kind: "literal", value: "html" } as unknown as string,
    children: [
      {
        id: "Ce@0.0",
        kind: "createElement",
        tag: { kind: "literal", value: "head" } as unknown as string,
        children: [
          { id: "Ce@0.0.0", kind: "text", parts: [{ kind: "literal", value: "HeadText" }] },
        ],
      },
      {
        id: "Ce@0.1",
        kind: "createElement",
        tag: { kind: "literal", value: "body" } as unknown as string,
        props: { "data-shell": { kind: "literal", value: "app" } },
        children: [
          {
            id: "Ce@0.1.0",
            kind: "element",
            tag: "p",
            children: [
              { id: "Ce@0.1.0.0", kind: "text", parts: [{ kind: "literal", value: "BodyChild" }] },
            ],
          },
        ],
      },
    ],
  });

  const ceRes = withMockDom(() => drawModel(createElModel, "src/Page.tsx#Page", { width: 390 }));
  assert.deepEqual(ceRes.unresolved, []);
  assert.doesNotMatch(ceRes.markup, /<html\b|<head\b|<body\b|HeadText/i);
  assert.match(
    ceRes.markup,
    /<div data-model-node="Ce@0\.1" data-shell="app"><p data-model-node="Ce@0\.1\.0">BodyChild<\/p><\/div>/,
  );
  assert.equal((ceRes.html.match(/<body\b/gi) ?? []).length, 1);
  assert.match(ceRes.html, /<body><div data-model-node="Ce@0\.1" data-shell="app">/);
});

test("only an executed custom host with a node path exposes its inert light DOM", () => {
  const root: ModelNode = {
    id: "Host",
    kind: "element",
    tag: "x-series",
    props: { "data-dui-execution-xpath": { kind: "literal", value: "/html/body/x-series" } },
    children: [{ id: "label", kind: "text", parts: [{ kind: "literal", value: "Known value" }] }],
  };
  const model = modelWithRoot(root);
  const render = () => withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  assert.doesNotMatch(render().markup, /Known value/);
  model.executedDocument = { url: "https://dui.local/", servedRoot: "file:///build/" };
  const result = render();
  for (const content of [result.markup, result.html]) {
    assert.match(content, /Known value/);
    assert.doesNotMatch(content, /<x-series/);
  }
  assert.ok(result.unresolved.some((reason) => reason.includes("Custom element host")));
  delete root.props;
  assert.doesNotMatch(render().markup, /Known value/);
});

test("unknown and unsafe elements keep documented placeholder fallback without leaking children", () => {
  const model = modelWithRoot({
    id: "Neg@0",
    kind: "element",
    tag: "body",
    children: [
      {
        id: "Neg@0.0",
        kind: "element",
        tag: "x-widget",
        children: [
          {
            id: "Neg@0.0.0",
            kind: "element",
            tag: "p",
            children: [
              { id: "Neg@0.0.0.0", kind: "text", parts: [{ kind: "literal", value: "Secret1" }] },
            ],
          },
        ],
      },
      {
        id: "Neg@0.1",
        kind: "element",
        tag: "iframe",
        children: [
          { id: "Neg@0.1.0", kind: "text", parts: [{ kind: "literal", value: "Secret2" }] },
        ],
      },
      {
        id: "Neg@0.2",
        kind: "element",
        tag: "CustomCard",
        children: [
          { id: "Neg@0.2.0", kind: "text", parts: [{ kind: "literal", value: "Secret3" }] },
        ],
      },
      {
        id: "Neg@0.3",
        kind: "createElement",
        tag: { kind: "literal", value: "script" } as unknown as string,
        children: [
          { id: "Neg@0.3.0", kind: "text", parts: [{ kind: "literal", value: "Secret4" }] },
        ],
      },
      {
        id: "Neg@0.4",
        kind: "element",
        tag: "body",
        module: "external/layout",
        children: [
          { id: "Neg@0.4.0", kind: "text", parts: [{ kind: "literal", value: "ModuleBody" }] },
        ],
      },
    ],
  });

  const res = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  for (const secret of ["Secret1", "Secret2", "Secret3", "Secret4"]) {
    assert.doesNotMatch(res.markup, new RegExp(secret));
    assert.doesNotMatch(res.html, new RegExp(secret));
  }
  assert.doesNotMatch(res.markup, /<x-widget|<iframe|<CustomCard|<script/i);
  for (const subject of ["x-widget", "iframe", "CustomCard"]) {
    assert.match(
      res.markup,
      new RegExp(`<span aria-hidden="true" class="dui-placeholder-reason">\\[${subject}\\]</span>`),
    );
  }
  assert.match(
    res.markup,
    /<span aria-hidden="true" class="dui-placeholder-reason">\["script"\]<\/span>/,
  );
  assert.match(
    res.markup,
    /<span data-model-node="Neg@0\.4" data-model-module="external\/layout body">ModuleBody<\/span>/,
  );
  assert.deepEqual(res.unresolved, ["x-widget", "iframe", "CustomCard", '"script"']);
});

test("shadow host projections gate light children and unknown content gets a placeholder", () => {
  const light = (id: string, value: string): ModelNode => ({
    id,
    kind: "element",
    tag: "span",
    children: [{ id: id + "-text", kind: "text", parts: [{ kind: "literal", value }] }],
  });
  const host = (id: string, shadowRoot: ModelNode["shadowRoot"]): ModelNode => ({
    id,
    kind: "element",
    tag: "section",
    shadowRoot,
    children: [light(id + "-light", "Light secret")],
  });
  const renderHost = (node: ModelNode) =>
    withMockDom(() =>
      drawModel(
        modelWithRoot({ id: "root", kind: "element", tag: "body", children: [node] }),
        "src/Page.tsx#Page",
        { width: 390 },
      ),
    );

  const closed = renderHost(
    host("closed-host", {
      version: 1,
      mode: "closed",
      slotAssignment: "named",
      projection: "omitted",
      omittedCause: "closed",
    }),
  );
  assert.doesNotMatch(closed.markup, /Light secret/);
  assert.match(closed.markup, /<[^>]+class="[^"]*dui-placeholder/);
  assert.ok(closed.unresolved.includes("shadow root content is unknown"));

  const exact = renderHost(
    host("exact-host", {
      version: 1,
      mode: "open",
      slotAssignment: "named",
      projection: "default-slot",
      children: [{ id: "slot", kind: "element", tag: "slot", children: [] }],
      slots: [],
      styleSheets: [],
    }),
  );
  assert.match(exact.markup, /Light secret/);
  assert.doesNotMatch(exact.markup, /<[^>]+class="[^"]*dui-placeholder/);

  const empty = renderHost(
    host("empty-host", {
      version: 1,
      mode: "open",
      slotAssignment: "named",
      projection: "represented",
      children: [],
      slots: [],
      styleSheets: [],
    }),
  );
  assert.doesNotMatch(empty.markup, /Light secret/);
  assert.doesNotMatch(empty.markup, /<[^>]+class="[^"]*dui-placeholder/);

  const sheetedEmpty = renderHost(
    host("sheeted-empty-host", {
      version: 1,
      mode: "open",
      slotAssignment: "named",
      projection: "represented",
      children: [],
      slots: [],
      styleSheets: [{ kind: "adopted", status: "readable", cssText: ":host{}" }],
    }),
  );
  assert.doesNotMatch(sheetedEmpty.markup, /Light secret/);
  assert.match(sheetedEmpty.markup, /<[^>]+class="[^"]*dui-placeholder/);
  assert.ok(sheetedEmpty.unresolved.includes("shadow root scoped styles are unsupported"));
});

test("modeled body container preserves #421 root font sizing and rem isolation across iframe and shadow", () => {
  const model = modelWithRoot(
    {
      id: "Font@0",
      kind: "element",
      tag: "body",
      children: [
        {
          id: "Font@0.0",
          kind: "element",
          tag: "div",
          style: [
            {
              property: "width",
              value: { kind: "length", value: 8, unit: "rem" },
              from: { text: "width: 8rem;" },
            },
          ],
          children: [
            { id: "Font@0.0.0", kind: "text", parts: [{ kind: "literal", value: "Box" }] },
          ],
        },
      ],
    },
    {
      root: {
        style: [
          {
            property: "fontSize",
            value: { kind: "length", value: 62.5, unit: "percent" },
            from: { text: "font-size: 62.5%;" },
          },
        ],
      },
      body: {
        style: [
          {
            property: "color",
            value: { kind: "color", value: "#f4f4f6" },
            from: { text: "color: #f4f4f6;" },
          },
        ],
      },
    },
  );

  const res = withMockDom(() =>
    drawModel(model, "src/Page.tsx#Page", { width: 390, initialFontSize: 16 }),
  );
  assert.match(res.html, /html\{font-family:system-ui,sans-serif;font-size:10px;/);
  assert.match(res.html, /body\{margin:0;color:#f4f4f6\}/);
  assert.match(res.html, /data-model-node="Font@0\.0" style="width:8rem"/);
  assert.match(res.markup, /:host\{font-family:system-ui,sans-serif;font-size:10px;/);
  assert.match(res.markup, /\.dui-document-body\{color:#f4f4f6\}/);
  assert.match(res.markup, /data-model-node="Font@0\.0" style="width:80px"/);
});

test("modeled transforms use their paint order and proven origin", () => {
  const model = modelWithRoot({
    id: "Transform@0",
    kind: "element",
    tag: "body",
    children: [
      {
        id: "Transform@0.0",
        kind: "element",
        tag: "div",
        style: [
          {
            property: "transform",
            value: {
              kind: "transforms",
              operations: [
                { scale: { x: 0.5, y: 0.5 } },
                {
                  translate: {
                    x: { value: 10, unit: "px" },
                    y: { value: 20, unit: "px" },
                  },
                },
                { rotate: { degrees: 15 } },
              ],
            },
            from: { text: "transform: translate(10px, 20px) rotate(15deg) scale(0.5);" },
          },
          {
            property: "transformOriginX",
            value: { kind: "length", value: 0, unit: "px" },
            from: { text: "transform-origin: 0 0;" },
          },
          {
            property: "transformOriginY",
            value: { kind: "length", value: 0, unit: "px" },
            from: { text: "transform-origin: 0 0;" },
          },
        ],
        children: [
          {
            id: "Transform@0.0.0",
            kind: "text",
            parts: [{ kind: "literal", value: "Positioned" }],
          },
        ],
      },
    ],
  });

  const res = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  assert.deepEqual(res.unresolved, []);
  assert.match(res.markup, /transform-origin:0px 0px/);
  assert.match(res.markup, /transform:rotate\(15deg\) translate\(10px, 20px\) scale\(0\.5, 0\.5\)/);
});

test("a transform with an unproven origin stays unpainted", () => {
  const model = modelWithRoot({
    id: "TransformOrigin@0",
    kind: "element",
    tag: "body",
    children: [
      {
        id: "TransformOrigin@0.0",
        kind: "element",
        tag: "div",
        style: [
          {
            property: "transform",
            value: {
              kind: "transforms",
              operations: [
                {
                  translate: {
                    x: { value: 10, unit: "px" },
                    y: { value: 20, unit: "px" },
                  },
                },
              ],
            },
            from: { text: "transform: translate(10px, 20px);" },
          },
          {
            property: "transformOriginX",
            value: { kind: "unresolved", text: "var(--origin)", reason: "unproven" },
            from: { text: "transform-origin: var(--origin) 0;" },
          },
        ],
      },
    ],
  });

  const res = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  assert.doesNotMatch(res.markup, /transform:translate\(10px, 20px\)/);
  assert.ok(res.unresolved.some((entry) => entry.includes("transform: translate(10px, 20px);")));
});

test("both canvas documents preserve authored box sizing and leave an absent value unset", () => {
  for (const sizing of ["border-box", "content-box", undefined]) {
    const model = modelWithRoot({
      id: "panel",
      kind: "element",
      tag: "div",
      style: [
        {
          property: "width",
          value: { kind: "length", value: 282, unit: "px" },
          from: { text: "width" },
        },
        {
          property: "paddingStart",
          value: { kind: "length", value: 8, unit: "px" },
          from: { text: "padding" },
        },
        ...(sizing
          ? [
              {
                property: "boxSizing",
                value: { kind: "keyword", value: sizing },
                from: { text: sizing },
              },
            ]
          : []),
      ],
    });
    const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
    for (const output of [result.markup, result.html]) {
      const panel = output.match(/data-model-node="panel"[^>]*/)?.[0] ?? "";
      assert.match(panel, /width:282px/);
      if (sizing) assert.ok(panel.includes("box-sizing:" + sizing), panel);
      else assert.doesNotMatch(panel, /box-sizing/);
    }
    assert.deepEqual(result.unresolved, []);
  }
});

test("grid auto-placement preserves track patterns and each document's length environment", () => {
  const model = modelWithRoot({
    id: "columns",
    kind: "element",
    tag: "div",
    style: [
      { property: "display", value: { kind: "keyword", value: "grid" }, from: { text: "grid" } },
      {
        property: "gridAutoFlow",
        value: { kind: "keyword", value: "column" },
        from: { text: "column" },
      },
      {
        property: "gridTemplateRows",
        value: { kind: "tracks", tracks: ["auto", "max-content"] },
        from: { text: "rows" },
      },
      {
        property: "gridAutoColumns",
        value: {
          kind: "tracks",
          tracks: [
            { value: 10, unit: "vw" },
            { min: "min-content", max: { fr: 2 } },
          ],
        },
        from: { text: "columns" },
      },
    ],
    children: [
      {
        id: "rows",
        kind: "element",
        tag: "div",
        style: [
          {
            property: "display",
            value: { kind: "keyword", value: "grid" },
            from: { text: "grid" },
          },
          {
            property: "gridAutoFlow",
            value: { kind: "keyword", value: "row" },
            from: { text: "row" },
          },
          {
            property: "gridTemplateColumns",
            value: { kind: "tracks", tracks: [{ fr: 3 }] },
            from: { text: "template" },
          },
          {
            property: "gridAutoRows",
            value: { kind: "tracks", tracks: [{ value: 20, unit: "px" }, "auto"] },
            from: { text: "sizes" },
          },
        ],
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  for (const output of [result.markup, result.html]) {
    assert.match(output, /data-model-node="columns"[^>]*grid-auto-flow:column/);
    assert.match(output, /grid-template-rows:auto max-content/);
    assert.doesNotMatch(output, /data-model-node="columns"[^>]*grid-template-columns/);
    assert.match(output, /data-model-node="rows"[^>]*grid-auto-flow:row/);
    assert.match(output, /grid-template-columns:3fr/);
    assert.match(output, /grid-auto-rows:20px auto/);
  }
  assert.match(result.html, /grid-auto-columns:10vw minmax\(min-content, 2fr\)/);
  assert.match(result.markup, /grid-auto-columns:39px minmax\(min-content, 2fr\)/);
  assert.deepEqual(result.unresolved, []);
});

test("grid spans fill only the missing side of an explicitly placed item", () => {
  const model = modelWithRoot({
    id: "item",
    kind: "element",
    tag: "div",
    style: [
      { property: "gridRowSpan", value: { kind: "number", value: 2 }, from: { text: "span 2" } },
      { property: "gridColumnEnd", value: { kind: "number", value: 4 }, from: { text: "4" } },
      { property: "gridColumnSpan", value: { kind: "number", value: 3 }, from: { text: "span 3" } },
      { property: "gridRowStart", value: { kind: "number", value: 1 }, from: { text: "1" } },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
  for (const output of [result.markup, result.html]) {
    assert.match(output, /grid-column-start:span 3/);
    assert.match(output, /grid-column-end:4/);
    assert.match(output, /grid-row-start:1/);
    assert.match(output, /grid-row-end:span 2/);
  }
  assert.deepEqual(result.unresolved, []);
});

test("implicit grid declarations leave unsupported flow and incomplete tracks unpainted", () => {
  const model = modelWithRoot({
    id: "unknown",
    kind: "element",
    tag: "div",
    style: [
      {
        property: "gridAutoFlow",
        value: { kind: "keyword", value: "dense" },
        from: { text: "dense" },
      },
      {
        property: "gridAutoRows",
        value: { kind: "tracks", tracks: [] },
        from: { text: "empty rows" },
      },
      {
        property: "gridAutoColumns",
        value: {
          kind: "unresolved",
          text: "var(--size)",
          reason: "missing token",
          refinement: { kind: "tracks", tracks: [{ fr: 1 }] },
        },
        from: { text: "unknown columns" },
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
  for (const output of [result.markup, result.html])
    assert.doesNotMatch(output, /data-model-node="unknown"[^>]*grid-(?:auto|template)-/);
  assert.equal(result.unresolved.length, 3);
});

test("inherited document declarations stay inside the preview style element", () => {
  const model = modelWithRoot(
    { id: "page", kind: "element", tag: "main" },
    {
      root: {
        style: [
          {
            property: "writingDirection",
            value: { kind: "keyword", value: "rtl" },
            from: { text: "direction:rtl" },
          },
        ],
      },
      body: {
        style: [
          {
            property: "captionSide",
            value: { kind: "keyword", value: "bottom" },
            from: { text: "caption-side:bottom" },
          },
          {
            property: "listStyleType",
            value: { kind: "keyword", value: "none" },
            from: { text: "list-style:none" },
          },
          {
            property: "listStyleType",
            value: { kind: "keyword", value: '"</style><div>escaped</div>"' },
            from: { text: "invalid marker" },
          },
        ],
      },
    },
  );
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
  for (const output of [result.markup, result.html]) {
    assert.match(output, /direction:rtl/);
    assert.match(output, /caption-side:bottom/);
    assert.doesNotMatch(output, /escaped/);
  }
  assert.equal(result.unresolved.length, 0);
});

test("modeled flow, alignment and paint reach both documents without raw list-style passthrough", () => {
  const keyword = (property: string, value: string) => ({
    property,
    value: { kind: "keyword" as const, value },
    from: { text: property },
  });
  const model = modelWithRoot({
    id: "navigation",
    kind: "element",
    tag: "ol",
    style: [
      keyword("display", "grid"),
      keyword("listStyleType", "none"),
      keyword("writingDirection", "rtl"),
      keyword("justifyItems", "end"),
      keyword("alignContent", "spaceBetween"),
      keyword("isolation", "isolate"),
      keyword("captionSide", "bottom"),
      { property: "aspectRatio", value: { kind: "number", value: 2 }, from: { text: "ratio" } },
    ],
    children: [
      {
        id: "item",
        kind: "element",
        tag: "li",
        style: [
          keyword("justifySelf", "start"),
          keyword("alignSelf", "center"),
          keyword("float", "right"),
          keyword("clear", "both"),
          keyword("listStyleType", "square"),
        ],
      },
      {
        id: "button",
        kind: "element",
        tag: "button",
        style: [
          keyword("appearance", "none"),
          {
            property: "listStyleType",
            value: { kind: "unresolved", text: "var(--type)", reason: "unknown marker" },
            from: { text: "list-style-type:var(--type)" },
          },
        ],
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
  for (const output of [result.markup, result.html]) {
    const declarations = (id: string) =>
      output.match(new RegExp('data-model-node="' + id + '"[^>]*'))?.[0] ?? "";
    const list = declarations("navigation");
    for (const css of [
      "direction:rtl",
      "justify-items:end",
      "align-content:space-between",
      "isolation:isolate",
      "caption-side:bottom",
      "aspect-ratio:2",
    ])
      assert.ok(list.includes(css), css);
    for (const css of ["float:right", "clear:both", "justify-self:start", "align-self:center"])
      assert.ok(declarations("item").includes(css), css);
    assert.match(declarations("button"), /appearance:none/);
    assert.doesNotMatch(declarations("item"), /list-style-type:/);
    assert.doesNotMatch(declarations("button"), /list-style-type:/);
  }
  assert.equal(result.unresolved.length, 1);
  assert.ok(
    result.unresolved.some((text) => text.includes("list marker evidence is missing")),
    JSON.stringify(result.unresolved),
  );
});

test("list markers draw from expanded marker evidence or report unsupported input", () => {
  const keyword = (value: string) => ({ kind: "keyword" as const, value });
  const length = (value: number) => ({ kind: "length" as const, value, unit: "px" as const });
  const font = {
    kind: "resolved" as const,
    family: keyword("Arial, sans-serif"),
    size: length(24),
    weight: { kind: "number" as const, value: 700 },
    style: keyword("normal"),
    letterSpacing: keyword("normal"),
    lineHeight: keyword("normal"),
    whiteSpace: keyword("pre"),
    textTransform: keyword("none"),
    variantNumeric: keyword("tabular-nums"),
  };
  const marker = (content: Record<string, unknown>, overrides: Record<string, unknown> = {}) => ({
    position: { kind: "outside" },
    content,
    font,
    color: { kind: "color", value: "#ff0000" },
    ...overrides,
  });
  const item = (id: string, extra: Record<string, unknown>) => ({
    id,
    kind: "element" as const,
    tag: "li",
    style: [
      {
        property: "listStyleType",
        value: keyword("lower-alpha"),
        from: { text: "list-style-type:lower-alpha" },
      },
    ],
    ...extra,
  });
  const model = modelWithRoot({
    id: "list",
    kind: "element",
    tag: "ol",
    children: [
      item("proven", {
        marker: marker({ kind: "text", text: "a. ", counterStyle: "lower-alpha" }),
      }),
      item("symbolic", {
        marker: marker({ kind: "text", text: "\u2022 ", counterStyle: "disc" }),
      }),
      item("unresolved-font", {
        marker: marker(
          { kind: "text", text: "b. ", counterStyle: "lower-alpha" },
          { font: { kind: "unresolved", reason: "marker font test evidence is missing" } },
        ),
      }),
      item("image", {
        marker: marker({
          kind: "image",
          image: { kind: "image", paint: { kind: "solid", color: "#000000" } },
        }),
      }),
      item("none", {
        marker: marker({ kind: "none" }),
      }),
      item("legacy", {}),
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page"));
  for (const output of [result.markup, result.html]) {
    assert.match(
      output,
      /\[data-dui-marker-content\]::marker\{content:attr\(data-dui-marker-content\)\}/,
    );
    const declarations = (id: string) =>
      output.match(new RegExp('data-model-node="' + id + '"[^>]*'))?.[0] ?? "";
    const proven = declarations("proven");
    assert.match(proven, /data-dui-marker-content="a\. "/);
    assert.match(proven, /data-dui-marker-font="resolved"/);
    assert.match(proven, /list-style-type:none/);
    assert.match(proven, /list-style-position:outside/);
    assert.match(proven, /--dui-marker-font-family:Arial, sans-serif/);
    assert.match(proven, /--dui-marker-font-size:24px/);
    assert.match(proven, /--dui-marker-font-weight:700/);
    assert.match(proven, /--dui-marker-color:#ff0000/);
    assert.doesNotMatch(proven, /list-style-type:lower-alpha/);
    const symbolic = declarations("symbolic");
    assert.match(symbolic, /list-style-type:disc/);
    assert.doesNotMatch(symbolic, /data-dui-marker-content/);
    for (const id of ["unresolved-font", "image", "none", "legacy"])
      assert.doesNotMatch(declarations(id), new RegExp("data-dui-marker-content"), id);
  }
  assert.ok(
    result.unresolved.some((text) => text.includes("marker font test evidence is missing")),
    JSON.stringify(result.unresolved),
  );
  assert.ok(
    result.unresolved.some((text) => text.includes("list marker images are unsupported")),
    JSON.stringify(result.unresolved),
  );
  assert.ok(
    result.unresolved.some((text) => text.includes("list marker evidence is missing")),
    JSON.stringify(result.unresolved),
  );
});

test("word-break reaches both canvas documents without inventing an unresolved value", () => {
  const model = modelWithRoot({
    id: "line",
    kind: "element",
    tag: "pre",
    style: [
      {
        property: "wordBreak",
        value: { kind: "keyword", value: "break-all" },
        from: { text: "word-break: break-all" },
      },
    ],
    children: ["normal", "inherit", "unknown"].map((value) => ({
      id: value,
      kind: "element",
      tag: "span",
      style: [
        {
          property: "wordBreak",
          value:
            value === "unknown"
              ? { kind: "unresolved", text: "var(--break)", reason: "unknown keyword" }
              : { kind: "keyword", value },
          from: { text: "word-break: " + value },
        },
      ],
    })),
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  for (const output of [result.markup, result.html]) {
    assert.match(output, /data-model-node="line"[^>]*word-break:break-all/);
    assert.match(output, /data-model-node="normal"[^>]*word-break:normal/);
    assert.match(output, /data-model-node="inherit"[^>]*word-break:inherit/);
    assert.doesNotMatch(output, /data-model-node="unknown"[^>]*word-break:/);
  }
  assert.equal(result.unresolved.length, 1);
});

test("unresolved position and position-dependent insets are neutralized and labelled as unverified", () => {
  const declaration = (
    property: string,
    value: Record<string, unknown>,
  ): NonNullable<ModelNode["style"]>[number] => ({
    property,
    value: value as NonNullable<ModelNode["style"]>[number]["value"],
    from: { text: `${property}: fixture` },
  });
  const unresolvedValue = (text: string, refinement?: Record<string, unknown>) => ({
    kind: "unresolved",
    text,
    reason: "Cannot prove the winning built CSS cascade",
    ...(refinement ? { refinement } : {}),
  });
  const element = (id: string, style: NonNullable<ModelNode["style"]>): ModelNode => ({
    id,
    kind: "element",
    tag: "div",
    style,
    children: [],
  });
  const model = modelWithRoot({
    id: "Page@0",
    kind: "element",
    tag: "div",
    children: [
      element("uncertain-position", [
        declaration("position", unresolvedValue("position: var(--position)")),
        declaration("top", { kind: "length", value: 0, unit: "px" }),
      ]),
      element("fixed-inset", [
        declaration("position", { kind: "keyword", value: "fixed" }),
        declaration("top", unresolvedValue("top: var(--inset)")),
      ]),
      element("static-inset", [
        declaration("position", { kind: "keyword", value: "static" }),
        declaration("top", unresolvedValue("top: var(--inset)")),
      ]),
      element("refined-position", [
        declaration(
          "position",
          unresolvedValue("position: var(--position)", { kind: "keyword", value: "sticky" }),
        ),
        declaration("top", { kind: "length", value: 0, unit: "px" }),
      ]),
    ],
  });

  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  const elementMarkup = (id: string) =>
    result.markup.match(new RegExp(`<[^>]+data-model-node="${id}"[^>]*>`))?.[0] ?? "";
  const uncertainMarkup = elementMarkup("uncertain-position");
  assert.ok(uncertainMarkup, "uncertain-position");
  assert.doesNotMatch(uncertainMarkup, /position:/, uncertainMarkup);
  assert.doesNotMatch(uncertainMarkup, /(^|;")?top:/, uncertainMarkup);
  assert.match(uncertainMarkup, /data-dui-positioning="unverified"/, uncertainMarkup);
  assert.match(
    uncertainMarkup,
    /data-dui-positioning-approximation="normal-flow"/,
    uncertainMarkup,
  );
  assert.match(
    uncertainMarkup,
    /data-dui-positioning-reason="[^"]*normal-flow layout is only an unverified approximation/,
    uncertainMarkup,
  );
  const fixedMarkup = elementMarkup("fixed-inset");
  assert.ok(fixedMarkup, "fixed-inset");
  assert.match(fixedMarkup, /position:fixed/, fixedMarkup);
  assert.doesNotMatch(fixedMarkup, /(^|;")?top:/, fixedMarkup);
  assert.match(fixedMarkup, /data-dui-positioning="unverified"/, fixedMarkup);
  assert.match(fixedMarkup, /data-dui-positioning-approximation="proven-scheme"/, fixedMarkup);
  assert.match(
    fixedMarkup,
    /data-dui-positioning-reason="[^"]*painted position is only an unverified approximation/,
    fixedMarkup,
  );
  assert.match(elementMarkup("static-inset"), /position:static/);
  assert.doesNotMatch(elementMarkup("static-inset"), /data-dui-positioning=/);
  assert.match(elementMarkup("refined-position"), /position:sticky/);
  assert.doesNotMatch(elementMarkup("refined-position"), /data-dui-positioning=/);
  assert.ok(
    result.unresolved.some(
      (entry) =>
        entry.startsWith(
          "uncertain-position · box position is unknown because position is unresolved",
        ) && entry.includes("normal-flow layout is only an unverified approximation"),
    ),
    JSON.stringify(result.unresolved),
  );
  assert.ok(
    result.unresolved.some(
      (entry) =>
        entry.startsWith("fixed-inset · box position is unknown because position fixed depends") &&
        entry.includes("painted position is only an unverified approximation"),
    ),
    JSON.stringify(result.unresolved),
  );
});

test("overflow-wrap keeps modeled keywords and leaves unknown values unpainted", () => {
  const model = modelWithRoot({
    id: "wrap",
    kind: "element",
    tag: "div",
    children: ["break-word", "anywhere", "normal", "inherit", "unknown"].map((value) => ({
      id: value,
      kind: "element",
      tag: "span",
      style: [
        {
          property: "overflowWrap",
          value:
            value === "unknown"
              ? { kind: "unresolved", text: "var(--wrap)", reason: "missing token" }
              : { kind: "keyword", value },
          from: { text: "overflow-wrap: " + value },
        },
      ],
    })),
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  for (const output of [result.markup, result.html]) {
    for (const value of ["break-word", "anywhere", "normal", "inherit"]) {
      assert.match(output, new RegExp(`data-model-node="${value}"[^>]*overflow-wrap:${value}`));
    }
    assert.doesNotMatch(output, /data-model-node="unknown"[^>]*style="[^"]*overflow-wrap/);
  }
  assert.equal(result.unresolved.length, 1);
});

test("zero-width image buffers keep their size and identity in both canvas documents", () => {
  const model = modelWithRoot({
    id: "editor",
    kind: "element",
    tag: "div",
    children: [
      {
        id: "buffer",
        kind: "element",
        tag: "img",
        style: [
          {
            property: "width",
            value: { kind: "length", value: 0, unit: "px" },
            from: { text: "width: 0" },
          },
        ],
      },
      { id: "hint", kind: "text", parts: [{ kind: "literal", value: "Key" }] },
    ],
  });
  for (const width of [390, 1440]) {
    const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width }));
    for (const output of [result.markup, result.html]) {
      assert.match(output, /<img[^>]*data-model-node="buffer"[^>]*width:0px/);
      assert.match(output, />Key/);
    }
  }
});

test("only an executed, unverified element supplies measured offsets to the inert shadow card", () => {
  const root: ModelNode = {
    id: "panel",
    kind: "element",
    tag: "div",
    props: {
      "data-dui-layout-read": { kind: "literal", value: "unknown" },
      "data-dui-scroll-left": { kind: "literal", value: "60" },
      "data-dui-scroll-top": { kind: "literal", value: "100" },
      "data-dui-scroll-max-left": { kind: "literal", value: "200" },
      "data-dui-scroll-max-top": { kind: "literal", value: "160" },
      "data-dui-scroll-index": { kind: "literal", value: "99" },
    },
    style: [
      {
        property: "overflowY",
        value: { kind: "keyword", value: "hidden" },
        from: { text: "overflow-y:hidden" },
      },
    ],
  };
  const model = modelWithRoot(root);
  const render = () => withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  assert.equal(render().scrollPositions, undefined);
  assert.doesNotMatch(render().markup, /data-dui-scroll-/);
  model.executedDocument = { url: "https://example.test/", servedRoot: "file:///tmp/fixture/" };
  const result = render();
  assert.deepEqual(result.scrollPositions, [{ left: 60, top: 100, maxLeft: 200, maxTop: 160 }]);
  assert.match(result.markup, /data-dui-scroll-index="0"/);
  assert.match(result.markup, /overflow-y:hidden/);
  assert.doesNotMatch(result.html, /data-dui-scroll-|<script/);
  assert.match(result.unresolved.join(" "), /scroll position is unverified/);
  for (const invalid of ["", " ", "-1", "Infinity", "0x60", "161", "9".repeat(400), 60]) {
    root.props!["data-dui-scroll-top"] = { kind: "literal", value: invalid };
    assert.equal(render().scrollPositions, undefined, String(invalid));
  }
  root.props!["data-dui-scroll-top"] = { kind: "slot", slot: "dynamic" };
  assert.equal(render().scrollPositions, undefined);
  delete root.props!["data-dui-scroll-top"];
  assert.equal(render().scrollPositions, undefined);
});

test("scroll restoration requires both bounds and supported ancestry and rolls back rounding", () => {
  withMockDom(() => {
    const css = {
      direction: "ltr",
      writingMode: "horizontal-tb",
      position: "static",
      transform: "none",
      scrollBehavior: "auto",
      scrollSnapType: "none",
      flexDirection: "row",
      overflowX: "hidden",
      overflowY: "auto",
      getPropertyValue: () => "0px",
    };
    const ancestor = { ...css, overflowX: "visible", overflowY: "visible" };
    const writes: ScrollToOptions[] = [];
    const node = {
      isConnected: true,
      clientWidth: 120,
      clientHeight: 80,
      scrollWidth: 320,
      scrollHeight: 240,
      scrollLeft: 3,
      scrollTop: 4,
      parentElement: { parentElement: null },
      scrollTo(options: ScrollToOptions) {
        writes.push(options);
        this.scrollLeft = Math.round(options.left!);
        this.scrollTop = Math.round(options.top!);
      },
    };
    const target = node as unknown as HTMLElement;
    globalThis.getComputedStyle = (el) =>
      (el === target ? css : ancestor) as unknown as CSSStyleDeclaration;
    const expected = { left: 60, top: 100, maxLeft: 200, maxTop: 160 };
    assert.equal(restoreElementScroll(target, { ...expected, maxTop: 161 }), false);
    for (const [property, value] of Object.entries({
      transform: "scale(2)",
      overflowY: "hidden",
      scrollSnapType: "x mandatory",
      direction: "rtl",
      writingMode: "vertical-lr",
      scrollBehavior: "smooth",
      position: "sticky",
    })) {
      const original = ancestor[property as keyof typeof ancestor];
      Object.assign(ancestor, { [property]: value });
      assert.equal(restoreElementScroll(target, expected), false, property);
      Object.assign(ancestor, { [property]: original });
    }
    assert.equal(writes.length, 0);
    assert.equal(restoreElementScroll(target, { ...expected, top: 100.25 }), false);
    assert.deepEqual([node.scrollLeft, node.scrollTop], [3, 4]);
    assert.equal(restoreElementScroll(target, expected), true);
    assert.equal(restoreElementScroll(target, expected), true);
    assert.deepEqual([node.scrollLeft, node.scrollTop], [60, 100]);
    assert.equal(writes.length, 3);
  });
});

test("card rendering builds only one document and indexes each immutable model separately", () => {
  const renderer = createDomModelRenderer();
  const page = "src/Page.tsx#Page";
  const model = modelWithRoot({ kind: "element", id: "first", tag: "article", children: [] });
  const changed = modelWithRoot({ kind: "element", id: "next", tag: "section", children: [] });
  withMockDom(() => {
    const full = renderer.render(model, page, { width: 390, height: 844 });
    let documents = 0;
    Object.assign(document.implementation, {
      createHTMLDocument: () => {
        documents++;
        return createFakeDocument();
      },
    });
    const card = renderer.renderCard(model, page, { width: 390, height: 844 });
    assert.equal(documents, 1);
    assert.equal("html" in card, false);
    assert.equal(card.markup, full.markup);
    assert.deepEqual(card.unresolved, full.unresolved);
    assert.match(full.html, /Content-Security-Policy/);
    const next = renderer.renderCard(changed, page, { width: 1440, height: 920 });
    assert.notEqual(card.markup, next.markup);
    assert.equal(next.viewport.width, 1440);
    assert.equal(renderer.renderCard(model, page, { width: 390, height: 844 }).markup, card.markup);
  });
});

test("compiled generated text is inert in card and iframe output", () => {
  const model = modelWithRoot({
    id: "caption",
    kind: "element",
    tag: "span",
    props: {
      "data-dui-before": { kind: "literal", value: "spoofed" },
      "data-dui-after": { kind: "literal", value: "spoofed" },
    },
    generatedText: {
      before: { text: '"><img src=x>' },
      after: { text: "◀" },
    },
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 390 }));
  for (const markup of [result.html, result.markup]) {
    assert.match(markup, /data-dui-before="&quot;&gt;&lt;img src=x&gt;"/);
    assert.match(markup, /data-dui-after="◀"/);
    assert.match(markup, /::before\{content:attr\(data-dui-before\)\}/);
    assert.match(markup, /::after\{content:attr\(data-dui-after\)\}/);
    assert.doesNotMatch(markup, /<img|spoofed/);
  }
});

test("passive phrasing elements preserve text and direction without enabling markup", () => {
  const tags = [
    "abbr",
    "b",
    "bdi",
    "bdo",
    "cite",
    "data",
    "del",
    "dfn",
    "ins",
    "kbd",
    "mark",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "u",
    "var",
    "wbr",
  ];
  for (const tag of tags) assert.equal(safeModelElementTag(tag), tag);
  const model = modelWithRoot({
    id: "hint",
    kind: "element",
    tag: "p",
    children: [
      {
        id: "key",
        kind: "element",
        tag: "kbd",
        props: { onclick: { kind: "literal", value: "shouldNeverRun()" } },
        children: [
          {
            id: "glyph",
            kind: "element",
            tag: "b",
            children: [{ id: "shortcut", kind: "text", parts: [{ kind: "literal", value: "⌘K" }] }],
          },
        ],
      },
      {
        id: "owner",
        kind: "element",
        tag: "bdi",
        props: { dir: { kind: "literal", value: "rtl" } },
        children: [{ id: "name", kind: "text", parts: [{ kind: "literal", value: "שלום" }] }],
      },
      { id: "wrap", kind: "element", tag: "wbr" },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    assert.match(markup, /<kbd\b[^>]*><b\b[^>]*>⌘K<\/b><\/kbd>/);
    assert.match(markup, /<bdi\b[^>]*dir="rtl"[^>]*>שלום<\/bdi>/);
    assert.match(markup, /<wbr\b/);
    assert.doesNotMatch(markup, /shouldNeverRun|onclick=/);
  }
});

function paintRectModel(rect: Partial<ModelNode>): Model {
  return modelWithRoot({
    id: "frame",
    kind: "element",
    tag: "div",
    children: [
      {
        id: "icon",
        kind: "element",
        tag: "svg",
        props: { viewBox: { kind: "literal", value: "0 0 120 100" } },
        children: [
          {
            id: "rect",
            kind: "element",
            tag: "rect",
            props: {
              x: { kind: "literal", value: "20" },
              y: { kind: "literal", value: "20" },
              width: { kind: "literal", value: "80" },
              height: { kind: "literal", value: "60" },
              fill: { kind: "literal", value: "#ff0000" },
            },
            ...rect,
          } as ModelNode,
        ],
      },
    ],
  });
}

test("vector paint winners apply as inline css and suppress the raw presentation attribute", () => {
  const model = paintRectModel({
    style: [
      {
        property: "fillPaint",
        value: { kind: "color", value: "#0080ff", css: "#0080ff" },
        from: { text: "fill: #0080ff;" },
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    const rect = markup.match(/<rect\b[^>]*>/)?.[0] ?? "";
    assert.ok(rect, "rect element renders");
    assert.match(rect, /fill:\s*#0080ff/);
    assert.doesNotMatch(rect, /fill="#ff0000"/);
  }
});

test("vector paint dash pattern serializes as the stroke-dasharray list", () => {
  const model = paintRectModel({
    style: [
      {
        property: "strokePaint",
        value: { kind: "color", value: "#0000ff", css: "#0000ff" },
        from: { text: "stroke: #0000ff;" },
      },
      {
        property: "strokeDashArray",
        value: {
          kind: "dashPattern",
          dashes: [
            { value: 12, unit: "px" },
            { value: 6, unit: "px" },
          ],
        },
        from: { text: "stroke-dasharray: 12 6;" },
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    const rect = markup.match(/<rect\b[^>]*>/)?.[0] ?? "";
    assert.match(rect, /stroke-dasharray:\s*12px 6px/);
    assert.match(rect, /stroke:\s*#0000ff/);
  }
});

test("unresolved vector paint evidence suppresses the raw presentation attribute", () => {
  const model = paintRectModel({
    unresolvedStyle: [
      {
        cssProperty: "fill",
        syntax: "inline",
        text: "fill: url(#shade);",
        reason: "SVG paint server references (url() to a gradient or pattern) are not modeled",
      },
    ],
  } as Partial<ModelNode>);
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    const rect = markup.match(/<rect\b[^>]*>/)?.[0] ?? "";
    assert.ok(rect, "rect element renders");
    assert.doesNotMatch(rect, /fill="#ff0000"/);
  }
});

test("without model evidence the source-backed paint attribute copy survives", () => {
  const model = paintRectModel({});
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    const rect = markup.match(/<rect\b[^>]*>/)?.[0] ?? "";
    assert.ok(rect, "rect element renders");
    assert.match(rect, /fill="#ff0000"/);
  }
});

test("paint evidence is per property: sibling attributes without evidence survive", () => {
  const model = paintRectModel({
    props: {
      x: { kind: "literal", value: "20" },
      y: { kind: "literal", value: "20" },
      width: { kind: "literal", value: "80" },
      height: { kind: "literal", value: "60" },
      fill: { kind: "literal", value: "#ff0000" },
      stroke: { kind: "literal", value: "#0000ff" },
      strokeWidth: { kind: "literal", value: "8" },
    },
    style: [
      {
        property: "strokePaint",
        value: { kind: "color", value: "#0080ff", css: "#0080ff" },
        from: { text: "stroke: #0080ff;" },
      },
    ],
  });
  const result = withMockDom(() => drawModel(model, "src/Page.tsx#Page", { width: 1440 }));
  for (const markup of [result.html, result.markup]) {
    const rect = markup.match(/<rect\b[^>]*>/)?.[0] ?? "";
    assert.ok(rect, "rect element renders");
    // stroke has evidence: the attribute is suppressed and the winner paints instead.
    assert.doesNotMatch(rect, /stroke="#0000ff"/);
    assert.match(rect, /stroke:\s*#0080ff/);
    // fill and stroke-width have no evidence: the source facts survive, camelCase included.
    assert.match(rect, /fill="#ff0000"/);
    assert.match(rect, /stroke-width="8"/);
  }
});
