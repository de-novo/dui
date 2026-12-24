// The views of Compose that stand in the tree of the page but show in a window of their own: a
// dialog and a sheet over the screen with a scrim, and a menu next to the view around it.
// `windows` of rules/input/content says where each stands and which argument or state opens it.
import { color } from "./color-values.mjs";
import { menuPlace, overlay } from "./overlays.mjs";

const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);
const isNode = (value) => !!value && typeof value === "object" && typeof value.type === "string";
const lastName = (name) => (typeof name === "string" ? name.split(".").at(-1) : undefined);
const without = (object, name) => Object.fromEntries(Object.entries(object ?? {}).filter(([key]) => key !== name));
const px = (value) => ({ kind: "length", value, unit: "px" });
const percent = (value) => ({ kind: "length", value, unit: "percent" });
const byteOf = (share) => Math.round(share * 255).toString(16).padStart(2, "0");

const ruleOf = (rules, node) => (isNode(node) && !node.isWindow ? own(rules?.views, lastName(node.type)) : undefined);
/** The view while it is closed: it has no box, and its control none either. */
const hidden = (node, unknown) => ({ type: "closed window", location: node.location, declares: [["display", "none"]], ...(unknown && { unknown }) });

/** The color with only a `share` of its opacity. */
const thinned = (shade, share) => (share === 1 ? shade : shade && `${shade.slice(0, 7)}${byteOf((share * parseInt(shade.slice(7) || "ff", 16)) / 255)}`);

/** What dims the page: the color that the app gives, that of its theme (`token`), or black. */
function scrimOf({ argument, token, opacity }, given, theme, share = 1) {
  const said = own(given, argument);
  if (said !== undefined && said !== null) return thinned(color(said), share);
  const themed = own(theme?.colors, token);
  const shade = typeof themed === "object" ? themed[theme.scheme ?? "light"] : themed;
  return `${(shade ?? "#000000").slice(0, 7)}${byteOf(opacity * share)}`;
}

/** The value that a state object holds: the one it has now, or the one it began with. One that says
 * how far it has come is closed below the least of `progress`. */
function valueIn(state, { now, begin, visible, closed, whole, progress }) {
  const given = state?.arguments ?? {};
  const share = own(given, progress?.name);
  if (Number.isFinite(share)) return { value: share <= progress.least ? closed : whole };
  if (own(given, visible) === false) return { value: closed };
  return { value: lastName(own(given, now) ?? undefined), first: lastName(own(given, begin) ?? undefined) };
}

/** Where a sheet rests: up to half of the screen, unless the app skips that, or as high as it is. */
function restOf(state, names) {
  const { value, first } = valueIn(state, names);
  if (value) return value;
  if (!names.half) return first ?? names.closed;
  const { [names.skips]: skips, [names.among]: among } = state?.arguments ?? {};
  const isHalf = skips !== true && (!Array.isArray(among) || among.some((one) => lastName(one) === names.half));
  return isHalf ? names.half : names.whole;
}

/** The sheet with only its upper part on the screen, `height` high at most. */
const lowered = (sheet, height, more = []) => ({
  type: "sheet place",
  declares: [["width", percent(100)], ["maxHeight", height], ["display", "flex"], ["justifyContent", "center"], ["alignItems", "start"]],
  children: [{ ...sheet, declares: [...(sheet.declares ?? []), ["shrink", 0], ...more] }],
});

/** Whether the menu is open, by its own argument or that of the box around it. */
const isOpen = (rule, node, parent) => own(node.arguments, rule.while) ?? own(parent.arguments, rule.while);

function menuWindow(rule, node, parent, anchor) {
  const open = isOpen(rule, node, parent);
  if (open === false) return hidden(node);
  if (open !== true) return hidden(node, `Whether ${node.type} is open is not known`);
  const menu = { ...node, isWindow: true, arguments: without(node.arguments, rule.while) };
  if (node.unplaced) menu.unknown = `The place of ${node.type} depends on the views beside it in ${parent.type}`;
  if (rule.asWide) menu.declares = [...(node.declares ?? []), ["width", percent(100)], ["maxWidth", "none"]];
  return { ...menuPlace({ ...rule, anchor }), children: [menu] };
}

/** A view that shows in the page while it is closed, unless the app `hides` it there. Its place
 * stays while its window is open, without its `content`. */
function inPage(node, { type, hides, content, state }, isClosed) {
  if (own(node.arguments, hides) === true) return;
  const { [hides]: _, [content]: items, [state]: _held, ...others } = node.arguments ?? {};
  return { ...node, type, arguments: { ...others, ...(isClosed && items !== undefined && { [content]: items }) } };
}

/** Whether a window is on its way between closed and open. */
const isMoving = (state, { progress }) => {
  const share = own(state?.arguments, progress?.name);
  return Number.isFinite(share) && share > progress.least && share < 1;
};

/** Whether a view that opens over the bar beside it is open. */
const isOverBar = (rules, view) => {
  const rule = ruleOf(rules, view);
  return rule?.over === "bar" && !view.isPlaced && restOf(own(view.arguments, rule.state), rules.states[rule.states]) !== rules.states[rule.states].closed;
};

/** A view from the top of the bar beside it down, and as wide as that bar. */
const overBar = (anchor, view) => ({
  type: "overlay",
  declares: [["position", "fixed"], ["topLayer", "painted"], ["placementAnchor", anchor], ["placementArea", "span-block-end center"], ["width", percent(100)]],
  children: [view],
});

/** The view as a window over the screen, or without a box while it is closed. `undefined` for
 * one that stands in the page, and for a component that is a window itself and has no page. */
export function asWindow(rules, node, parent, { isRoot }) {
  const rule = ruleOf(rules, node);
  if (!rule) return;
  if (rule.while) return isRoot && isOpen(rule, node, parent) !== false ? undefined : menuWindow(rule, node, parent, rules.anchor);
  const state = own(node.arguments, rule.state);
  const names = own(rules.states, rule.states);
  if (names?.isNeeded && state === undefined) return isRoot ? undefined : hidden(node, `Whether ${node.type} is open is not known`);
  const rest = names && restOf(state, names);
  const stays = rest && rule.page && inPage(node, { ...rule.page, state: rule.state }, rest === names.closed);
  if (rest && rest === names.closed) return stays || hidden(node);
  if (isRoot) return;
  const window = { ...node, isWindow: true, arguments: without(without(node.arguments, rule.scrim?.argument), rule.page?.hides) };
  const dimmed = rule.scrim && scrimOf(rule.scrim, node.arguments, parent.theme);
  if (rest && isMoving(state, names)) window.unknown = `${node.type} is on its way, and the place of its closed bar is not known`;
  if (rule.over === "bar") {
    if (node.unplaced) window.unknown = `The place of ${node.type} depends on the views beside it in ${parent.type}`;
    const back = dimmed && { ...overlay("screen", []), location: node.location };
    const over = { ...overBar(rules.bar, window), location: node.location };
    if (!back) return over;
    back.declares = [...back.declares, ["topLayer", "painted"], ["background", { kind: "color", value: dimmed }]];
    return { type: "window place", location: node.location, children: [back, over] };
  }
  const place = overlay(rule.over, [rest && rest === names.half ? lowered(window, percent(50)) : window]);
  const declares = [...place.declares, ["topLayer", "painted"], ...(dimmed ? [["background", { kind: "color", value: dimmed }]] : [])];
  const unknown = rule.scrim && !dimmed ? { unknown: `The color ${rule.scrim.argument} of ${node.type} is not known` } : {};
  const shown = { ...place, location: node.location, declares, ...unknown };
  return stays ? { type: "window place", location: node.location, children: [stays, shown] } : shown;
}

/** The name that the place of a menu refers to. */
const anchored = (name) => [["anchorName", name], ["anchorScope", name]];

/** The view with a name on the bar that an open search view beside it stands over. */
function besideBar(rules, node) {
  const change = (views) => {
    if (!Array.isArray(views) || !views.some((view) => isOverBar(rules, view))) return views;
    const bars = views.filter((view) => Object.hasOwn(rules.bars, lastName(view?.type) ?? ""));
    // The name stands on a box round the bar, which takes the size that its place gives it.
    const named = ({ declares, ...view }) => ({ type: "opener", declares: [["anchorName", rules.bar], ...(declares ?? [])], children: [{ ...view, ...(declares && { declares: [["width", percent(100)], ["minWidth", 0]] }) }] });
    return views.map((view) => {
      if (isOverBar(rules, view)) return { ...view, isPlaced: true, ...(bars.length !== 1 && { unplaced: true }) };
      if (view !== bars[0] || bars.length !== 1) return view;
      // A bar at the top of a page has the search bar inside it.
      const inside = rules.bars[lastName(view.type)];
      return inside && own(view.arguments, inside) ? { ...view, arguments: { ...view.arguments, [inside]: named(view.arguments[inside]) } } : named(view);
    });
  };
  const args = Object.fromEntries(Object.entries(node.arguments ?? {}).map(([name, value]) => [name, change(value)]));
  return { ...node, arguments: args, ...(node.children && { children: change(node.children) }), declares: [...(node.declares ?? []), ["anchorScope", rules.bar]] };
}

/** The view with the place that an open menu in it refers to: the view itself, or in a part of a
 * control the only other view there. */
export function withAnchor(rules, node, { isControl }) {
  if (!rules) return node;
  const isMenu = (view) => !!ruleOf(rules, view)?.while && isOpen(ruleOf(rules, view), view, node) === true;
  const viewsOf = ({ arguments: given, children }) => [...Object.values(given ?? {}), ...(children ?? [])].flat();
  if (viewsOf(node).some((view) => isOverBar(rules, view))) return withAnchor(rules, besideBar(rules, node), { isControl });
  const change = (views) => {
    if (!Array.isArray(views) || !views.some(isMenu)) return views;
    const others = views.filter((view) => !isMenu(view));
    if (others.length !== 1) return views.map((view) => (isMenu(view) ? { ...view, unplaced: true } : view));
    return views.map((view) => (isMenu(view) ? view : { type: "opener", declares: [["anchorName", rules.anchor]], children: [view] }));
  };
  if (!viewsOf(node).some(isMenu)) return node;
  if (!isControl) return { ...node, declares: [...(node.declares ?? []), ...anchored(rules.anchor)] };
  const args = Object.fromEntries(Object.entries(node.arguments ?? {}).map(([name, value]) => [name, change(value)]));
  return { ...node, arguments: args, ...(node.children && { children: change(node.children) }), declares: [...(node.declares ?? []), ["anchorScope", rules.anchor]] };
}

/** A scaffold with its sheet as high as the app lets it look out, or as high as it is. */
export function withPeekingSheet(rules, node) {
  const rule = own(rules?.scaffolds, lastName(node.type));
  const content = own(node.arguments, rule?.content);
  if (!rule || content === undefined) return node;
  const { [rule.content]: _, [rule.holder]: holder, [rule.peek]: peek, ...others } = node.arguments;
  const names = rules.states[rule.states];
  const { value, first } = valueIn(own(holder?.arguments, rule.state), names);
  const rest = value ?? first ?? names.half;
  const { [rule.state]: __, ...held } = holder?.arguments ?? {};
  const kept = { ...node, arguments: { ...others, ...(Object.keys(held).length && { [rule.holder]: { ...holder, arguments: held } }) } };
  if (rest === names.closed) return kept;
  const taken = Object.entries(rule.gives).filter(([name]) => own(others, name) !== undefined);
  for (const [name] of taken) delete kept.arguments[name];
  const sheet = { type: rule.type, isWindow: true, arguments: { ...Object.fromEntries(taken.map(([name, as]) => [as, others[name]])), content } };
  const height = peek === undefined ? rule.usual : peek?.value;
  if (rest === names.half && !Number.isFinite(height)) return { ...kept, unknown: `The height ${rule.peek} of ${node.type} is not a length in dp` };
  const shown = rest === names.half ? lowered(sheet, px(height), [["minHeight", px(height)]]) : sheet;
  return { ...kept, children: [...(node.children ?? []), overlay("bottom", [shown])] };
}

/** A drawer that lies over the page, with the scrim between them. */
export function withScrim(rules, node, theme) {
  const rule = own(rules?.scrims, lastName(node.type));
  if (!rule) return node;
  const names = rules.states[rule.states];
  const { value, first } = valueIn(own(node.arguments, rule.state), names);
  if ((value ?? first) !== names.whole) return node;
  const dimmed = scrimOf(rule.scrim, node.arguments, theme, node.scrimShare);
  const { [rule.content]: content, [rule.state]: state, ...others } = without(node.arguments, dimmed && rule.scrim.argument);
  const scrim = { ...overlay("screen", []), type: "scrim" };
  if (dimmed) scrim.declares = [...scrim.declares, ["background", { kind: "color", value: dimmed }]];
  const open = { ...state, arguments: { [names.begin]: names.whole } };
  return { ...node, arguments: { [rule.content]: [...[content ?? []].flat(), scrim], [rule.state]: open, ...others } };
}

/** A dialog with its buttons in the order in which they stand, whichever the app names first. */
export function withButtonOrder(rules, node) {
  const names = own(rules?.buttonOrder, lastName(node.type))?.filter((name) => own(node.arguments, name) !== undefined);
  if (!names?.length) return node;
  const others = Object.entries(node.arguments).filter(([name]) => !names.includes(name));
  return { ...node, arguments: Object.fromEntries([...others, ...names.map((name) => [name, node.arguments[name]])]) };
}
