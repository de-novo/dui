import { android } from "../../../adapters/native-map/rust.mts";
// What the pickers of the library share: texts, pictures and buttons at the places the host has
// them in the window of the dialog.
const { paddingOf, rule } = android.material;

export { rule };

const STATES = ["hovered", "pressed", "focused"];
/// The three highlights of a button in `ink`; a finger may have a color of its own.
export const inks = (ink, [hovered, pressed, focused], finger = ink) => [`${ink}/${hovered}`, `${finger}/${pressed}`, `${ink}/${focused}`];
/// The rules of a part that is touched, whose ground is `under` where it has one.
export const touches = (part, colors, under) =>
  STATES.map((state, at) => rule([`has:touched-${part}`, state], { background: under ? `${colors[at]} over ${under}` : colors[at] }));

export const CENTRED = { alignItems: "center", justifyContent: "center" };
const round = (value) => Math.round(value * 100) / 100;

/// The measured case of a picker, asked for its texts by their words.
export class Window {
  constructor(facts, id) {
    this.facts = facts;
    this.id = id;
    this.frame = facts.size(id);
  }

  view(name, at) {
    return this.facts.view(this.id, name, at);
  }

  named(id, name) {
    const found = this.facts.case(this.id).parts.nodes.find((one) => one.id === id);
    if (!found) throw new Error(`${this.id} has no view ${id}`);
    return name ? found.drawables[name] : found.frame;
  }

  words(text, after = 0) {
    const { labels } = this.facts.case(this.id).parts;
    const at = labels.findIndex((one, index) => index >= after && one.text === text);
    if (at < 0) throw new Error(`${this.id} has no text ${text}`);
    return { ...labels[at], at };
  }

  /// The style of a text in a color that the picture shows it in. `upper` is a text in capitals.
  font(text, color, { after, upper } = {}) {
    const { font, frame, at } = this.words(text, after);
    this.facts.textColor(this.id, color, at);
    const spacing = font.letterSpacing ?? 0;
    return {
      fontSize: font.size,
      fontWeight: font.weight,
      letterSpacing: round(font.size * spacing),
      fontExtentPadding: paddingOf({ frame, font }),
      whiteSpace: "nowrap",
      ...(upper && { textTransform: "uppercase" }),
      color,
    };
  }

  /// A text at its place in the window.
  text(text, color, part, form) {
    const { frame } = this.words(text);
    const style = {
      position: "absolute",
      left: frame.x,
      top: frame.y,
      ...this.font(text, color, form),
    };
    return { name: "text", style, ...part };
  }

  /// The highlight of a button without a ground, at its place from the `edge`.
  highlight(part, frame, colors, borderRadius, edge = "left") {
    const from = edge === "left" ? frame.x : this.frame.width - frame.x - frame.width;
    const { y: top, width, height } = frame;
    return {
      name: "highlight",
      only: [`has:touched-${part}`],
      style: { position: "absolute", [edge]: from, top, width, height, borderRadius },
      when: touches(part, colors),
    };
  }

  /// Checks what the host shows on a touched part against its rules.
  touched(part, colors, under) {
    STATES.forEach((state, at) => this.facts.paint(`${this.id}-${part}-${state}`, "touched", `${colors[at]} over ${under}`));
    return colors;
  }

  /// A picture in the middle of a button that has no ground, at its place from the `edge`, or
  /// `before` the middle.
  picture(name, frame, glyph, color, edge = "left", before = 0) {
    const from = edge === "left" ? frame.x : this.frame.width - frame.x - frame.width;
    return {
      name,
      style: {
        ...CENTRED,
        position: "absolute",
        [edge]: from,
        top: frame.y,
        width: frame.width,
        height: frame.height,
        color,
      },
      parts: [{ name: "i", style: { square: 24, ...(before && { marginEnd: 2 * before }) }, glyph }],
    };
  }

  /// A button with a text at its place from the right side. `ready` says when it can be used, and
  /// `ink` is the color of its text on a ground that the plain button is not made for.
  action(name, id, label, ready, ink) {
    const { x, y, width, height } = this.named(id);
    const placed = (state) => ({
      kind: "button",
      variant: "button-bar",
      texts: { label },
      ...(state && { state: [state] }),
    });
    const place = {
      ...CENTRED,
      position: "absolute",
      right: this.frame.width - x - width,
      top: y,
      width,
      height,
    };
    if (ink) {
      const text = {
        name: "label",
        type: "labelLarge",
        style: { whiteSpace: "nowrap", color: ink },
        when: [rule([`!${ready}`], { color: `${ink}/0.6` })],
        text: label,
      };
      return [{ name, style: place, parts: [text] }];
    }
    if (!ready) return [{ name, style: place, parts: [{ name: "button", use: placed() }] }];
    return [
      { name, only: [ready], style: place, parts: [{ name: "button", use: placed() }] },
      {
        name,
        only: [`!${ready}`],
        style: place,
        parts: [{ name: "button", use: placed("disabled") }],
      },
    ];
  }
}

/// The window of a dialog: a surface in `color` with its corners over the page.
export function ground(facts, id, color, corner = facts.corner(id)) {
  return {
    borderRadius: corner,
    background: facts.paint(id, "fill", color),
    color: "$onSurface",
    elevation: facts.elevation(id),
  };
}

/// The parts of one form of a picker.
export const formed = (only, parts) =>
  parts.map((one) => ({ ...one, only: [...only, ...(one.only ?? [])] }));
