// Properties of GTK that choose what applies: the style sheet of a class or a theme, the
// page of a stack, the layout manager, the icon file, and what the desktop leaves to the
// window. The caller gives the sheet, the pages, the files and the settings.
//
// Facts: https://docs.gtk.org/gtk4/css-overview.html, css-properties.html,
// class.CssProvider.html, class.Stack.html, class.PopoverMenu.html, class.Settings.html,
// class.ApplicationWindow.html, class.MenuButton.html, class.CellAreaBox.html.
import { expandBundles, nativeBundles } from "./inputs.mts";
import { place } from "./observations.mts";
import { Missing } from "./missing-fact.mts";
import { measured } from "./gtk-places.mjs";

const appearance = (op, args) => place({ gtk: "appearance" }, { op, ...args });

// Keep the host's source, targeting information and unrecognized values.
// Only the selected GTK input paths cross the placement boundary.
let enumPaths;
// Expand concrete Pango members before applying enum names and desktop DPI.
// Leave references and opaque SDK values to the normal resolution pass.
function textMembers(facts) {
  const bundle = (fact) => fact.platform === "GTK" && !fact.problem && fact.unit === undefined &&
    nativeBundles.get("GTK/" + fact.path)?.type === "GTK/TextTag";
  if (!facts.some(bundle)) return facts;
  const defaults = [];
  const explicit = [];
  for (const fact of facts) {
    if (!bundle(fact)) {
      explicit.push(fact);
      continue;
    }
    const members = expandBundles([fact]);
    if (members.some((member) => member.path === fact.path)) {
      explicit.push(fact);
      continue;
    }
    const target = fact.path === "Settings.gtk-font-name" ? defaults : explicit;
    for (const member of members) target.push({ ...member, from: fact.from });
  }
  return [...defaults, ...explicit];
}

// Rust resolves method receivers and keeps the last write to each property.
// Sources and opaque values of unrelated facts stay with the host.
function applySetters(facts) {
  const method = (fact) => fact.platform === "GTK" && fact.path.includes(".set_") && !fact.dropped;
  if (!facts.some(method)) return facts;
  const changes = place({ gtk: "setters" }, facts.map((fact) => {
    if (fact.platform !== "GTK" || fact.dropped) return null;
    const { path, owner, on, state, styled, value, unit, problem } = fact;
    return { path, owner, on, state, styled, ...(method(fact) ? { value, unit, problem } : {}) };
  }));
  return facts.flatMap((fact, i) => changes[i].map((change) => {
    if (!change) return fact;
    const member = { ...fact, ...change };
    return member.problem ? { ...member, value: undefined } : member;
  }));
}

export function gtkValues(input) {
  const facts = textMembers(applySetters(input));
  const entries = [];
  for (const [index, fact] of facts.entries()) {
    if (fact.platform !== "GTK" || fact.problem || fact.value === undefined) continue;
    enumPaths ??= new Set(place({ gtk: "enumPaths" }, null));
    if (enumPaths.has(fact.path)) entries.push({ index, path: fact.path, value: fact.value });
  }
  if (!entries.length) return facts;
  const values = place({ gtk: "values" }, entries.map(({ path, value }) => ({ path, value })));
  const result = facts.slice();
  entries.forEach(({ index }, i) => {
    if (values[i] !== null) result[index] = { ...facts[index], value: values[i] };
  });
  return result;
}

// Keep SDK argument objects here. Their names and numeric status are
// sufficient to decide the manager, output paths and dimensional units.
function boxFacts(like, { value, path: own, owner }) {
  const args = Object.entries(value?.args ?? {});
  const plan = appearance("layoutObject", {
    path: own, owner, api: String(value?.api ?? value),
    args: args.map(([name, item]) => ({ name, numeric: typeof item === "number" })),
  });
  const children = plan.fields.map(({ path, unit }, i) => like(path, args[i][1], { unit }));
  return [like(own, undefined, { model: plan.display }), ...gtkValues(children)];
}

const nodePaths = new Set(["Widget.css-name", "Widget.css-classes"]);
const raw = (fact) => fact?.value?.value ?? fact?.value;

// The two properties describe one node. Keep separate parts and states
// independent, even when several are present in one element's facts.
function nodeRules(facts, sheet, like) {
  if (!sheet || typeof sheet !== "object" || Array.isArray(sheet)) throw new Missing("CssProvider.rules is not a sheet");
  const selectors = Object.keys(sheet);
  const nodes = new Map();
  const take = [];
  for (const [index, fact] of facts.entries()) {
    if (fact.platform !== "GTK" || !nodePaths.has(fact.path) || fact.dropped) continue;
    take.push(index);
    const key = JSON.stringify([fact.on, fact.state]);
    const node = nodes.get(key) ?? {};
    node[fact.path === "Widget.css-name" ? "name" : "classes"] = fact;
    node.last = fact;
    nodes.set(key, node);
  }
  const instead = new Map();
  for (const { name, classes, last } of nodes.values()) {
    try {
      if ((name && raw(name) === undefined) || (classes && raw(classes) === undefined)) throw new Missing("Missing GTK CSS node value");
      const matches = place({ gtk: "selectors" }, { name: raw(name), classes: raw(classes), selectors });
      const declarations = matches.flatMap(({ index, byClass }) => {
        const source = (byClass ? classes : name) ?? last;
        const rows = sheet[selectors[index]];
        if (!Array.isArray(rows) || rows.some((row) => !Array.isArray(row) || typeof row[0] !== "string"))
          throw new Missing(`Invalid declarations for ${selectors[index]}`);
        return rows.map(([property, value, more]) => like(`Gtk.${property}`, value, {
          ...source, unit: undefined, on: source.on, state: source.state, ...more,
        }));
      });
      instead.set(last, declarations);
    } catch (error) {
      if (!(error instanceof Missing)) throw error;
      instead.set(last, [{ ...last, value: undefined, problem: error.message }]);
    }
  }
  return { take, instead };
}

export const gtkDesktopRules = {
  /** The declarations of the style sheet for a class, a name, a scheme or a theme. */
  cssRules({ rule, read, around, like, facts }) {
    if (nodePaths.has(read[0].path)) return nodeRules(facts, around(rule.sheet, "the declarations of the style sheets"), like);
    const value = read.at(-1).value?.value ?? read.at(-1).value;
    const words = [value].flat();
    const plan = appearance(rule.by, { rule, path: read[0].path, value: String(value), words: words.map(String), missing: words.includes(undefined) });
    if (!plan) return {};
    const sheet = around(rule.sheet, "the declarations of the style sheets");
    const found = plan.keys.flatMap((key) => {
      const rows = sheet && Object.hasOwn(sheet, key) ? sheet[key] : [];
      if (!Array.isArray(rows) || rows.some((row) => !Array.isArray(row) || typeof row[0] !== "string"))
        throw new Missing(`Invalid declarations for ${key}`);
      return rows;
    });
    if (rule.required && !found.length) throw new Missing(`${rule.sheet} has no declarations for ${plan.words.join(" and ")}`);
    return { gives: found.map(([property, item, more]) => like(`Gtk.${property}`, item, { ...(rule.on ? { on: rule.on } : {}), ...more })) };
  },

  /** A part of a control that one value of the property leaves out. */
  partShown({ rule, read, like }) {
    const value = read.at(-1).value?.value ?? read.at(-1).value;
    const hide = appearance(rule.by, { rule, value, path: read[0].path });
    return hide ? { gives: [like(rule.gives, false, { on: rule.on })] } : {};
  },

  /** The parts of a font chooser that a level of detail leaves out. */
  fontLevel({ rule, read, like }) {
    const hidden = place({ gtk: "fontParts" }, { rule, value: read.at(-1).value });
    return { gives: hidden.map((on) => like(rule.gives, false, { on })) };
  },

  /** The page of a stack, or the menu inside a menu, that shows; the others do not. */
  shownPage({ rule, read, around, like }) {
    const value = read.at(-1).value;
    const pages = around(rule.pages, "the names of the pages");
    const hidden = appearance(rule.by, { rule, name: value?.value ?? value?.name ?? value, pages });
    return { gives: hidden.map((on) => like(rule.gives, false, { on })) };
  },

  /** The box that a layout manager or a cell area makes. */
  layoutObject({ read, like }) {
    return { gives: boxFacts(like, read.at(-1)) };
  },

  /** Points of text at the resolution of the desktop, in 1024 parts of a dot. */
  textResolution({ rule, given }) {
    const dpi = given("gtk-xft-dpi");
    if (!appearance(rule.by, { rule, dpi })) return {};
    return { change: (fact) => {
      if (!rule.sizes.includes(fact.path)) return fact;
      const value = appearance(rule.by, { rule, dpi, path: fact.path, size: fact.value });
      return { ...fact, value };
    } };
  },

  ownMenubar(tools) {
    const { rule, given, near, like } = tools;
    const wants = given("show-menubar") ?? near("show-menubar");
    const value = measured("appearance", tools, { wants, shell: given("gtk-shell-shows-menubar") ?? undefined });
    return { gives: [like(rule.gives, value, { on: rule.on })] };
  },

  menuArrow(tools) {
    const value = measured("appearance", tools, { always: tools.given("always-show-arrow") });
    return { gives: [tools.like(tools.rule.gives, value, { on: "arrow" })] };
  },

  shrinkingLabel(tools) {
    const rows = measured("appearance", tools, { enabled: tools.given("can-shrink") });
    return { gives: rows.map(({ path, value, unit }) => tools.like(path, value, { on: "label", unit })) };
  },

  alwaysSensitive({ rule, given }) {
    const state = appearance(rule.by, { rule, enabled: given("draw-sensitive") });
    if (state === null) return {};
    return { change: (fact) => (fact.state === state ? { ...fact, dropped: true } : fact) };
  },

  treeIndent({ rule, given, around, like }) {
    const depth = around(rule.depth, "the depth of the row in the tree");
    const model = place({ gtk: "geometry" }, { op: rule.by, depth, step: given("level-indentation") });
    return { gives: [like(rule.gives, undefined, { model })] };
  },

  iconFile({ rule, given, near, take, around, like }) {
    const source = given("-gtk-icon-source");
    const plan = appearance(rule.by, { source, near: near("icon-name"), style: given("-gtk-icon-style"), theme: given("gtk-icon-theme-name") });
    if (!plan) return {};
    if (plan.hide) return { gives: [like(rule.gives.shown, false, { on: "icon" })] };
    if (plan.take) take("icon-name");
    let path = plan.path;
    if (plan.keys) {
      const icons = around(rule.icons, "the files of the icon theme");
      const own = (table, key) => table && Object.hasOwn(table, key) ? table[key] : undefined;
      const files = plan.theme === undefined ? icons : own(icons, plan.theme);
      for (const key of plan.keys) {
        path = own(files, key);
        if (path) break;
      }
    }
    const rows = appearance("picture", { path, icons: rule.icons, name: plan.name });
    return { gives: rows.map((model) => like(rule.gives.image, undefined, { on: "icon", model })) };
  },
};
