// The measured cases of the Android host for the builders of the `android-views` look. As in
// ../gtk-look/facts.mjs, a builder names the place in a picture that shows a color, and a color
// that the picture does not show is an error.
import { Facts } from "../gtk-look/facts.mjs";
import { nodeOf } from "./probes.mjs";

export class ViewFacts extends Facts {
  /// What the host says about a view inside a case.
  node(id, name, at = 0) {
    return nodeOf(this.case(id), name, at);
  }

  /// The frame of a view inside a case.
  view(id, name, at = 0) {
    return this.node(id, name, at).frame;
  }

  /// Where a view draws one of its pictures.
  drawable(id, name, drawable) {
    return nodeOf(this.case(id), name).drawables[drawable];
  }

  /// How high a view stands over the page.
  elevation(id) {
    return this.case(id).parts.nodes[0].elevation ?? 0;
  }

  /// A corner to the whole point: a picture reads it a little small.
  corner(id, name = "radius") {
    return Math.round(this.probe(id, name));
  }

  /// The first run of a row or column that is painted: where it starts and how long it is.
  /// Pixels that are painted partly are not counted.
  run(id, name, color, scheme = "light") {
    const found = this.probe(id, name, scheme).filter(([, , paint]) => this.shows(color, paint, scheme));
    if (!found.length) throw new Error(`${id} has no run of ${color} in ${name}`);
    const last = found.at(-1);
    return { start: found[0][0], length: last[0] + last[1] - found[0][0], parts: found };
  }

  /// How opaque an opaque piece is drawn at a place.
  opacity(id, name) {
    return Number.parseInt(this.probe(id, name).slice(7) || "ff", 16) / 255;
  }

  /// The color of the `at`th text, as the view answers it.
  textColor(id, color, at = 0) {
    for (const scheme of ["light", "dark"]) {
      const seen = this.case(id).scenes[scheme].colors[at];
      if (!this.shows(color, seen, scheme)) throw new Error(`${id} draws its text in ${seen} in ${scheme}, not ${color}`);
    }
    return color;
  }
}
