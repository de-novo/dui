// The facts of GTK's own theme for its builders: those of ../gtk-look/facts.mjs, and the columns
// down its boxes. A graded fill is named by one word: `$raised` at its top, `$raisedLow` one
// point above its bottom edge and `$raisedEnd` at that edge.
import { Facts } from "../gtk-look/facts.mjs";

/// The corners of the theme's boxes lie on whole points; a picture reads them a little small
/// where the edge is as light as what is behind it.
export class BoxFacts extends Facts {
  radius(id, name = "radius") {
    return Math.round(this.probe(id, name));
  }

  /// `paint` for several places at once, in an active and in an inactive window.
  shown(id, places, options) {
    for (const [name, color] of Object.entries(places)) this.paint(id, name, color, options);
  }

  /// Checks what a box shows down its column: its `edge`, its `fill`, one color or the word of a
  /// graded one, and the line `below` it.
  box(id, { edge, fill, below, at = "column" }, options) {
    const graded = Boolean(this.colors[`${fill?.slice(1)}End`]);
    this.shown(id, {
      ...(edge ? { [`${at}.edge.0`]: edge } : {}),
      ...(fill ? { [`${at}.fill.0`]: fill, [`${at}.fill.2`]: graded ? `${fill}Low` : fill } : {}),
      ...(fill && !graded ? { [`${at}.fill.3`]: fill } : {}),
      ...(below ? { [`${at}.below`]: below } : {}),
    }, options);
  }
}
