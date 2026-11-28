// Evidence for style.default and length.resolve only.
// Replay values come from the frozen model and its sidecar CSS or the frozen
// negative stylesheet. Capture viewports are the run39 pair (390 and 1440).
// Measured Chrome boxes are recorded after paint and are not written back.
import { spawn, execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createServer } from "node:http";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { extname, join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const repo = process.env.REPO || join(here, "../../..");
const fixturesRoot = join(repo, "experiments/run39-rule-fixtures");
const wrapperPath = join(repo, "experiments/wrapper-followup/web/wrapper.mjs");
const evidence = join(here, "evidence");
const raw = join(evidence, "raw");
const widths = [[390, 844], [1440, 920]];
const crop = { w: 360, h: 300 };
const channelDelta = 20;
const nonblankMin = 20;
const negativeMin = 30;
const rectTol = 1;

const pages = [
  {
    id: "style.default",
    file: "style-default",
    probes: [
      { name: "init", sel: "section > div", index: 0, specified: ["display", "width", "height", "background-color"], computed: ["display", "width", "height", "backgroundColor", "fontSize", "fontFamily"] },
      { name: "revert", sel: "section > div", index: 1, specified: ["display", "width", "height", "background-color"], computed: ["display", "width", "height", "backgroundColor"] },
      { name: "wrap", sel: "section > div", index: 2, specified: ["color"], computed: ["color", "display"] },
      { name: "plain", sel: "section span", index: 0, specified: ["color"], computed: ["color"] },
      { name: "kid", sel: "section span", index: 1, specified: ["color"], computed: ["color"] },
      { name: "sib", sel: "section span", index: 2, specified: ["color"], computed: ["color"] },
    ],
  },
  {
    id: "length.resolve",
    file: "length-resolve",
    probes: [
      { name: "bound", sel: "section", index: 0, specified: ["width", "font-size"], computed: ["width", "fontSize"] },
      { name: "pct", sel: "section > div", index: 0, specified: ["width", "height"], computed: ["width", "height", "backgroundColor"] },
      { name: "em", sel: "section > div", index: 1, specified: ["width", "height"], computed: ["width", "height", "backgroundColor"] },
      { name: "rem", sel: "section > div", index: 2, specified: ["width", "height"], computed: ["width", "height", "backgroundColor"] },
      { name: "vw", sel: "section > div", index: 3, specified: ["width", "height"], computed: ["width", "height", "backgroundColor"] },
    ],
  },
];

function sha256(bytes) {
  return createHash("sha256").update(bytes).digest("hex");
}
function fileSha(path) {
  return existsSync(path) ? sha256(readFileSync(path)) : null;
}
function pngSize(bytes) {
  if (bytes.length < 24 || bytes.toString("ascii", 1, 4) !== "PNG") return null;
  return { w: bytes.readUInt32BE(16), h: bytes.readUInt32BE(20) };
}
function parseRules(css) {
  const rules = [];
  const re = /([^{}]+)\{([^{}]+)\}/g;
  let match;
  while ((match = re.exec(css))) {
    const decls = [];
    for (const part of match[2].split(";")) {
      const text = part.trim();
      if (!text) continue;
      const colon = text.indexOf(":");
      if (colon < 0) continue;
      decls.push({ property: text.slice(0, colon).trim(), value: text.slice(colon + 1).trim(), raw: text });
    }
    rules.push({ selector: match[1].trim(), decls });
  }
  return rules;
}
function decl(rules, selector, property) {
  return rules.find((rule) => rule.selector === selector)?.decls.find((item) => item.property === property) || null;
}
function keywordOf(fact) {
  const text = fact.valueText || "";
  if (!text) return null;
  const raw = text.includes(":") ? text.slice(text.indexOf(":") + 1) : text;
  const value = raw.replace(/;$/, "").trim();
  return value || null;
}
function walk(node, acc) {
  if (!node || typeof node !== "object") return;
  if (node.kind === "element") {
    for (const item of node.style || []) {
      acc.facts.push({
        nodeId: node.id,
        tag: node.tag,
        property: item.property,
        kind: item.value?.kind ?? null,
        valueText: item.value?.text ?? null,
        length: item.value?.kind === "length" ? { value: item.value.value, unit: item.value.unit ?? null } : null,
        color: item.value?.kind === "color" ? item.value.value : null,
        reason: item.value?.reason ?? null,
        fromText: item.from?.text ?? null,
        file: item.from?.location?.file ?? null,
        line: item.from?.location?.line ?? null,
        column: item.from?.location?.column ?? null,
      });
    }
    for (const item of node.unresolvedStyle || []) {
      acc.unresolvedStyle.push({
        nodeId: node.id,
        tag: node.tag,
        syntax: item.syntax ?? null,
        text: item.text ?? null,
        reason: item.reason ?? null,
        file: item.location?.file ?? null,
        line: item.location?.line ?? null,
      });
    }
  }
  for (const child of node.children || []) walk(child, acc);
}
function classNode(acc, name) {
  const hits = acc.unresolvedStyle.filter((item) => item.syntax === "class" && item.text === name);
  return hits.length === 1 ? hits[0].nodeId : null;
}
function factByKeyword(acc, property, keyword) {
  return acc.facts.find((fact) => fact.property === property && keywordOf(fact) === keyword) || null;
}
function wrapperView(source, rules) {
  if (!source) return { present: false, declarations: [] };
  const mapped = [...source.matchAll(/\['([a-z0-9-]+)',\s*\[/g)].map((item) => item[1]);
  const paintMatch = source.match(/paint=new Set\(\[([^\]]*)\]\)/);
  const paint = paintMatch ? (paintMatch[1].match(/[a-z0-9-]+/g) || []) : [];
  const declarations = [];
  for (const rule of rules) {
    const classOk = /^\.[\w-]+$/.test(rule.selector);
    if (!classOk) {
      declarations.push({ selector: rule.selector, status: "unsupported-selector", declarations: rule.decls.map((item) => item.raw) });
      continue;
    }
    for (const item of rule.decls) {
      let status = "unmapped-silent";
      if (mapped.includes(item.property)) status = "mapped";
      else if (paint.includes(item.property)) status = "paint";
      declarations.push({ selector: rule.selector, property: item.property, value: item.value, status });
    }
  }
  return { present: true, mapped, paint, paintParsed: !!paintMatch, declarations };
}
function requireCorpus(value, corpus, label) {
  if (!corpus.has(value)) throw Error(`refusing value outside authored files: ${label}=${value}`);
  return value;
}
function assignment(nodeId, property, value, origin, corpus) {
  return { nodeId, property, value: requireCorpus(value, corpus, origin), origin };
}

function loadPage(page) {
  const modelPath = join(fixturesRoot, "evidence/models", `${page.file}-390.json`);
  const modelWidePath = join(fixturesRoot, "evidence/models", `${page.file}-1440.json`);
  const cssPath = join(fixturesRoot, "source/pkg/src", `${page.file}.css`);
  const oraclePath = join(fixturesRoot, "source/oracle", `${page.file}.html`);
  const negativePath = join(fixturesRoot, "source/oracle", `${page.file}.negative.html`);
  const model = JSON.parse(readFileSync(modelPath, "utf8"));
  const acc = { facts: [], unresolvedStyle: [] };
  for (const component of model.components || []) walk(component.root, acc);
  const css = readFileSync(cssPath, "utf8");
  const cssHash = sha256(css);
  const listed = (model.files || []).find((file) => file.path === `src/${page.file}.css`);
  const sidecarTrusted = listed?.sha256 === cssHash;
  const rules = sidecarTrusted ? parseRules(css) : [];
  const negative = readFileSync(negativePath, "utf8");
  const negativeStyle = negative.match(/<style>([\s\S]*?)<\/style>/)?.[1] || "";
  const negativeRules = parseRules(negativeStyle);
  const corpus = new Set();
  for (const fact of acc.facts) {
    const keyword = keywordOf(fact);
    if (keyword) corpus.add(keyword);
    if (fact.color) corpus.add(fact.color);
  }
  for (const rule of rules) for (const item of rule.decls) corpus.add(item.value);
  for (const rule of negativeRules) for (const item of rule.decls) corpus.add(item.value);
  const normDecl = (text) => (text || "").replace(/;$/, "").replace(/\s+/g, "").trim();
  const attached = new Set(acc.facts.map((fact) => normDecl(fact.fromText)));
  const sidecarOnly = [];
  for (const rule of rules) {
    for (const item of rule.decls) {
      if (!attached.has(normDecl(item.raw))) sidecarOnly.push({ selector: rule.selector, property: item.property, value: item.value, raw: item.raw });
    }
  }
  return {
    ...page,
    model,
    modelText: readFileSync(modelPath, "utf8"),
    componentId: model.components?.[0]?.id ?? null,
    css,
    rules,
    negativeRules,
    sidecarTrusted,
    sidecarOnly,
    acc,
    corpus,
    hashes: {
      model390: fileSha(modelPath),
      model1440: fileSha(modelWidePath),
      css: cssHash,
      cssListed: listed?.sha256 ?? null,
      oracle: fileSha(oraclePath),
      negative: fileSha(negativePath),
    },
  };
}

function buildStyleArms(page) {
  const { acc, corpus, negativeRules } = page;
  const init = factByKeyword(acc, "display", "initial");
  const revert = factByKeyword(acc, "display", "revert");
  const inherit = factByKeyword(acc, "color", "inherit");
  const unset = factByKeyword(acc, "color", "unset");
  const initNode = classNode(acc, "init");
  const revertNode = classNode(acc, "revert");
  const kidNode = classNode(acc, "kid");
  const sibNode = classNode(acc, "sib");
  const wrapNode = classNode(acc, "wrap");
  const blockInit = decl(negativeRules, ".init", "display");
  const blockRevert = decl(negativeRules, ".revert", "display");
  const wrapColor = decl(negativeRules, ".wrap", "color");
  const missing = [];
  const need = [
    ["init fact", init],
    ["revert fact", revert],
    ["inherit fact", inherit],
    ["unset fact", unset],
    ["init node", initNode],
    ["revert node", revertNode],
    ["kid node", kidNode],
    ["sib node", sibNode],
    ["wrap node", wrapNode],
    ["negative .init display", blockInit],
    ["negative .revert display", blockRevert],
    ["negative .wrap color", wrapColor],
  ];
  for (const [label, value] of need) if (!value) missing.push(label);
  if (missing.length) return { missing, arms: [{ name: "untouched", sets: [], root: null }] };
  const initialSet = assignment(init.nodeId, "display", keywordOf(init), "model display initial", corpus);
  const revertSet = assignment(revert.nodeId, "display", keywordOf(revert), "model display revert", corpus);
  const inheritSet = assignment(inherit.nodeId, "color", keywordOf(inherit), "model color inherit", corpus);
  const unsetSet = assignment(unset.nodeId, "color", keywordOf(unset), "model color unset", corpus);
  const uaInit = assignment(initNode, "display", blockInit.value, "negative .init display", corpus);
  const uaRevert = assignment(revertNode, "display", blockRevert.value, "negative .revert display", corpus);
  return {
    missing,
    arms: [
      { name: "untouched", sets: [], root: null },
      { name: "initial-display", sets: [initialSet], root: null },
      { name: "inherit-unset", sets: [inheritSet, unsetSet], root: null },
      { name: "revert", sets: [revertSet], root: null },
      { name: "ua-block", sets: [uaInit, uaRevert], root: null },
      { name: "authored", sets: [initialSet, revertSet, inheritSet, unsetSet], root: null },
      { name: "authored-repeat", sets: [initialSet, revertSet, inheritSet, unsetSet], root: null },
      { name: "revert-as-initial", sets: [assignment(revert.nodeId, "display", keywordOf(init), "control: initial keyword on revert node", corpus)], root: null },
      { name: "initial-as-block", sets: [uaInit], root: null },
      { name: "parent-shift", sets: [assignment(wrapNode, "color", wrapColor.value, "negative .wrap color", corpus), inheritSet, unsetSet], root: null },
      { name: "unset-as-initial", sets: [assignment(sibNode, "color", keywordOf(init), "control: initial keyword on sib color", corpus)], root: null },
    ],
  };
}

function buildLengthArms(page) {
  const { acc, corpus, rules, sidecarTrusted, sidecarOnly } = page;
  const vw = acc.facts.find((fact) => fact.property === "width" && keywordOf(fact) === "10vw") || null;
  const root = sidecarOnly.find((item) => item.selector === "html" && item.property === "font-size") || null;
  const missing = [];
  if (!vw) missing.push("unresolved 10vw width fact");
  if (!sidecarTrusted) missing.push("sidecar css hash does not match the model file record");
  if (!root) missing.push("sidecar html font-size");
  const ruleSelectors = rules.map((rule) => rule.selector);
  if (sidecarTrusted && !ruleSelectors.includes("html")) missing.push("html selector absent from sidecar");
  const arms = [{ name: "untouched", sets: [], root: null }];
  if (root) {
    const value = requireCorpus(root.value, corpus, "sidecar html font-size");
    arms.push({ name: "root-font", sets: [], root: { property: "font-size", value, origin: "sidecar html font-size" } });
  }
  if (vw) {
    const set = assignment(vw.nodeId, "width", keywordOf(vw), "model width 10vw", corpus);
    arms.push({ name: "viewport", sets: [set], root: null });
  }
  if (root && vw) {
    arms.push({
      name: "both",
      sets: [assignment(vw.nodeId, "width", keywordOf(vw), "model width 10vw", corpus)],
      root: { property: "font-size", value: requireCorpus(root.value, corpus, "sidecar html font-size"), origin: "sidecar html font-size" },
    });
    arms.push({
      name: "both-repeat",
      sets: [assignment(vw.nodeId, "width", keywordOf(vw), "model width 10vw", corpus)],
      root: { property: "font-size", value: requireCorpus(root.value, corpus, "sidecar html font-size"), origin: "sidecar html font-size" },
    });
  }
  return { missing, arms, root, vw };
}

function probeSource(specs) {
  return `(() => {
    const specs = ${JSON.stringify(specs)};
    const doc = document.querySelector("#card") ? document.querySelector("#card").contentDocument : document;
    const view = doc.defaultView;
    const out = specs.map((spec) => {
      const all = [...doc.querySelectorAll(spec.sel)];
      const el = all[spec.index || 0];
      if (!el) return { name: spec.name, missing: true, count: all.length };
      const style = view.getComputedStyle(el);
      const rect = el.getBoundingClientRect();
      const specified = {};
      for (const key of spec.specified || []) specified[key] = el.style.getPropertyValue(key);
      const computed = {};
      for (const key of spec.computed || []) computed[key] = style[key];
      return {
        name: spec.name,
        tag: el.tagName,
        modelNode: el.dataset ? el.dataset.modelNode || null : null,
        rect: { x: rect.x, y: rect.y, width: rect.width, height: rect.height },
        specified,
        computed,
      };
    });
    return {
      probes: out,
      viewport: { innerWidth: view.innerWidth, innerHeight: view.innerHeight },
      root: {
        specified: doc.documentElement.style.fontSize || "",
        computed: view.getComputedStyle(doc.documentElement).fontSize,
      },
    };
  })()`;
}

function cardSource(page, arm, width, height) {
  return `(async () => {
    const text = ${JSON.stringify(page.modelText)};
    const model = dui.readModel(text);
    const drawn = dui.drawModel(model, ${JSON.stringify(page.componentId)});
    const frame = document.querySelector("#card");
    frame.style.width = ${JSON.stringify(width + "px")};
    frame.style.height = ${JSON.stringify(height + "px")};
    const ready = new Promise((resolve) => {
      frame.onload = () => resolve(true);
      frame.srcdoc = drawn.html;
      setTimeout(() => {
        if (frame.contentDocument && frame.contentDocument.body && frame.contentDocument.body.childElementCount) resolve(true);
      }, 200);
    });
    await Promise.race([ready, new Promise((_, reject) => setTimeout(() => reject(Error("srcdoc timeout")), 4000))]);
    const doc = frame.contentDocument;
    const arm = ${JSON.stringify(arm)};
    const applied = [];
    const absent = [];
    for (const set of arm.sets || []) {
      const el = doc.querySelector('[data-model-node="' + CSS.escape(set.nodeId) + '"]');
      if (!el) { absent.push(set.nodeId); continue; }
      el.style.setProperty(set.property, set.value);
      applied.push({ nodeId: set.nodeId, property: set.property, value: set.value, origin: set.origin });
    }
    if (arm.root) {
      doc.documentElement.style.setProperty(arm.root.property, arm.root.value);
      applied.push({ nodeId: null, property: arm.root.property, value: arm.root.value, origin: arm.root.origin });
    }
    if (doc.fonts) await doc.fonts.ready;
    await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)));
    const reading = ${probeSource(page.probes)};
    return { unresolved: drawn.unresolved, applied, absent, reading };
  })()`;
}

function rectOf(reading, name) {
  return reading?.probes?.find((probe) => probe.name === name)?.rect || null;
}
function field(reading, name, group, key) {
  return reading?.probes?.find((probe) => probe.name === name)?.[group]?.[key] ?? null;
}
function near(a, b, tol = rectTol) {
  return typeof a === "number" && typeof b === "number" && Math.abs(a - b) <= tol;
}
function changed(a, b, tol = rectTol) {
  return typeof a === "number" && typeof b === "number" && Math.abs(a - b) > tol;
}
function widthOf(reading, name) {
  return rectOf(reading, name)?.width ?? null;
}

function styleChecks(byArm, chrome, negative) {
  const init = (name) => widthOf(byArm[name], "init");
  const rev = (name) => widthOf(byArm[name], "revert");
  return {
    initialSeparatesFromUntouched: changed(init("initial-display"), init("untouched")),
    initialNearChrome: near(init("initial-display"), widthOf(chrome, "init"), 2),
    initialDiffersFromUaBlock: changed(init("initial-display"), init("ua-block")),
    revertNearChrome: near(rev("revert"), widthOf(chrome, "revert")),
    revertNearUaBlock: near(rev("revert"), rev("ua-block")),
    revertSpecified: field(byArm.revert, "revert", "specified", "display"),
    uaSpecified: field(byArm["ua-block"], "revert", "specified", "display"),
    revertSpecifiedDiffersFromUa: field(byArm.revert, "revert", "specified", "display") !== field(byArm["ua-block"], "revert", "specified", "display"),
    revertAsInitialDiffers: changed(rev("revert-as-initial"), widthOf(chrome, "revert")),
    initialAsBlockDiffersFromChrome: changed(init("initial-as-block"), widthOf(chrome, "init")),
    inheritSpecified: field(byArm["inherit-unset"], "kid", "specified", "color"),
    unsetSpecified: field(byArm["inherit-unset"], "sib", "specified", "color"),
    parentShiftKidTracksWrap: field(byArm["parent-shift"], "kid", "computed", "color") === field(byArm["parent-shift"], "wrap", "computed", "color"),
    parentShiftSibTracksWrap: field(byArm["parent-shift"], "sib", "computed", "color") === field(byArm["parent-shift"], "wrap", "computed", "color"),
    parentShiftDiffersFromUntouched: field(byArm["parent-shift"], "wrap", "computed", "color") !== field(byArm.untouched, "wrap", "computed", "color"),
    unsetAsInitialDiffers: field(byArm["unset-as-initial"], "sib", "computed", "color") !== field(byArm["unset-as-initial"], "kid", "computed", "color"),
    negativeKid: field(negative, "kid", "computed", "color"),
    negativeSib: field(negative, "sib", "computed", "color"),
    negativeWrap: field(negative, "wrap", "computed", "color"),
    negativeUnsetMatchesInherit: field(negative, "kid", "computed", "color") != null && field(negative, "kid", "computed", "color") === field(negative, "sib", "computed", "color") && field(negative, "kid", "computed", "color") === field(negative, "wrap", "computed", "color"),
  };
}

function lengthChecks(byArm, chrome, viewportWidth) {
  const w = (arm, name) => widthOf(byArm[arm], name);
  return {
    viewportWidth,
    rootChangesRem: changed(w("root-font", "rem"), w("untouched", "rem")),
    rootPreservesVw: near(w("root-font", "vw"), w("untouched", "vw")),
    rootPreservesEm: near(w("root-font", "em"), w("untouched", "em")),
    rootPreservesPct: near(w("root-font", "pct"), w("untouched", "pct")),
    viewportChangesVw: changed(w("viewport", "vw"), w("untouched", "vw")),
    viewportPreservesRem: near(w("viewport", "rem"), w("untouched", "rem")),
    viewportPreservesEm: near(w("viewport", "em"), w("untouched", "em")),
    viewportPreservesPct: near(w("viewport", "pct"), w("untouched", "pct")),
    bothChangesRem: changed(w("both", "rem"), w("untouched", "rem")),
    bothChangesVw: changed(w("both", "vw"), w("untouched", "vw")),
    bothRemNearChrome: near(w("both", "rem"), widthOf(chrome, "rem")),
    bothVwNearChrome: near(w("both", "vw"), widthOf(chrome, "vw")),
    bothEmNearChrome: near(w("both", "em"), widthOf(chrome, "em")),
    bothPctNearChrome: near(w("both", "pct"), widthOf(chrome, "pct")),
    authoredPrediction: {
      pct: "50% of the model parent width 200px",
      em: "8em of the model parent font-size 10px",
      remWithSidecarRoot: "4rem of the sidecar html font-size 20px",
      vw: `10vw of the capture viewport ${viewportWidth}px`,
    },
  };
}

function chainFor(page, readings) {
  const rows = [];
  for (const fact of page.acc.facts) {
    const keyword = keywordOf(fact);
    rows.push({
      source: { file: fact.file, line: fact.line, column: fact.column, text: fact.fromText },
      fact: { nodeId: fact.nodeId, tag: fact.tag, property: fact.property, kind: fact.kind, valueText: fact.valueText, length: fact.length, color: fact.color, reason: fact.reason, keyword },
      inModel: true,
    });
  }
  for (const item of page.sidecarOnly) {
    rows.push({
      source: { selector: item.selector, text: item.raw },
      fact: { inModel: false, property: item.property, value: item.value },
      inModel: false,
    });
  }
  const armName = page.id === "style.default" ? "authored" : "both";
  const arm = readings[armName];
  const untouched = readings.untouched;
  for (const row of rows) {
    const name = row.fact.nodeId ? classNameFor(page, row.fact.nodeId) : null;
    row.style = {
      untouched: name ? { specified: untouched?.probes?.find((probe) => probe.name === name)?.specified ?? null, computed: untouched?.probes?.find((probe) => probe.name === name)?.computed ?? null } : untouched?.root ?? null,
      arm: name ? { specified: arm?.probes?.find((probe) => probe.name === name)?.specified ?? null, computed: arm?.probes?.find((probe) => probe.name === name)?.computed ?? null } : arm?.root ?? null,
    };
    row.usedBox = {
      untouched: name ? rectOf(untouched, name) : null,
      arm: name ? rectOf(arm, name) : null,
    };
  }
  return rows;
}
function classNameFor(page, nodeId) {
  const hit = page.acc.unresolvedStyle.find((item) => item.nodeId === nodeId && item.syntax === "class");
  if (hit?.text === "bound") return "bound";
  if (hit?.text && page.probes.some((probe) => probe.name === hit.text)) return hit.text;
  if (page.id === "length.resolve") {
    const order = ["pct", "em", "rem", "vw"];
    const ids = page.acc.facts.filter((fact) => fact.property === "width" && fact.tag === "div").map((fact) => fact.nodeId);
    const index = [...new Set(ids)].indexOf(nodeId);
    return order[index] || null;
  }
  return null;
}

const uname = execFileSync("uname", ["-srm"], { encoding: "utf8" }).trim();
const wrapperSource = existsSync(wrapperPath) ? readFileSync(wrapperPath, "utf8") : null;
const loaded = pages.map(loadPage);
const plans = {};
for (const page of loaded) {
  const built = page.id === "style.default" ? buildStyleArms(page) : buildLengthArms(page);
  page.built = built;
  plans[page.id] = {
    componentId: page.componentId,
    hashes: page.hashes,
    sidecarTrusted: page.sidecarTrusted,
    facts: page.acc.facts,
    unresolvedStyle: page.acc.unresolvedStyle,
    sidecarOnly: page.sidecarOnly,
    preserved: page.acc.facts.filter((fact) => fact.kind === "length" || fact.kind === "color").map((fact) => ({ nodeId: fact.nodeId, property: fact.property, kind: fact.kind, length: fact.length, color: fact.color, fromText: fact.fromText })),
    missing: page.acc.facts.filter((fact) => fact.kind === "unresolved").map((fact) => ({ nodeId: fact.nodeId, property: fact.property, valueText: fact.valueText, reason: fact.reason, fromText: fact.fromText })),
    wrapper: wrapperView(wrapperSource, page.rules),
    armMissing: built.missing,
    arms: built.arms,
  };
}
mkdirSync(raw, { recursive: true });
writeFileSync(join(evidence, "facts.json"), JSON.stringify({
  uname,
  node: process.version,
  bundleSha256: fileSha(join(fixturesRoot, "bundle.js")),
  wrapperSha256: fileSha(wrapperPath),
  widths,
  crop,
  channelDelta,
  plans,
}, null, 2));
console.log("facts", loaded.map((page) => [page.id, page.built.arms.map((arm) => arm.name).join(","), "missing", page.built.missing.join("|") || "none"].join(" ")).join("\n"));
if (process.env.FACTS_ONLY === "1") process.exit(0);
if (uname.startsWith("Darwin")) {
  console.error("refusing capture on Mac");
  process.exit(2);
}

const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript", ".json": "application/json", ".png": "image/png", ".css": "text/css" };
const server = createServer((req, res) => {
  const url = new URL(req.url, "http://127.0.0.1");
  if (url.pathname === "/harness.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff;overflow:hidden}iframe{border:0;display:block;position:absolute;left:0;top:0}</style><iframe id=card></iframe><script src=/bundle.js></script>");
  }
  if (url.pathname === "/blank.html") {
    res.setHeader("content-type", "text/html; charset=utf-8");
    return res.end("<!doctype html><meta charset=utf-8><style>html,body{margin:0;background:#fff}</style>");
  }
  const rel = decodeURIComponent(url.pathname).replace(/^\/+/, "");
  let file = null;
  if (rel === "bundle.js") file = join(fixturesRoot, "bundle.js");
  else if (rel.startsWith("oracle/")) file = join(fixturesRoot, "source/oracle", rel.slice("oracle/".length));
  else if (rel.startsWith("raw/")) file = join(raw, rel.slice("raw/".length));
  if (!file || file.includes("..") || !existsSync(file)) { res.writeHead(404); return res.end("missing"); }
  res.setHeader("content-type", types[extname(file)] || "application/octet-stream");
  res.end(readFileSync(file));
});
await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;
const profile = join(tmpdir(), `web-default-units-${process.pid}`);
mkdirSync(profile, { recursive: true });
const chromePath = process.env.CHROME || "/usr/bin/google-chrome";
let debugLog = "";
const browser = spawn(chromePath, [
  "--headless=new", "--disable-gpu", "--no-sandbox", "--hide-scrollbars",
  "--force-device-scale-factor=1", "--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1",
  `--user-data-dir=${profile}`, "about:blank",
], { stdio: ["ignore", "ignore", "pipe"] });
const hashes = {};
function writePng(name, data) {
  const bytes = Buffer.from(data, "base64");
  writeFileSync(join(raw, name), bytes);
  hashes[name] = { sha256: sha256(bytes), size: pngSize(bytes), bytes: bytes.length };
}

const observations = { rows: {} };
let chromeVersion = null;
try {
  const wsUrl = await new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error("chrome debugging port did not open\n" + debugLog)), 20000);
    browser.stderr.on("data", (buf) => {
      debugLog += buf;
      const match = debugLog.match(/ws:\/\/127\.0\.0\.1:\d+\/devtools\/browser\/[^\s]+/);
      if (match) { clearTimeout(timer); resolve(match[0]); }
    });
  });
  const version = await (await fetch(wsUrl.replace("ws://", "http://").replace(/\/devtools\/browser\/.*$/, "/json/version"))).json();
  chromeVersion = version.Browser;
  const socket = new WebSocket(version.webSocketDebuggerUrl);
  await new Promise((resolve, reject) => { socket.onopen = resolve; socket.onerror = () => reject(Error("devtools socket")); });
  let seq = 0;
  const pending = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    if (!message.id || !pending.has(message.id)) return;
    const { resolve, reject } = pending.get(message.id);
    pending.delete(message.id);
    message.error ? reject(Error(JSON.stringify(message.error))) : resolve(message.result);
  };
  const send = (method, params = {}, sessionId) => new Promise((resolve, reject) => {
    const id = ++seq;
    pending.set(id, { resolve, reject });
    socket.send(JSON.stringify(sessionId ? { id, method, params, sessionId } : { id, method, params }));
  });
  const { targetId } = await send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await send("Target.attachToTarget", { targetId, flatten: true });
  await send("Page.enable", {}, sessionId);
  await send("Runtime.enable", {}, sessionId);
  await send("Emulation.setEmulatedMedia", { features: [
    { name: "prefers-color-scheme", value: "light" },
    { name: "prefers-reduced-motion", value: "reduce" },
  ] }, sessionId);
  async function evaluate(expression) {
    const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }, sessionId);
    if (exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text || "evaluate failed");
    return result.value;
  }
  async function open(url) {
    await send("Page.navigate", { url }, sessionId);
    await evaluate("document.readyState === 'complete' ? true : new Promise((resolve) => addEventListener('load', () => resolve(true), { once: true }))");
    await evaluate("document.fonts ? document.fonts.ready : true");
  }
  async function png(name) {
    const { data } = await send("Page.captureScreenshot", { format: "png", fromSurface: true }, sessionId);
    writePng(name, data);
  }
  async function size(width, height) {
    await send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: 1, mobile: false }, sessionId);
  }

  for (const [width, height] of widths) {
    await size(width, height);
    for (const page of loaded) {
      const slot = observations.rows[page.id] ?? (observations.rows[page.id] = {});
      const record = slot[String(width)] ?? (slot[String(width)] = { arms: {}, files: {} });
      await open(`${origin}/oracle/${page.file}.html`);
      record.chrome = await evaluate(probeSource(page.probes));
      await png(`${page.file}-${width}-chrome.png`);
      record.files.chrome = `${page.file}-${width}-chrome.png`;
      await open(`${origin}/oracle/${page.file}.html`);
      record.chromeRepeat = await evaluate(probeSource(page.probes));
      await png(`${page.file}-${width}-chrome-repeat.png`);
      record.files.chromeRepeat = `${page.file}-${width}-chrome-repeat.png`;
      await open(`${origin}/oracle/${page.file}.negative.html`);
      record.negative = await evaluate(probeSource(page.probes));
      await png(`${page.file}-${width}-negative.png`);
      record.files.negative = `${page.file}-${width}-negative.png`;
      for (const arm of page.built.arms) {
        await open(`${origin}/harness.html`);
        try {
          const drawn = await evaluate(cardSource(page, arm, width, height));
          record.arms[arm.name] = drawn;
          await png(`${page.file}-${width}-${arm.name}.png`);
          record.files[arm.name] = `${page.file}-${width}-${arm.name}.png`;
        } catch (error) {
          record.arms[arm.name] = { error: String(error) };
          console.log("arm fail", page.id, width, arm.name, String(error).split("\n")[0]);
        }
      }
      console.log("captured", page.id, width, Object.keys(record.files).length);
    }
  }

  const jobs = [];
  for (const page of loaded) for (const [width] of widths) jobs.push({ id: page.id, file: page.file, width, arms: page.built.arms.map((arm) => arm.name) });
  const metrics = await evaluate(`(async () => {
    const jobs = ${JSON.stringify(jobs)};
    const crop = ${JSON.stringify(crop)};
    const delta = ${channelDelta};
    const load = (name) => new Promise((resolve, reject) => {
      const image = new Image();
      image.onload = () => resolve(image);
      image.onerror = () => reject(Error(name));
      image.src = ${JSON.stringify(origin + "/raw/")} + name;
    });
    const pixels = (image) => {
      const canvas = document.createElement("canvas");
      canvas.width = image.naturalWidth; canvas.height = image.naturalHeight;
      const ctx = canvas.getContext("2d", { willReadFrequently: true });
      ctx.drawImage(image, 0, 0);
      return ctx.getImageData(0, 0, canvas.width, canvas.height);
    };
    const nonblank = (image, limit) => {
      const w = Math.min(image.width, limit ? limit.w : image.width);
      const h = Math.min(image.height, limit ? limit.h : image.height);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * image.width + x) * 4;
        if (image.data[i] < 250 || image.data[i + 1] < 250 || image.data[i + 2] < 250) n++;
      }
      return n;
    };
    const compare = (a, b, limit) => {
      const w = Math.min(a.width, b.width, limit ? limit.w : Infinity);
      const h = Math.min(a.height, b.height, limit ? limit.h : Infinity);
      let n = 0;
      for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
        const i = (y * a.width + x) * 4, j = (y * b.width + x) * 4;
        const d = Math.max(Math.abs(a.data[i] - b.data[j]), Math.abs(a.data[i + 1] - b.data[j + 1]), Math.abs(a.data[i + 2] - b.data[j + 2]));
        if (d > delta) n++;
      }
      return { mismatch: n, width: w, height: h, pixels: w * h, ratio: w * h ? n / (w * h) : 1 };
    };
    const one = async (name) => { try { return pixels(await load(name)); } catch { return null; } };
    const out = {};
    for (const job of jobs) {
      const chrome = await one(job.file + "-" + job.width + "-chrome.png");
      const repeat = await one(job.file + "-" + job.width + "-chrome-repeat.png");
      const negative = await one(job.file + "-" + job.width + "-negative.png");
      const names = ["chrome", "chromeRepeat", "negative", ...job.arms];
      const images = { chrome, chromeRepeat: repeat, negative };
      for (const arm of job.arms) images[arm] = await one(job.file + "-" + job.width + "-" + arm + ".png");
      const pack = (limit) => {
        const row = {
          chromeRepeat: chrome && repeat ? compare(chrome, repeat, limit) : null,
          negativeVsChrome: chrome && negative ? compare(negative, chrome, limit) : null,
        };
        for (const arm of job.arms) {
          row[arm + "VsChrome"] = chrome && images[arm] ? compare(images[arm], chrome, limit) : null;
          row[arm + "VsUntouched"] = images.untouched && images[arm] ? compare(images[arm], images.untouched, limit) : null;
        }
        return row;
      };
      const count = (image) => image && { whole: nonblank(image, null), crop: nonblank(image, crop) };
      const nonblankRow = {};
      for (const name of names) nonblankRow[name] = count(images[name]);
      const size = {};
      for (const name of names) size[name] = images[name] && [images[name].width, images[name].height];
      out[job.id + ":" + job.width] = { whole: pack(null), crop: pack(crop), nonblank: nonblankRow, size };
    }
    return out;
  })()`);

  const plates = {};
  for (const [width] of widths) {
    await size(1700, 1400);
    await open(`${origin}/blank.html`);
    const rows = [];
    for (const page of loaded) {
      const show = page.id === "style.default"
        ? ["untouched", "initial-display", "inherit-unset", "revert", "ua-block", "authored", "revert-as-initial", "initial-as-block", "parent-shift", "unset-as-initial"]
        : ["untouched", "root-font", "viewport", "both"];
      for (const arm of show) rows.push({ file: page.file, id: page.id, arm });
    }
    const plate = await evaluate(`(async () => {
      const rows = ${JSON.stringify(rows)};
      const width = ${width};
      const crop = ${JSON.stringify(crop)};
      const canvas = document.createElement("canvas");
      canvas.width = 220 + 3 * (crop.w + 8);
      canvas.height = 36 + rows.length * (crop.h + 8);
      const ctx = canvas.getContext("2d");
      ctx.fillStyle = "#fff"; ctx.fillRect(0, 0, canvas.width, canvas.height);
      ctx.fillStyle = "#1a1a1a"; ctx.font = "16px sans-serif";
      ctx.fillText("Chrome " + width + "    arm    arm-chrome >${channelDelta}    crop " + crop.w + "x" + crop.h, 8, 22);
      const load = (name) => new Promise((resolve, reject) => {
        const image = new Image();
        image.onload = () => resolve(image);
        image.onerror = () => reject(Error(name));
        image.src = ${JSON.stringify(origin + "/raw/")} + name;
      });
      for (let index = 0; index < rows.length; index++) {
        const y = 36 + index * (crop.h + 8);
        ctx.fillStyle = "#333"; ctx.font = "12px sans-serif";
        ctx.fillText(rows[index].id + " " + rows[index].arm, 8, y + 24);
        const chrome = await load(rows[index].file + "-" + width + "-chrome.png").catch(() => null);
        const arm = await load(rows[index].file + "-" + width + "-" + rows[index].arm + ".png").catch(() => null);
        if (chrome) ctx.drawImage(chrome, 0, 0, crop.w, crop.h, 220, y, crop.w, crop.h);
        if (arm) ctx.drawImage(arm, 0, 0, crop.w, crop.h, 220 + crop.w + 8, y, crop.w, crop.h);
        if (!chrome || !arm) continue;
        const a = document.createElement("canvas"); a.width = crop.w; a.height = crop.h;
        const b = document.createElement("canvas"); b.width = crop.w; b.height = crop.h;
        a.getContext("2d").drawImage(chrome, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        b.getContext("2d").drawImage(arm, 0, 0, crop.w, crop.h, 0, 0, crop.w, crop.h);
        const pa = a.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const pb = b.getContext("2d").getImageData(0, 0, crop.w, crop.h);
        const diff = a.getContext("2d").createImageData(crop.w, crop.h);
        for (let i = 0; i < pa.data.length; i += 4) {
          const d = Math.max(Math.abs(pa.data[i] - pb.data[i]), Math.abs(pa.data[i + 1] - pb.data[i + 1]), Math.abs(pa.data[i + 2] - pb.data[i + 2]));
          diff.data[i] = d > ${channelDelta} ? 220 : 245; diff.data[i + 1] = d > ${channelDelta} ? 40 : 245; diff.data[i + 2] = d > ${channelDelta} ? 40 : 245; diff.data[i + 3] = 255;
        }
        a.getContext("2d").putImageData(diff, 0, 0);
        ctx.drawImage(a, 220 + 2 * (crop.w + 8), y);
      }
      return canvas.toDataURL("image/png").split(",")[1];
    })()`);
    const plateName = `plate-${width}.png`;
    const bytes = Buffer.from(plate, "base64");
    writeFileSync(join(evidence, plateName), bytes);
    plates[plateName] = { sha256: sha256(bytes), size: pngSize(bytes), bytes: bytes.length };
    console.log("plate", width, plates[plateName].size);
  }

  const report = { chrome: chromeVersion, uname, node: process.version, widths: {}, plates, hashes };
  for (const [width] of widths) {
    report.widths[width] = {};
    for (const page of loaded) {
      const seen = observations.rows[page.id][String(width)];
      const metric = metrics[`${page.id}:${width}`];
      const byArm = {};
      for (const [name, value] of Object.entries(seen.arms)) byArm[name] = value.reading || null;
      const checks = page.id === "style.default"
        ? styleChecks(byArm, seen.chrome, seen.negative)
        : lengthChecks(byArm, seen.chrome, width);
      const cropMetric = metric?.crop || {};
      const gates = {
        "nonblank-chrome": (metric?.nonblank?.chrome?.whole || 0) > nonblankMin,
        "nonblank-untouched": (metric?.nonblank?.untouched?.whole || 0) > nonblankMin,
        "negative-control": (cropMetric.negativeVsChrome?.mismatch || 0) > negativeMin,
        "chrome-repeat-whole": (metric?.whole?.chromeRepeat?.mismatch ?? 1) === 0,
      };
      report.widths[width][page.id] = {
        files: seen.files,
        viewport: {
          chrome: seen.chrome?.viewport || null,
          untouched: byArm.untouched?.viewport || null,
          candidate: (page.id === "style.default" ? byArm.authored : byArm.both)?.viewport || null,
        },
        root: {
          chrome: seen.chrome?.root || null,
          untouched: byArm.untouched?.root || null,
          rootFont: byArm["root-font"]?.root || null,
          both: byArm.both?.root || null,
        },
        checks,
        gates,
        chain: chainFor(page, { ...byArm, chrome: seen.chrome }),
        pixels: metric,
        arms: seen.arms,
        chrome: seen.chrome,
        chromeRepeat: seen.chromeRepeat,
        negative: seen.negative,
      };
    }
  }
  writeFileSync(join(evidence, "observations.json"), JSON.stringify(observations, null, 2));
  writeFileSync(join(evidence, "results.json"), JSON.stringify(report, null, 2));
  const brief = {};
  for (const [width] of widths) {
    brief[width] = {};
    for (const page of loaded) {
      const item = report.widths[width][page.id];
      const candidate = page.id === "style.default" ? "authored" : "both";
      brief[width][page.id] = {
        gates: item.gates,
        checks: item.checks,
        cropCandidate: item.pixels?.crop?.[candidate + "VsChrome"] || null,
        wholeCandidate: item.pixels?.whole?.[candidate + "VsChrome"] || null,
        cropUntouched: item.pixels?.crop?.untouchedVsChrome || null,
        repeat: item.pixels?.whole?.chromeRepeat || null,
        negative: item.pixels?.crop?.negativeVsChrome || null,
        nonblank: item.pixels?.nonblank || null,
        viewport: item.viewport,
        root: item.root,
      };
    }
  }
  writeFileSync(join(evidence, "brief.json"), JSON.stringify({ chrome: chromeVersion, uname, node: process.version, bundleSha256: fileSha(join(fixturesRoot, "bundle.js")), plates, brief }, null, 2));
  console.log(JSON.stringify(brief));
} finally {
  browser.kill("SIGKILL");
  await new Promise((resolve) => server.close(resolve));
}
if (!chromeVersion) process.exit(1);
