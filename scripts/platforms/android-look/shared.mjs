// Parts and rules the builders share.

/// A look entry read from the host. `open` names what is not drawn as Android draws it.
export const look = (root, open = []) => ({ source: "measured", ...(open.length ? { open: open.map((what) => (typeof what === "string" ? { what } : what)) } : {}), root });
export const text = (name, type, style) => ({ name, ...(type ? { type } : {}), ...(style ? { style } : {}), slot: name });
export const rule = (conditions, style) => ({ if: conditions, style });
export const centred = { alignItems: "center", justifyContent: "center" };

/// The highlight over a view in each state, over its own color where the pictures show it so.
/// A pressed view has a ripple that has spread to the edge.
export const HIGHLIGHTS = { hovered: "$hovered", focused: "$highlight", pressed: "$pressed" };
export const highlights = (more = []) => Object.entries(HIGHLIGHTS).map(([state, background]) => rule([...more, state], { background }));

/// The round highlight around a mark; `more` holds what other states change.
export const halo = (size, at, more = []) => ({
  name: "halo",
  style: { position: "absolute", ...at, square: size, borderRadius: size / 2 },
  when: [...highlights(), ...more],
});
