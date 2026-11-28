// Pixel gates were fixed before the run: crop channel delta > 20, align under 5%.
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { rows } from "./fixtures.mjs";

const root = dirname(fileURLToPath(import.meta.url));
const obsPath = join(root, "evidence/observations.json");
const observations = existsSync(obsPath) ? JSON.parse(readFileSync(obsPath, "utf8")) : null;
const extract = JSON.parse(readFileSync(join(root, "evidence/extract.json"), "utf8"));

function walk(node, acc = []) {
  if (!node || typeof node !== "object") return acc;
  acc.push(node);
  for (const child of node.children || []) walk(child, acc);
  for (const arm of node.arms || []) for (const child of arm.children || []) walk(child, acc);
  return acc;
}
function load(file) {
  return JSON.parse(readFileSync(join(root, "evidence/models", file), "utf8"));
}
function component(model, id) {
  return model.components.find((item) => item.id === id);
}
function nodesOf(model, name) {
  const found = model.components.find((item) => item.name === name);
  return found ? walk(found.root) : [];
}
function decls(nodes) {
  return nodes.flatMap((node) => node.style || []);
}
function hasLength(nodes, property, value) {
  return decls(nodes).some((d) => d.property === property && d.value?.kind === "length" && d.value.value === value);
}
function hasKeyword(nodes, property, value) {
  return decls(nodes).some((d) => d.property === property && d.value?.kind === "keyword" && d.value.value === value);
}
function hasColor(nodes, value) {
  return decls(nodes).some((d) => d.value?.kind === "color" && d.value.value === value);
}
function hasNumber(nodes, property, value) {
  return decls(nodes).some((d) => d.property === property && d.value?.kind === "number" && d.value.value === value);
}
function unresolved(nodes) {
  const dropped = nodes.flatMap((node) => node.unresolvedStyle || []).map((item) => item.text);
  const values = decls(nodes).filter((d) => d.value?.kind === "unresolved").map((d) => d.value.text);
  return [...dropped, ...values];
}
function literalProp(nodes, key) {
  return nodes.flatMap((node) => {
    const expr = node.props?.[key];
    return expr?.kind === "literal" ? [expr.value] : [];
  });
}
function texts(nodes) {
  return nodes.flatMap((node) => (node.parts || []).map((part) => part.value).filter((value) => typeof value === "string"));
}
function probe(row, width, side, name) {
  if (!observations) return undefined;
  const record = observations.rows[row]?.[String(width)];
  const list = side === "card" ? record?.cardProbe?.probes : record?.chromeProbe;
  return list?.find((item) => item.name === name);
}
function metric(row, width) {
  if (!observations) return undefined;
  return observations.metrics?.[`${row}:${width}`];
}
function near(a, b, tol = 1) {
  return typeof a === "number" && typeof b === "number" && Math.abs(a - b) <= tol;
}
function check(list, name, pass, detail) {
  const needsChrome = /^(chrome-|focus-pixels|nonblank-|negative-control|pixel-align|pixel-recorded)/.test(name);
  if (needsChrome && !observations) list.push({ name, pass: null, detail: "not measured" });
  else list.push({ name, stage: needsChrome ? "capture" : "model", pass: !!pass, detail });
}

const report = {
  chrome: observations?.chrome ?? null,
  chromeMeasured: !!observations,
  extractor: null,
  rows: [],
};
for (const row of rows) {
  const info = extract.rows[row.id];
  const file = info.extracts.find((item) => item.file)?.file;
  const model = file ? load(file) : null;
  const other = info.extracts.map((item) => item.file).filter(Boolean);
  const nodes = model ? nodesOf(model, row.fn) : [];
  const checks = [];
  check(checks, "extracted", !!model, file || info.extracts.map((item) => item.stderr).join(" "));
  if (model && !report.extractor) report.extractor = model.extractor;
  if (other.length === 2) {
    const a = readFileSync(join(root, "evidence/models", other[0]));
    const b = readFileSync(join(root, "evidence/models", other[1]));
    check(checks, "width-repeat-json", a.equals(b), other.join(" vs "));
  }
  const facts = {
    tags: [...new Set(nodes.map((node) => node.tag).filter(Boolean))],
    properties: [...new Set(decls(nodes).map((d) => `${d.property}:${d.value?.kind}:${d.value?.value ?? d.value?.text ?? ""}`))].slice(0, 40),
    unresolved: unresolved(nodes).slice(0, 12),
    edges: (model?.edges || []).map((edge) => edge.to),
  };
  if (row.id === "flow.block") {
    check(checks, "margin-bottom-24", hasLength(nodes, "marginBottom", 24), facts.properties);
    check(checks, "margin-top-16", hasLength(nodes, "marginTop", 16), "");
    for (const width of [390, 1440]) {
      const a = probe(row.id, width, "chrome", "a"), b = probe(row.id, width, "chrome", "b");
      const gap = a?.rect && b?.rect ? b.rect.y - (a.rect.y + a.rect.height) : null;
      check(checks, `chrome-collapsed-gap-${width}`, near(gap, 24), gap);
    }
  }
  if (row.id === "flow.inline") {
    check(checks, "mixed-text", texts(nodes).some((text) => text.includes("가") && text.includes("A")), texts(nodes));
    check(checks, "icon-inline-block", hasKeyword(nodes, "display", "inline-block"), facts.properties);
    check(checks, "icon-color", hasColor(nodes, "#921c36"), "");
  }
  if (row.id === "layout.axis") {
    check(checks, "direction-row", hasKeyword(nodes, "direction", "row"), facts.properties);
    check(checks, "icon-width", hasLength(nodes, "width", 24), "");
    const narrow = probe(row.id, 390, "chrome", "label"), wide = probe(row.id, 1440, "chrome", "label");
    check(checks, "chrome-wraps-only-when-narrow", narrow?.rect && wide?.rect && narrow.rect.height > wide.rect.height + 4, { narrow: narrow?.rect?.height, wide: wide?.rect?.height });
  }
  if (row.id === "layout.grid") {
    check(checks, "display-grid", hasKeyword(nodes, "display", "grid"), facts.properties);
    check(checks, "adaptive-track", hasLength(nodes, "gridColumnMinimum", 80), facts.properties);
    check(checks, "span-not-encoded", unresolved(nodes).some((text) => text.includes("grid-column")), unresolved(nodes));
    const fit390 = probe(row.id, 390, "chrome", "fit"), fit1440 = probe(row.id, 1440, "chrome", "fit");
    check(checks, "chrome-adaptive-changes-with-width", fit390?.rect && fit1440?.rect && fit390.rect.height !== fit1440.rect.height, { narrow: fit390?.rect?.height, wide: fit1440?.rect?.height });
  }
  if (row.id === "layout.overlay") {
    check(checks, "absolute", hasKeyword(nodes, "position", "absolute"), facts.properties);
    check(checks, "offset", hasLength(nodes, "left", 24) && hasLength(nodes, "top", 16), "");
    for (const width of [390, 1440]) {
      const stage = probe(row.id, width, "chrome", "stage"), badge = probe(row.id, width, "chrome", "badge");
      const dx = stage?.rect && badge?.rect ? badge.rect.x - stage.rect.x : null;
      check(checks, `chrome-badge-in-parent-${width}`, near(dx, 24), dx);
    }
  }
  if (row.id === "text.run") {
    check(checks, "width-90", hasLength(nodes, "width", 90), facts.properties);
    check(checks, "line-height", hasLength(nodes, "lineHeight", 24), "");
    check(checks, "words", texts(nodes).some((text) => text.includes("Wrap")), texts(nodes));
    // The fixture is one borderless, padding-free block with an explicit line height.
    for (const width of [390, 1440]) {
      const run = probe(row.id, width, "chrome", "run");
      const lineBoxes = run?.rect?.height / Number.parseFloat(run?.style?.lineHeight);
      check(checks, `chrome-wraps-${width}`, Number.isInteger(lineBoxes) && lineBoxes > 1, lineBoxes);
    }
  }
  if (row.id === "image.fit") {
    check(checks, "img-element", nodes.some((node) => node.tag === "img"), facts.tags);
    check(checks, "object-fit-unresolved", unresolved(nodes).some((text) => text.includes("object-fit") || text.includes("objectFit")), unresolved(nodes));
    check(checks, "chrome-decodes-mark", probe(row.id, 390, "chrome", "img")?.box?.naturalWidth === 32, probe(row.id, 390, "chrome", "img")?.box);
  }
  if (row.id === "control.edit") {
    const values = literalProp(nodes, "defaultValue");
    check(checks, "empty-and-filled", values.includes("") && values.includes("Ada"), values);
    check(checks, "no-focus-condition", !JSON.stringify(model).includes('"focus"'), "static model");
    check(checks, "chrome-value", probe(row.id, 390, "chrome", "filled")?.attr?.value === "Ada", probe(row.id, 390, "chrome", "filled")?.attr);
    for (const width of [390, 1440]) {
      const focused = metric(row.id, width);
      check(checks, `focus-pixels-differ-${width}`, (focused?.focus?.mismatch || 0) > 30, focused?.focus);
    }
  }
  if (row.id === "control.action") {
    check(checks, "disabled-true", literalProp(nodes, "disabled").includes(true), literalProp(nodes, "disabled"));
    check(checks, "chrome-disabled", probe(row.id, 390, "chrome", "button")?.attr?.disabled === "", probe(row.id, 390, "chrome", "button")?.attr);
  }
  if (row.id === "list.items") {
    check(checks, "static-keys", literalProp(nodes, "key").includes("a") && literalProp(nodes, "key").includes("c"), literalProp(nodes, "key"));
    for (const name of ["Keyed", "Inserted"]) {
      const list = nodesOf(model, name).find((node) => node.kind === "list");
      check(checks, `${name}-key-path`, list?.key?.kind === "item" && (list.key.path || []).join(".") === "id", list?.key || null);
    }
  }
  if (row.id === "scroll.axis") {
    check(checks, "overflow-x-hidden", hasKeyword(nodes, "overflowX", "hidden"), facts.properties);
    check(checks, "overflow-auto-as-x", hasKeyword(nodes, "overflowX", "auto"), "");
    const y = probe(row.id, 390, "chrome", "y");
    check(checks, "chrome-vertical-clip", y?.scroll && y.scroll.scrollHeight > y.scroll.clientHeight, y?.scroll);
  }
  if (row.id === "navigation.destination") {
    const routes = (model?.edges || []).map((edge) => edge.to?.route).filter(Boolean).sort();
    check(checks, "two-routes", routes.join() === "/archive,/inbox", routes);
    check(checks, "no-back-stack", !JSON.stringify(model).includes("backStack"), "v1 has route edges only");
    check(checks, "chrome-hrefs", probe(row.id, 390, "chrome", "inbox")?.attr?.href === "/inbox" && probe(row.id, 390, "chrome", "archive")?.attr?.href === "/archive", "");
  }
  if (row.id === "style.winner") {
    check(checks, "important-color-wins", hasColor(nodes, "#921c36") && !hasColor(nodes, "#16745c"), facts.properties);
    check(checks, "important-padding-wins", hasLength(nodes, "paddingTop", 18) && !hasLength(nodes, "paddingTop", 4), "");
    const color = probe(row.id, 390, "chrome", "card")?.style?.backgroundColor;
    check(checks, "chrome-important-red", color === "rgb(146, 28, 54)", color);
  }
  if (row.id === "style.default") {
    check(checks, "parent-color", hasColor(nodes, "#921c36"), facts.properties);
    check(checks, "initial-unresolved", unresolved(nodes).some((text) => text.includes("initial")), unresolved(nodes));
    check(checks, "revert-unresolved", unresolved(nodes).some((text) => text.includes("revert")), unresolved(nodes));
    check(checks, "chrome-initial-inline", probe(row.id, 390, "chrome", "init")?.style?.display === "inline", probe(row.id, 390, "chrome", "init")?.style?.display);
    check(checks, "chrome-revert-block", probe(row.id, 390, "chrome", "revert")?.style?.display === "block", probe(row.id, 390, "chrome", "revert")?.style?.display);
    check(checks, "chrome-inherited", probe(row.id, 390, "chrome", "plain")?.style?.color === "rgb(146, 28, 54)", probe(row.id, 390, "chrome", "plain")?.style?.color);
  }
  if (row.id === "length.resolve") {
    check(checks, "percent-50", hasLength(nodes, "width", 50) && decls(nodes).some((d) => d.property === "width" && d.value?.unit === "percent"), facts.properties);
    check(checks, "em-8", decls(nodes).some((d) => d.property === "width" && d.value?.unit === "em" && d.value.value === 8), "");
    check(checks, "rem-4", decls(nodes).some((d) => d.property === "width" && d.value?.unit === "rem" && d.value.value === 4), "");
    check(checks, "vw-unresolved", unresolved(nodes).some((text) => text.includes("vw")), unresolved(nodes));
    const narrow = probe(row.id, 390, "chrome", "vw"), wide = probe(row.id, 1440, "chrome", "vw");
    check(checks, "chrome-vw-tracks-viewport", narrow?.rect && wide?.rect && wide.rect.width > narrow.rect.width + 50, { narrow: narrow?.rect?.width, wide: wide?.rect?.width });
    check(checks, "chrome-percent", near(probe(row.id, 390, "chrome", "pct")?.rect?.width, 100), probe(row.id, 390, "chrome", "pct")?.rect?.width);
    check(checks, "chrome-em", near(probe(row.id, 390, "chrome", "em")?.rect?.width, 80), probe(row.id, 390, "chrome", "em")?.rect?.width);
  }
  if (row.id === "paint.order") {
    check(checks, "nested-z", hasNumber(nodes, "zIndex", 2) && hasNumber(nodes, "zIndex", 1), facts.properties);
    const sample = metric(row.id, 390)?.sample?.chrome;
    check(checks, "chrome-intersection-green", sample && sample[1] > sample[0] && sample[1] > 80, sample);
  }
  for (const width of [390, 1440]) {
    const pixels = metric(row.id, width);
    check(checks, `nonblank-chrome-${width}`, (pixels?.nonblank.chrome || 0) > 20, pixels?.nonblank.chrome);
    check(checks, `nonblank-card-${width}`, (pixels?.nonblank.card || 0) > 20, pixels?.nonblank.card);
    check(checks, `negative-control-${width}`, (pixels?.negative.mismatch || 0) > 30, pixels?.negative);
    if (row.align) check(checks, `pixel-align-${width}`, pixels?.card && pixels.card.ratio < 0.05, pixels?.card);
    else check(checks, `pixel-recorded-${width}`, !!pixels?.card, pixels?.card);
  }
  report.rows.push({
    id: row.id,
    align: !!row.align,
    pass: checks.every((item) => item.pass === true),
    modelPass: checks.filter((item) => item.stage === "model").every((item) => item.pass),
    failed: checks.filter((item) => item.pass === false).map((item) => item.name),
    notMeasured: checks.filter((item) => item.pass === null).map((item) => item.name),
    checks,
    facts,
  });
}
report.passed = report.rows.filter((row) => row.pass).length;
report.modelPassed = report.rows.filter((row) => row.modelPass).length;
report.failed = report.rows.length - report.passed;
writeFileSync(join(root, "evidence/results.json"), JSON.stringify(report, null, 2));
console.log(`${report.passed}/${report.rows.length} rows passed every assertion; model ${report.modelPassed}/${report.rows.length}; chrome measured ${report.chromeMeasured}`);
for (const row of report.rows) console.log(row.modelPass ? "model-ok " : "MODEL-FAIL", row.id, row.failed.join(", "));
process.exit(!report.chromeMeasured ? 2 : report.failed ? 1 : 0);
