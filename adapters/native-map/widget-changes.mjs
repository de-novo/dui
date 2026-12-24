// What is said about a widget after it is made: setter calls such as `setItems(_:animated:)`
// and view modifiers such as `.navigationTitle(_:)`. Both become arguments of the widget they
// belong to, so that the converter has one form to read. rules/input/content.v1.json has the
// meaning of each in `calls` and `modifiers`.
import { childChanged } from "./child-changes.mjs";
import { callsInState } from "./control-states.mjs";
import { handedDown } from "./environment-values.mjs";
import { marked, moved, replaced } from "./list-entries.mjs";
import { beside, isAnchored, layered, overlay } from "./overlays.mjs";
import { searchedPane } from "./split-panes.mjs";
import { styleWords } from "./style-classes.mjs";
import { withTooltip } from "./tooltips.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const nameOf = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);

/** The arguments a rule takes over, under the names the widget has for them. */
function taken(gives, given) {
  const names = Object.keys(given).filter((name) => own(gives, name));
  return Object.fromEntries(names.map((name) => [gives[name], given[name]]));
}

// A setter whose other argument names the place: `setViewController(_:for:)`.
// With `of`, the argument that takes the value goes by that place: `setBackgroundImage(_:for:)` of a segment.
function placed({ named, of }, given) {
  const place = named && nameOf(given[named]);
  const name = of ? own(of, place) : place;
  return name ? { [name]: given._ } : {};
}

// One change of a list that the widget holds, such as its segments.
function changedList(list, rule, given) {
  const value = rule.part ? own(own(given, rule.value)?.arguments, rule.part) : own(given, rule.value);
  if (rule.clear) return [];
  // Values of single places, such as the picture of one page. A later one takes the place of the first.
  if (rule.keyed) return [...list.filter(({ at }) => at !== given[rule.keyed]), { at: given[rule.keyed], value }];
  if (rule.adds) return [...list, ...[given[rule.adds]].flat()];
  if (rule.drops) return list.filter((entry) => ![given[rule.drops]].flat().includes(entry));
  if (rule.mark) return marked(list, rule, given);
  if (rule.moves) return moved(list, rule, given);
  if (rule.remove) return list.toSpliced(given[rule.remove], 1);
  if (value === undefined) return;
  if (rule.replace) {
    const entry = list[given[rule.replace]];
    return entry === undefined ? undefined : list.with(given[rule.replace], replaced(entry, value));
  }
  return list.toSpliced(own(given, rule.at) ?? list.length, 0, value);
}

/** The calls of an object of this class: those of the platform, and in their place those that mean
 * something else there than on others. */
export const callsOn = (type, { calls = {}, callsOf = [] }) => ({ ...calls, ...callsOf.find(({ classes }) => classes.includes(nameOf(type)))?.calls });

/** The other one of two values than an argument has, or the second when it has none. */
function flipped({ flips }, given) {
  const changes = Object.entries(flips ?? {}).map(([name, { from, between: [first, second] }]) => [name, nameOf(own(given, name) ?? own(given, from)) === nameOf(second) ? first : second]);
  return Object.fromEntries(changes);
}

/** The widget with its setter calls done, in their order. */
function withCalls(node, rules) {
  const { calls = [], ...rest } = node;
  const output = { ...rest, arguments: { ...node.arguments }, unread: [...(node.unread ?? [])] };
  for (const { name, arguments: given = {} } of callsInState(calls, (called) => own(rules, called), output.arguments)) {
    const rule = own(rules, name);
    // A text for another state than the one on screen.
    if (rule && Object.entries(rule.when ?? {}).some(([key, value]) => ![value].flat().includes(nameOf(given[key])))) continue;
    const list = rule?.list && changedList(own(output.arguments, rule.list) ?? [], rule, given);
    const inner = rule?.child && childChanged(output.arguments, rule, given);
    if (!rule || (rule.list && !list) || (rule.child && !inner)) output.unread.push(name);
    else if (inner) Object.assign(output.arguments, inner);
    else if (list) output.arguments[rule.list] = list;
    else Object.assign(output.arguments, rule.sets, flipped(rule, output.arguments), taken(rule.gives, given), placed(rule, given));
  }
  return output;
}

/** What a rule makes of the arguments: a widget of its own, one argument whose name another one
 * chooses, or the arguments under new names. */
const made = (rule, given) => (rule.named ? { [own(rule.of, nameOf(given[rule.named]))]: given[rule.value] } : renamed(rule, given));
const renamed = (rule, given) => (rule.makes ? { [rule.as]: { type: rule.makes, arguments: { ...rule.with, ...taken(rule.gives, given) } } } : { ...rule.sets, ...taken(rule.gives, given) });

/** The tree with arguments for each widget of these types in it, such as the icon of every
 * dialog that a view presents. What the widget says itself is stronger. */
function givenWithin(node, types, given) {
  if (types.includes(node.type)) return { ...node, arguments: { ...given, ...node.arguments } };
  return withInner(node, (value) => givenWithin(value, types, given));
}

/** The widget with a change made to each widget in it. */
function withInner(node, change) {
  const inside = { ...node };
  if (node.arguments) inside.arguments = mapArguments(node.arguments, change);
  for (const key of ["children", "content"]) if (node[key]) inside[key] = mapValue(node[key], change);
  return inside;
}

/** The view with what a style of the application makes of each widget of these types. The platform's
 * own style (`automatic`) leaves them as they are. */
function restyled(node, { bodyOf, gives }, given) {
  const [[label, body]] = Object.entries(gives);
  const made = given[label]?.arguments?.[body];
  if (nameOf(given[label]) === "automatic") return node;
  return isNode(made) ? replacedWithin(node, bodyOf, made) : undefined;
}

function replacedWithin(node, types, made) {
  if (types.includes(node.type)) return made;
  return withInner(node, (value) => replacedWithin(value, types, made));
}

const isShown = (rule, given) => (rule.shown ?? []).every((name) => !Object.hasOwn(given, name) || (given[name] !== false && given[name] !== null));

/** The view with what a modifier shows over it: what it is given, or a widget made from its
 * arguments, which takes what its content says about it (`said`). `undefined` when it is given
 * nothing to show. */
function presented(view, rule, given, said) {
  const content = own(given, "content");
  const made = rule.makes && !(isNode(content) && rule.ready) ? { type: rule.makes, arguments: { ...rule.with, ...taken(rule.gives, given) } } : content;
  if (said) told(made, said);
  const place = own(rule.places?.of, nameOf(given[rule.places?.by])) ?? rule.over;
  if (made === undefined) return;
  if (!isShown(rule, given)) return view;
  const anchor = isAnchored(place) ? { declares: [["position", "relative"]] } : {};
  return { type: "modified", arguments: {}, unread: [], ...anchor, children: [view, overlay(place, [made].flat())] };
}

const isText = (node) => typeof node === "string" || node.type?.endsWith(".Text");

/** The space of the platform between a view and a bar beside it: none between two texts, and
 * between others that of the rule. `undefined` beside one text, whose font decides. */
function ownSpace(edge, sides, { gap, texts = gap }) {
  if (!["top", "bottom"].includes(edge) || texts === gap) return gap;
  const count = sides.filter(isText).length;
  return [gap, undefined, texts][count];
}

/** The view with a bar at one of its edges. The platform has its own space between them when
 * the application gives none, and `isGuess` says that the space is not known. */
function barred(node, rule, { content, spacing, alignment, ...given }) {
  if (content === undefined) return;
  const [edge, bar] = [nameOf(given[rule.beside]), [content].flat()];
  const gap = spacing ?? ownSpace(edge, [node, bar[0]], rule);
  const made = beside(node, bar, { edge, alignment: nameOf(alignment ?? undefined), gap: gap ?? rule.gap });
  return made && { made, isGuess: gap === undefined };
}

/** The view with the views that a modifier puts over it or behind it. A paint is no view: the
 * style of the element has it. */
function withLayer(view, rule, { content, _: plain, ...given }, fills) {
  const items = [content ?? plain].flat();
  if (!items.every((item) => item === null || isNode(item))) return;
  const shown = items.filter((item) => item !== null && item.type !== "SwiftUICore.EmptyView");
  if (!shown.length) return view;
  const made = layered(view, shown, { place: rule.layer, alignment: nameOf(given.alignment ?? undefined), fills });
  return made && { type: "modified", arguments: {}, unread: [], ...made };
}

/** What a modifier makes around the view: another widget, or a box with something over it or beside it. The view
 * itself when that is not shown, and `undefined` for arguments that are not understood. */
function boxed(view, { name, said }, rule, given, fills) {
  if (rule.around) return surrounded(view, rule, given);
  if (rule.beside) {
    const held = barred(view, rule, given);
    return held && { type: "modified", arguments: {}, unread: held.isGuess ? [`${name} without spacing`] : [], children: [held.made] };
  }
  if (rule.layer) return withLayer(view, rule, given, fills);
  return presented(view, rule, given, said);
}

/** The view in the widget that a modifier puts around it, such as the split view of an
 * inspector. A view that is such a widget itself takes the arguments. */
function surrounded(view, { around, as, gives, ...rule }, given) {
  if (!isShown(rule, given)) return view;
  const facts = taken(gives, given);
  if (view.type === around) return { ...view, arguments: { ...view.arguments, ...facts } };
  return { type: around, arguments: { [as]: view, ...facts }, unread: [] };
}

/** The labels of a modifier that its rule explains. */
const explained = ({ gives, environment = {}, shown = [], silent = [], beside: edge, layer, named, value }) =>
  new Set([...(named ? [named, value] : []), ...Object.values(environment).map((one) => one.of ?? one), ...Object.keys(gives ?? {}), ...shown, ...silent, ...(edge ? [edge, "spacing", "alignment"] : []), ...(layer ? ["_", "alignment"] : []), "content"]);

/** The rule of a modifier. The same name with other labels can be another modifier. */
const ruleOf = (rules, name, given) => own(rules, `${name}(${Object.keys(given).map((label) => `${label}:`).join("")})`) ?? own(rules, name);

/** The widget with its modifiers done. `up` are the arguments for a widget around it, such as
 * the title of a page for the bar above it. */
function withModifiers(node, rules, environment, fills) {
  const { modifiers = [], ...rest } = node;
  let output = { ...rest, arguments: { ...node.arguments }, unread: [...(node.unread ?? [])] };
  const up = [];
  for (const { name, arguments: written = {}, said } of modifiers) {
    const given = styleWords(name, written);
    const rule = ruleOf(rules, name, given);
    const known = rule && Object.keys(given).every((label) => explained(rule).has(label)) && (!rule.named || own(rule.of, nameOf(given[rule.named])));
    const isBox = known && (rule.over || rule.beside || rule.around || rule.layer);
    const box = isBox ? boxed(output, { name, said }, rule, given, fills) : undefined;
    const handed = known && rule.environment ? handedDown(rule.environment, given, environment) : {};
    const styled = known && rule.bodyOf ? restyled(output, rule, given) : undefined;
    if (!known || (isBox && !box) || !handed || (rule.bodyOf && !styled)) output.unread.push(name);
    else if (styled) output = { arguments: {}, ...styled, unread: [...(output.unread ?? [])] };
    else if (box) output = box;
    // The value nearer to the view is the one it has.
    else if (rule.environment) output.environment = { ...handed, ...output.environment };
    else {
      const facts = { ...rule.sets, ...made(rule, given) };
      if (rule.on) up.push({ on: rule.on, belongs: rule.belongs, name, arguments: facts });
      else if (rule.within) output = givenWithin(output, rule.within, facts);
      else Object.assign(output.arguments, facts);
    }
  }
  return { node: output, up };
}

const mapValue = (value, change) =>
  Array.isArray(value) ? value.map((item) => mapValue(item, change)) : isNode(value) || value?.control ? change(value) : value;

// Arguments for the widget in another argument, such as the scopes of the search in a bar.
function givenTo(node, { belongs, arguments: given }) {
  const inner = own(node.arguments, belongs);
  if (!isNode(inner)) return false;
  node.arguments = { ...node.arguments, [belongs]: { ...inner, arguments: { ...given, ...inner.arguments } } };
  return true;
}

/** What the content of a widget says about it. What the widget says itself is stronger. Returns
 * what belongs to a part of it that is not there. */
function told(node, facts) {
  for (const { arguments: given } of facts.filter(({ belongs }) => !belongs)) node.arguments = { ...given, ...node.arguments };
  return facts.filter((one) => one.belongs && !givenTo(node, one));
}

/** A tree in a column of a widget whose columns have bars of their own, `$columns` in its rules:
 * with the page around it that its title and its buttons belong to, if it has any. */
function inColumn(view, { on, type, as }, waiting, from) {
  const mine = takenFor(on, waiting, from);
  if (!mine.length) return view;
  const page = { type, arguments: { [as]: view } };
  waiting.push(...told(page, mine));
  return page;
}

/** What waits for the widget of a kind since `from`, which waits no longer. */
function takenFor(kind, waiting, from) {
  const all = waiting.splice(from);
  waiting.push(...all.filter(({ on }) => on !== kind));
  return all.filter(({ on }) => on === kind);
}

/** A widget tree without calls and modifiers. `kindOf` names the control of a class, and
 * `rules` are the `calls`, those of single classes (`callsOf`), the `modifiers`, the `environment` and the `tooltips` of the platform,
 * and the rules of its `types`. */
export function settled(root, { calls = {}, callsOf = [], modifiers = {}, environment, types = {}, tooltips }, kindOf) {
  // A view that is as large as the room it is offered.
  const fills = ({ type }) => own(own(own(types, type), "$style"), "width") === "100%";
  const visit = (node) => {
    const waiting = [];
    const columns = own(own(types, node.type), "$columns");
    const inner = (value) => {
      const { node: changed, up } = visit(value);
      const from = waiting.push(...up) - up.length;
      return columns ? inColumn(changed, columns, waiting, from) : changed;
    };
    const changed = ({ arguments: given = {}, ...one }) => ({ ...one, arguments: mapArguments(given, inner) });
    // The widget that a modifier makes takes what its content says about it, such as its size.
    const modified = (one) => {
      const from = waiting.length;
      const output = changed(one);
      const makes = ruleOf(modifiers, one.name, one.arguments ?? {})?.makes;
      const said = makes ? takenFor(kindOf({ type: makes }), waiting, from) : [];
      return said.length ? { ...output, said } : output;
    };
    const inside = { ...node };
    if (node.arguments) inside.arguments = mapArguments(node.arguments, inner);
    if (node.modifiers) inside.modifiers = node.modifiers.map(modified);
    if (node.calls) inside.calls = node.calls.map(changed);
    for (const key of ["children", "content"]) if (node[key]) inside[key] = mapValue(node[key], inner);
    const { node: made, up: ownFacts } = withModifiers(withCalls(inside, callsOn(inside.type, { calls, callsOf })), modifiers, environment, fills);
    const searched = own(own(types, node.type), "$searched");
    const { node: done, said: up } = searched ? searchedPane(made, [...ownFacts, ...waiting.splice(0)], searched) : { node: made, said: ownFacts };
    const kind = kindOf(node);
    const [mine, others] = [waiting.filter(({ on }) => on === kind), waiting.filter(({ on }) => on !== kind)];
    others.push(...told(done, mine));
    return { node: withTooltip(tidy(done), tooltips), up: [...others, ...up] };
  };
  const { node, up } = visit(root);
  return up.length ? { ...node, unread: [...(node.unread ?? []), ...up.map(({ name }) => name)] } : node;
}
const mapArguments = (given, change) => Object.fromEntries(Object.entries(given).map(([name, value]) => [name, mapValue(value, change)]));
function tidy({ unread, ...node }) {
  return unread?.length ? { ...node, unread } : node;
}
