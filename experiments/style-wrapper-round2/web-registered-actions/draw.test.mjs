import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { identicalCaptions, sharedButtons } from "./cases.mjs";
import { applyCard, applyDeclarations } from "./draw.mjs";
import { buildPlan, flipEnabled, swapDestinations } from "./read.mjs";

const here = dirname(fileURLToPath(import.meta.url));

function element(tag, id, text = "") {
  const node = {
    tag,
    textContent: text,
    disabled: false,
    dataset: {},
    children: [],
    style: { props: {}, setProperty(name, value) { this.props[name] = value; } },
    attributes: {},
    setAttribute(name, value) { this.attributes[name] = String(value); },
    getAttribute(name) { return Object.hasOwn(this.attributes, name) ? this.attributes[name] : null; },
    removeAttribute(name) { delete this.attributes[name]; },
  };
  if (id) node.dataset.modelNode = id;
  return node;
}

test("the drawer paints the lowered fields and ignores source, caption, and residuals", () => {
  const button = element("button", "b", "Other");
  const link = element("a", "a", "Lane");
  const root = element("section", "root");
  root.children.push(button, link);
  const plan = {
    nodes: [
      {
        id: "b",
        supported: true,
        operation: "button",
        fields: { label: "Lane", enabled: false, action: "go" },
        caption: "Ignore",
        source: { residual: { label: "Source" } },
        platformFields: { color: "red" },
      },
      {
        id: "a",
        supported: true,
        operation: "link",
        fields: { destination: "/from-plan" },
        caption: "Lane",
        source: { residual: { destination: "/from-source" } },
        platformFields: { color: "red" },
      },
    ],
  };
  const applied = applyCard(root, plan);
  assert.equal(applied.applied, true);
  assert.deepEqual(applied.painted, ["b", "a"]);
  assert.equal(button.textContent, "Lane");
  assert.equal(button.disabled, true);
  assert.equal(button.dataset.action, "go");
  assert.equal(button.style.props.color, undefined);
  assert.equal(link.textContent, "Lane");
  assert.equal(link.dataset.destination, "/from-plan");
  assert.equal(link.getAttribute("href"), null);
  assert.equal(link.style.props.color, undefined);
  const exposed = applyCard(root, plan, { exposeHref: true });
  assert.equal(exposed.applied, true);
  assert.equal(link.getAttribute("href"), "/from-plan");
});

test("a plan-only enabled flip and destination swap are what the card paints", () => {
  const shared = sharedButtons();
  const plan = buildPlan(shared.model, shared.first);
  const flipped = flipEnabled(plan, shared.nodeId);
  const first = element("section", shared.first + "@0");
  const second = element("section", shared.second + "@0");
  const left = element("button", shared.nodeId, "Lane");
  const right = element("button", shared.nodeId, "Lane");
  first.children.push(left);
  second.children.push(right);
  assert.equal(applyCard(first, flipped).applied, true);
  assert.equal(left.disabled, false);
  assert.equal(right.disabled, false);
  assert.equal(right.textContent, "Lane");
  assert.equal(applyCard(second, plan).applied, true);
  assert.equal(left.disabled, false);
  assert.equal(right.disabled, true);

  const sample = identicalCaptions();
  const links = buildPlan(sample.model, sample.componentId);
  const swapped = swapDestinations(links);
  const nav = element("nav", "sample@0");
  const north = element("a", "sample@0.0", sample.caption);
  const south = element("a", "sample@0.1", sample.caption);
  nav.children.push(north, south);
  const other = element("nav", "other");
  const twin = element("a", "sample@0.0", sample.caption);
  other.children.push(twin);
  assert.equal(applyCard(nav, swapped).applied, true);
  assert.equal(north.textContent, sample.caption);
  assert.equal(south.textContent, sample.caption);
  assert.equal(north.dataset.destination, "/south");
  assert.equal(south.dataset.destination, "/north");
  assert.equal(twin.dataset.destination, undefined);
  assert.equal(twin.textContent, sample.caption);
});

test("unclaimed declarations and default link decoration are refused", () => {
  const node = element("a", "a");
  const result = applyDeclarations(node, [
    { property: "margin-right", value: "12px", claimed: false },
    { property: "text-decoration", value: "underline", claimed: true },
    { property: "margin-left", value: "4px", claimed: true },
  ]);
  assert.deepEqual(result.applied, ["margin-left"]);
  assert.deepEqual(result.refused, ["margin-right", "text-decoration"]);
  assert.equal(node.style.props["margin-right"], undefined);
  assert.equal(node.style.props["text-decoration"], undefined);
  assert.equal(node.style.props["margin-left"], "4px");
});

test("reusable adapters do not bake in fixture paths, captions, colors, or underlines", () => {
  for (const name of ["read.mjs", "draw.mjs", "provenance.mjs"]) {
    const text = readFileSync(join(here, name), "utf8");
    assert.equal(text.includes("/inbox"), false, name);
    assert.equal(text.includes("/archive"), false, name);
    assert.equal(text.includes("#921c36"), false, name);
    assert.equal(text.includes("#1d4e89"), false, name);
    assert.equal(text.includes("underline"), false, name);
    assert.equal(text.includes(".tight"), false, name);
  }
});
