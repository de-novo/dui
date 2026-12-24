// The frames that a compositional layout of AppKit or UIKit gives the items, headers and badges of
// a collection view of a known size: sections under each other, groups in a section, items in a
// group. Checked against the frames that NSCollectionView answers for the same layouts (macOS 26.5):
// - The last group of a section keeps the spaces that it has when it is full.
// - A header of a section stands outside its insets, and one that reaches over the start of the
//   section moves the items down.
// - Every frame ends on a pixel, and no badge shows that stands beside the content.
import { Missing } from "./missing-fact.mjs";

const lastName = (value) => (typeof value === "string" ? value.split(".").at(-1) : value);
const argsOf = (node) => node?.arguments ?? {};
const NONE = { top: 0, leading: 0, bottom: 0, trailing: 0 };
const insetsOf = ({ contentInsets }) => ({ ...NONE, ...contentInsets });
const inner = ({ x, y, width, height }, { top, leading, bottom, trailing }) => ({ x: x + leading, y: y + top, width: Math.max(0, width - leading - trailing), height: Math.max(0, height - top - bottom) });
const moved = (frame, x, y) => ({ ...frame, x: frame.x + x, y: frame.y + y });

/** The length that a dimension means in a container. */
function lengthOf(dimension, container) {
  const share = argsOf(dimension)._;
  const kind = lastName(dimension?.type);
  if (!Number.isFinite(share)) throw new Missing("A size of the layout names no length");
  if (kind === "estimated") throw new Missing("The layout asks each view for its own size, which only its content decides");
  if (kind === "absolute") return share;
  return share * (kind === "fractionalHeight" ? container.height : container.width);
}

function sizeIn(node, container) {
  const { widthDimension, heightDimension } = argsOf(argsOf(node).layoutSize);
  return { width: lengthOf(widthDimension, container), height: lengthOf(heightDimension, container) };
}

const HORIZONTAL = { along: "x", length: "width", across: "y", breadth: "height", before: "leading", after: "trailing", above: "top", below: "bottom" };
const VERTICAL = { along: "y", length: "height", across: "x", breadth: "width", before: "top", after: "bottom", above: "leading", below: "trailing" };

/** The space before or after something: a fixed one, or at least so much with a share of the rest. */
function spaceOf(spacing) {
  if (!spacing) return { least: 0, isFlexible: false };
  return { least: argsOf(spacing)._ ?? 0, isFlexible: lastName(spacing.type) === "flexible" };
}

/** The items of one line of a full group: those it names again and again until no more fit, or
 * `count` of one that share the length. */
function lineOf(group, room, way) {
  const { subitems, subitem, repeatingSubitem = subitem, count, interItemSpacing } = argsOf(group);
  const { least } = spaceOf(interItemSpacing);
  if (repeatingSubitem) {
    const length = (room[way.length] - least * (count - 1)) / count;
    return Array.from({ length: count }, () => ({ node: repeatingSubitem, size: { ...sizeIn(repeatingSubitem, room), [way.length]: length } }));
  }
  const line = [];
  let used = 0;
  for (;;) {
    const node = subitems[line.length % subitems.length];
    const size = sizeIn(node, room);
    const { edgeSpacing } = argsOf(node);
    const outer = size[way.length] + spaceOf(edgeSpacing?.[way.before]).least + spaceOf(edgeSpacing?.[way.after]).least;
    const next = used + outer + (line.length ? least : 0);
    if (line.length && (next > room[way.length] + 0.01 || next <= used)) return line;
    line.push({ node, size });
    used = next;
  }
}

const isGroup = (node) => ["horizontal", "vertical", "custom"].includes(lastName(node.type));

/** Places the items along a line: the flexible spaces share what the items leave. */
function spread(line, room, way, spacing) {
  const between = spaceOf(spacing);
  const spaces = line.map(({ node }, at) => {
    const { edgeSpacing } = argsOf(node);
    return { before: spaceOf(edgeSpacing?.[way.before]), between: at ? between : spaceOf(), after: spaceOf(edgeSpacing?.[way.after]) };
  });
  const all = spaces.flatMap(({ before, between: gap, after }) => [before, gap, after]);
  const rest = room[way.length] - line.reduce((sum, { size }) => sum + size[way.length], 0) - all.reduce((sum, { least }) => sum + least, 0);
  const share = Math.max(0, rest) / Math.max(1, all.filter(({ isFlexible }) => isFlexible).length);
  const lengthOfSpace = ({ least, isFlexible }) => least + (isFlexible ? share : 0);
  let at = 0;
  return line.map(({ size }, index) => {
    at += lengthOfSpace(spaces[index].between) + lengthOfSpace(spaces[index].before);
    const start = at;
    at += size[way.length] + lengthOfSpace(spaces[index].after);
    return start;
  });
}

/** Where an item stands across the line, by the spaces above and below it. */
function acrossAt({ node, size }, room, way) {
  const { edgeSpacing } = argsOf(node);
  const [above, below] = [way.above, way.below].map((side) => spaceOf(edgeSpacing?.[side]));
  const rest = Math.max(0, room[way.breadth] - size[way.breadth] - above.least - below.least);
  return above.least + (above.isFlexible ? rest / (below.isFlexible ? 2 : 1) : 0);
}

/** The views of an item that the application lays out itself. */
function customFrames(group, frame, left) {
  const made = argsOf(group).itemProvider;
  if (!Array.isArray(made)) throw new Missing("The frames that the application's own code gives the items of a group");
  return made.slice(0, left).map(({ frame: [x, y, width, height], zIndex = 0 }) => ({ frame: { x: frame.x + x, y: frame.y + y, width, height }, z: zIndex }));
}

/** The frames of the views of a group in its frame, at most `left` of them. */
function placeGroup(group, whole, left) {
  const frame = inner(whole, insetsOf(argsOf(group)));
  const kind = lastName(group.type);
  if (kind === "custom") return customFrames(group, frame, left);
  const way = kind === "vertical" ? VERTICAL : HORIZONTAL;
  const line = lineOf(group, frame, way);
  const starts = spread(line, frame, way, argsOf(group).interItemSpacing);
  const views = [];
  line.forEach((one, at) => {
    if (views.length >= left) return;
    const place = { [way.along]: frame[way.along] + starts[at], [way.across]: frame[way.across] + acrossAt(one, frame, way), ...one.size };
    if (isGroup(one.node)) views.push(...placeGroup(one.node, place, left - views.length));
    else views.push({ place, frame: inner(place, insetsOf(argsOf(one.node))), badges: argsOf(one.node).supplementaryItems ?? [] });
  });
  return views;
}

const SIDES = { top: ["top"], bottom: ["bottom"], leading: ["leading"], trailing: ["trailing"], topLeading: ["top", "leading"], topTrailing: ["top", "trailing"], bottomLeading: ["bottom", "leading"], bottomTrailing: ["bottom", "trailing"] };
const shareOf = (edges, start, end) => (edges.includes(start) ? 0 : edges.includes(end) ? 1 : 0.5);
const pointOf = (offset) => (Array.isArray(offset) ? { x: offset[0], y: offset[1] } : { x: offset?.x ?? 0, y: offset?.y ?? 0 });

/** The point of an anchor in a frame, with its offset in points or in parts of the badge. */
function anchorPoint(anchor, { x, y, width, height }, badge) {
  const { edges = [], absoluteOffset, fractionalOffset } = argsOf(anchor);
  const names = [edges].flat().map(lastName);
  const [fixed, share] = [pointOf(absoluteOffset), pointOf(fractionalOffset)];
  return { x: x + width * shareOf(names, "leading", "trailing") + fixed.x + share.x * badge.width, y: y + height * shareOf(names, "top", "bottom") + fixed.y + share.y * badge.height };
}

function placeBadge(node, frame) {
  const { containerAnchor, itemAnchor = containerAnchor, elementKind, zIndex = 1 } = argsOf(node);
  const size = sizeIn(node, frame);
  const at = anchorPoint(containerAnchor, frame, size);
  // The offset of either anchor moves the badge the same way.
  const { edges, ...offsets } = argsOf(itemAnchor);
  const own = anchorPoint({ arguments: { edges } }, { x: 0, y: 0, ...size }, size);
  const more = itemAnchor === containerAnchor ? { x: 0, y: 0 } : anchorPoint({ arguments: { ...offsets, edges: ["top", "leading"] } }, { x: 0, y: 0, ...size }, size);
  return { kind: elementKind, frame: { x: at.x - own.x + more.x, y: at.y - own.y + more.y, ...size }, z: zIndex };
}

/** A header or a footer beside the content of a section or of the whole layout, or over its edge. */
function placeBoundary(node, content, container, way) {
  const { alignment = "top", absoluteOffset, elementKind, extendsBoundary = true, zIndex = 1 } = argsOf(node);
  const sides = SIDES[lastName(alignment)];
  if (!sides) throw new Missing(`The alignment ${alignment} of a header is not known`);
  const size = sizeIn(node, container);
  const inside = { x: content.x + (content.width - size.width) * shareOf(sides, "leading", "trailing"), y: content.y + (content.height - size.height) * shareOf(sides, "top", "bottom"), ...size };
  // It stands before or after the content only in the direction in which the view scrolls.
  const beyond = sides.includes(way.before) ? -size[way.length] : sides.includes(way.after) ? size[way.length] : 0;
  const { x: right, y: down } = pointOf(absoluteOffset);
  return { kind: elementKind, frame: moved(shift({ frame: inside }, extendsBoundary ? beyond : 0, way).frame, right, down), z: zIndex };
}

const shift = (one, by, way) => ({ ...one, frame: { ...one.frame, [way.along]: one.frame[way.along] + by } });

/** A part of the layout with its headers, moved along so that none of them begins before it. */
function pushed({ views, headers, end }, start, way) {
  const by = Math.max(0, ...headers.map(({ frame }) => start - frame[way.along]));
  const last = Math.max(end, ...headers.map(({ frame }) => frame[way.along] + frame[way.length]));
  return { views: views.map((one) => shift(one, by, way)), headers: headers.map((one) => shift(one, by, way)), end: last + by };
}

const scrollsAcross = ({ orthogonalScrollingBehavior: behavior }) => behavior !== undefined && lastName(behavior) !== "none";

const lastOf = (views, way) => Math.max(...views.map(({ place, frame }) => (place ?? frame)[way.along] + (place ?? frame)[way.length]));

/** The groups of a section after each other, from `top` on. */
function placeGroups(given, area, top, count, way, size = sizeIn(given.group, area)) {
  const edge = argsOf(given.group).edgeSpacing;
  const views = [];
  let at = top;
  for (let index = 0; views.length < count; index++) {
    at += (index ? (given.interGroupSpacing ?? 0) : 0) + spaceOf(edge?.[way.before]).least;
    const place = { [way.along]: at, [way.across]: area[way.across] + acrossAt({ node: given.group, size }, area, way), ...size };
    const full = placeGroup(given.group, place, Infinity);
    if (!full.length) throw new Missing("A group of the layout has no room for an item");
    const made = full.slice(0, count - views.length);
    views.push(...made);
    // The last group is shorter by what its missing items would add.
    at += size[way.length] - (lastOf(full, way) - lastOf(made, way)) + spaceOf(edge?.[way.after]).least;
  }
  return { views, end: at };
}

/** The groups of a section that is scrolled by itself stand beside each other. A share of the
 * width is one of the whole view there. */
function placeAcross(given, area, top, count, way, view, insets) {
  const turned = way === VERTICAL ? HORIZONTAL : VERTICAL;
  const size = sizeIn(given.group, { [turned.length]: view[turned.length], [way.length]: view[way.length] - insets[way.before] - insets[way.after] });
  const isCentered = lastName(given.orthogonalScrollingBehavior) === "groupPagingCentered";
  const first = area[turned.along] + (isCentered ? (area[turned.length] - size[turned.length]) / 2 : 0);
  const { views } = placeGroups(given, { ...area, [way.along]: top }, first, count, turned, size);
  return { views, end: top + (count ? size[way.length] : 0) };
}

function placeSection(section, start, count, view, way) {
  const given = argsOf(section);
  if (given.decorationItems?.length) throw new Missing("The views behind a section are not measured");
  const insets = insetsOf(given);
  const area = inner({ x: 0, y: 0, ...view }, { ...insets, [way.before]: 0, [way.after]: 0 });
  const { views, end: last } = scrollsAcross(given) ? placeAcross(given, area, start + insets[way.before], count, way, view, insets) : placeGroups(given, area, start + insets[way.before], count, way);
  const end = last + insets[way.after];
  const isWide = given.supplementariesFollowContentInsets === false;
  const content = { [way.along]: start, [way.across]: isWide ? 0 : area[way.across], [way.length]: end - start, [way.breadth]: (isWide ? view : area)[way.breadth] };
  const container = { ...content, [way.length]: view[way.length] };
  const headers = (given.boundarySupplementaryItems ?? []).map((node) => placeBoundary(node, content, container, way));
  return pushed({ views, headers, end }, start, way);
}

/** The badges of a view that show beside the content of the layout. */
function badgesOf({ badges = [], frame }, whole) {
  const reaches = (at, length, end) => at < end && at + length > 0;
  return badges.map((node) => placeBadge(node, frame)).filter(({ frame: { x, y, width, height } }) => reaches(x, width, whole.width) && reaches(y, height, whole.height));
}

/** The frames of a collection view: for each section those of its items with their badges, and of
 * its headers and footers; and those of the whole layout. `scale` is the pixels in a point. */
export function framesOf(layout, counts, view, scale = 2) {
  const { section, sectionProvider, configuration = {} } = argsOf(layout);
  const { interSectionSpacing = 0, boundarySupplementaryItems = [], scrollDirection } = configuration.arguments ?? configuration;
  const way = lastName(scrollDirection) === "horizontal" ? HORIZONTAL : VERTICAL;
  const sections = Array.isArray(sectionProvider) ? sectionProvider : counts.map(() => section);
  let at = 0;
  const parts = counts.map((count, index) => {
    if (!sections[index]) throw new Missing("The layout names no section");
    const made = placeSection(sections[index], at + (index ? interSectionSpacing : 0), count, view, way);
    at = made.end;
    return made;
  });
  const content = { x: 0, y: 0, ...view, [way.length]: at };
  // The headers of the whole layout move every section with them.
  const all = pushed({ views: parts.flatMap(({ views, headers }) => [...views, ...headers]), headers: boundarySupplementaryItems.map((node) => placeBoundary(node, content, view, way)), end: at }, 0, way);
  const whole = { ...view, [way.length]: all.end };
  const pixels = ({ kind, z, frame }) => ({ ...(kind && { kind }), z, frame: Object.fromEntries(Object.entries(frame).map(([name, value]) => [name, Math.round(value * scale) / scale])) });
  let next = 0;
  const take = (list) => all.views.slice(next, (next += list.length));
  const placed = parts.map(({ views, headers }) => ({ items: take(views).map((one) => ({ ...pixels(one), badges: badgesOf(one, whole).map(pixels) })), headers: take(headers).map(pixels) }));
  return { sections: placed, headers: all.headers.map(pixels) };
}
