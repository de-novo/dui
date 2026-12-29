import { android } from "../../../adapters/native-map/rust.mts";
const { answer, clone, extend, frame, part, styled, withVariants } = android.compose;
// The bars at the top and the bottom of a page in the `compose` look: the top bar with one row,
// with two and with a search bar, the bar at the bottom and its flexible form.

const NO_ROOM = { padding: 0, paddingTop: 0, paddingBottom: 0, gap: 0 };
const ROW = "navigation-bar-compose";
const SCROLLED = { if: ["is:scrolled=1"] };
const CENTERED = { if: ["is:centered=1"] };

/// The bars with two rows, by the variant of the model.
const TWO_ROWS = ["medium", "large", "medium-flexible", "large-flexible", "two-rows"];
const ends = { alignItems: "center" };

/// The title and the subtitle of a case, as parts, and where they stand.
function titles(facts, tokens, base, id) {
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const [title, subtitle] = facts.cases[id].parts.labels;
  const text = (name, { text }) => {
    const { type, style } = styled(base, text);
    return { name, type, style: { whiteSpace: "nowrap", ...style, color: color(name) }, slot: name };
  };
  return { parts: [text("title", title), ...(subtitle ? [text("subtitle", subtitle)] : [])], title: title.frame, last: (subtitle ?? title).frame };
}

/// The bar with one row. The title keeps clear of the edge when no icon stands before it, and a
/// title in the middle is in the middle of the bar, unless an icon or an action is in its way.
function oneRow(root, facts, tokens, base) {
  const color = (name) => tokens.of(answer(facts, ROW, (one) => one.colors[name]));
  const [leading, bare] = [frame(facts, ROW, "leading"), titles(facts, tokens, base, `${ROW}-bare`).title];
  const { parts, title } = titles(facts, tokens, base, `${ROW}-subtitle`);
  const inset = title.x - leading.x - leading.width;
  const share = { if: ["variant:centered"], style: { grow: 1, shrink: 0, flexBasis: 0 } };
  root.style = { ...root.style, minHeight: facts.cases[ROW].geometry.frame.height, paddingX: leading.x, background: color("container") };
  root.when = [{ ...SCROLLED, style: { background: color("scrolled") } }];
  const words = {
    name: "titles",
    only: ["slot:title"],
    style: { direction: "column", grow: 1, shrink: 1, minWidth: 0, paddingStart: bare.x - leading.x, paddingEnd: inset },
    when: [{ if: ["slot:leading"], style: { paddingStart: inset } }, { if: ["variant:centered"], style: { grow: 0, alignItems: "center", paddingStart: inset } }],
    parts,
  };
  // A side without an icon has the same share, so that the title is in the middle.
  const free = (slot) => ({ name: `no-${slot}`, only: ["variant:centered", `!slot:${slot}`], style: share.style });
  root.parts = [
    free("leading"),
    { name: "leading", style: { ...ends, color: color("navigation") }, when: [share], slot: "leading" },
    words,
    clone(part(root, "content")),
    clone(part(root, "space")),
    { name: "actions", style: { ...ends, color: color("actions") }, when: [{ ...share, style: { ...share.style, justifyContent: "end" } }], slot: "actions" },
    free("actions"),
    clone(part(root, "bottom")),
  ];
}

/// The first row of a taller bar, with the icons, and the second one with the title at the
/// bottom, which takes all of the height that the first one leaves.
function twoRows(facts, tokens, base, variant) {
  const id = `navigation-bar.${variant}-compose`;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const [plain, full] = [id, `${id}-subtitle`].map((one) => facts.cases[one] && { height: facts.cases[one].geometry.frame.height, ...titles(facts, tokens, base, one) });
  const leading = frame(facts, id, "leading");
  // The icons stand in the middle of the first row.
  const row = leading.y * 2 + leading.height;
  const below = ({ height, last }) => height - last.y - last.height;
  const only = [`variant:${variant}`];
  const subtitled = { if: [...only, "slot:subtitle"] };
  const icons = {
    name: "icons",
    only,
    style: { ...ends, height: row, paddingX: leading.x, justifyContent: "spaceBetween" },
    parts: [
      { name: "leading", style: { ...ends, color: color("navigation") }, slot: "leading" },
      { name: "space", style: { grow: 1 } },
      { name: "actions", style: { ...ends, color: color("actions") }, slot: "actions" },
    ],
  };
  const words = {
    name: "titles",
    only,
    style: { direction: "column", justifyContent: "end", grow: 1, paddingX: plain.title.x, paddingBottom: below(plain) },
    when: [...(full ? [{ if: ["slot:subtitle"], style: { paddingBottom: below(full) } }] : []), { ...CENTERED, style: { alignItems: "center" } }],
    parts: (full ?? plain).parts,
  };
  const heights = [{ if: only, style: { minHeight: plain.height } }, ...(full ? [{ ...subtitled, style: { minHeight: full.height } }] : [])];
  return { heights, parts: [icons, words] };
}

/// The bar with a search bar in it, which stands in the middle of the room between the icons. Its
/// old form has no color of its own.
function withSearch(root, facts, tokens) {
  const id = "navigation-bar.search-compose";
  const icons = `${id}-icons`;
  const color = (name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const only = { if: ["variant:search|top-search"] };
  const [input, leading] = [frame(facts, id, "input"), frame(facts, icons, "leading")];
  root.when.push(
    { ...only, style: { minHeight: 0, paddingX: 0 } },
    { if: ["variant:search"], style: { background: color("container") } },
    { if: ["variant:search", ...SCROLLED.if], style: { background: color("scrolled") } },
    { if: ["variant:top-search"], style: { background: "#00000000" } },
  );
  part(root, "leading").when.push({ ...only, style: { marginStart: leading.x } });
  part(root, "actions").when.push({ ...only, style: { marginEnd: leading.x } });
  const room = { paddingX: input.x, paddingY: input.y, minWidth: 0, justifyContent: "center" };
  (part(root, "content").when ??= []).push({ ...only, style: room });
}

export function navigationBar(entry, facts, tokens, base) {
  const one = extend(entry, ({ root }) => {
    oneRow(root, facts, tokens, base);
    withSearch(root, facts, tokens);
  });
  delete one.open;
  const rows = TWO_ROWS.map((variant) => twoRows(facts, tokens, base, variant));
  const reset = { ...NO_ROOM, paddingX: 0, direction: "column", alignItems: "stretch" };
  const made = withVariants(one, TWO_ROWS.join("|"), reset, rows.flatMap(({ parts }) => parts));
  made.root.when.push(...rows.flatMap(({ heights }) => heights));
  return made;
}

/// The bar at the bottom of a page: its content below a small room, and a floating action
/// button that has a room of its own at the end.
export function bottomBar(root, facts, tokens) {
  const [bar, action, flexible] = ["toolbar-compose-bar", "toolbar-compose-fab", "toolbar.flexible-compose-bar"];
  const color = (id, name) => tokens.of(answer(facts, id, (one) => one.colors[name]));
  const { width, height } = facts.cases[bar].geometry.frame;
  const [first, fab, spread] = [frame(facts, bar, "first"), frame(facts, action, "fab"), frame(facts, flexible, "first")];
  // The content is in the middle of what the room above it leaves.
  const above = first.y * 2 + first.height - height;
  const colors = { background: color(bar, "container"), color: color(bar, "content") };
  root.style = { ...root.style, minHeight: height, ...NO_ROOM, paddingTop: above, paddingStart: first.x, paddingEnd: first.x, ...colors };
  (root.when ??= []).push({ if: ["variant:flexible"], style: { minHeight: facts.cases[flexible].geometry.frame.height, paddingTop: 0, paddingStart: spread.x, paddingEnd: spread.x } });
  const items = part(root, "items");
  (items.when ??= []).push({ if: ["variant:flexible"], style: { justifyContent: "spaceBetween" } });
  part(root, "action").style = { alignSelf: "start", marginTop: fab.y - above, marginEnd: width - fab.x - fab.width - first.x };
}
