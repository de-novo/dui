// Layout parameters belong to the containing view. A frame gives its children
// the same padded space, while a relative layout positions even its unlinked
// children independently. Keep the reader's resolved values and source spans.
type Source = { text: string; location: object };
type Fact = { path: string; from: Source; value?: unknown };
type Element = {
  tag: string;
  parent: number | null;
  opening: Source;
  literals: Record<string, string>;
  facts: Fact[];
};
type Value = { kind: string; value?: unknown; unit?: string; tracks?: object[] };
type View = {
  style: { property: string; value: Value; from: Source }[];
  unresolvedStyle: { reason: string }[];
};
type Rules = {
  isSiblingRule: (name: string) => boolean;
  siblingConstraint: (
    rules: never[],
    read: (name: string) => Fact | undefined,
    direction: string,
  ) => string | undefined;
};
const keyword = (value: string) => ({ kind: "keyword", value });
const last = (view: View, key: string) => view.style.findLast((d) => d.property === key)?.value;

// Android centers the frame first, then offsets it by the entire difference
// of the opposite margins. Centering the margin box already accounts for half.
// Apply only the remaining translation, leaving the measured margins intact.
function center(view: View, from: Source, axis: "x" | "y", rtl: boolean) {
  const horizontal = axis === "x";
  const near = last(view, horizontal ? "marginStart" : "marginTop");
  const far = last(view, horizontal ? "marginEnd" : "marginBottom");
  if (!near && !far) return;
  const unit = (near ?? far)?.unit;
  const amount = (v: Value | undefined) =>
    !v ? 0 : v.kind === "length" && v.unit === unit && typeof v.value === "number" ? v.value : NaN;
  const by = (amount(near) - amount(far)) / 2;
  const key = horizontal ? (rtl ? "right" : "left") : "top";
  if (!by && Number.isFinite(by)) return;
  if (
    !Number.isFinite(by) ||
    !["dp", "px"].includes(unit ?? "") ||
    last(view, key) ||
    (last(view, "position") && last(view, "position")?.value !== "relative")
  ) {
    view.unresolvedStyle.push({
      ...from,
      reason: "Centered layout gravity needs resolved opposite margins and a free offset",
    });
    return;
  }
  if (!last(view, "position"))
    view.style.push({ property: "position", from, value: keyword("relative") });
  view.style.push({ property: key, from, value: { kind: "length", unit, value: by } });
}

function frame(view: View, from: Source) {
  if (last(view, "display")) return false;
  const track = { kind: "tracks", tracks: [{ min: { value: 0, unit: "dp" }, max: { fr: 1 } }] };
  view.style.push(
    ...[
      { property: "display", value: keyword("grid") },
      { property: "gridTemplateColumns", value: track },
      { property: "gridTemplateRows", value: track },
      { property: "alignItems", value: keyword("start") },
      { property: "justifyItems", value: keyword("start") },
    ].map((d) => ({ ...d, from })),
  );
  return true;
}

export function placeChildren(elements: Element[], views: View[], sides: string[], rules: Rules) {
  const groups = new Map<number, number[]>();
  elements.forEach(({ parent }, index) => {
    if (parent === null) return;
    if (!groups.has(parent)) groups.set(parent, []);
    groups.get(parent)?.push(index);
  });
  for (const [at, children] of groups) {
    const { tag, opening, literals } = elements[at];
    const rtl = sides[at] === "rtl";
    if (tag === "RelativeLayout") {
      // The normal sibling pass already supplies every edge if a link is present,
      // including its diagnostic when the target or margin is unknown.
      if (children.some((i) => elements[i].facts.some((f) => rules.isSiblingRule(f.path.slice(7)))))
        continue;
      for (const i of children) {
        const read = (key: string) => elements[i].facts.findLast((f) => f.path === "R.attr." + key);
        const from = read("layout_width")?.from;
        if (!from || last(views[i], "edgeConstraint")) continue;
        const text = rules.siblingConstraint([], read, sides[at]);
        if (text)
          views[i].style.push({
            from,
            property: "edgeConstraint",
            value: keyword(JSON.stringify(text)),
          });
        else
          views[i].unresolvedStyle.push({
            ...from,
            reason: "Relative placement needs resolved margins and parent edges",
          });
      }
      continue;
    }
    const stack = tag === "FrameLayout";
    if (!stack && tag !== "LinearLayout") continue;
    if (stack) {
      if (children.length === 1 && elements[children[0]].literals.layout_gravity === undefined)
        continue;
      if (!frame(views[at], opening)) continue;
    }
    for (const i of children) {
      const view = views[i],
        from = elements[i].opening;
      if (stack)
        for (const property of ["gridColumnStart", "gridRowStart"])
          view.style.push({ property, value: { kind: "number", value: 1 }, from });
      const own = last(view, "alignSelf")?.value;
      if (stack && last(view, "justifySelf")?.value === "center") center(view, from, "x", rtl);
      if (own === "center")
        center(view, from, stack || literals.orientation !== "vertical" ? "y" : "x", rtl);
    }
  }
}

// The SDK clips a padded ViewGroup to its content unless the layout opts out.
// Use the existing public attribute converter for that default too.
export function clipAtPadding(element: Element, view: View, convert: (facts: Fact[]) => View) {
  if (!["RelativeLayout", "FrameLayout", "LinearLayout"].includes(element.tag)) return;
  if (element.facts.some((f) => f.path === "R.attr.clipToPadding")) return;
  if (
    view.style.some((d) =>
      [
        "overflowX",
        "overflowY",
        "overflowClipBox",
        "initialScrollOffsetX",
        "initialScrollOffsetY",
      ].includes(d.property),
    )
  )
    return;
  if (
    !view.style.some(
      (d) =>
        d.property.startsWith("padding") &&
        d.value.kind === "length" &&
        typeof d.value.value === "number" &&
        d.value.value > 0,
    )
  )
    return;
  const defaultClip = {
    platform: "Android",
    owner: element.tag,
    path: "R.attr.clipToPadding",
    value: true,
    from: element.opening,
  };
  const result = convert([defaultClip]);
  view.style.push(...result.style);
  view.unresolvedStyle.push(...result.unresolvedStyle);
}
