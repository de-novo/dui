// The color that an app gives everything in a view: `UIView.tintColor` and `View.tint(_:)`. The
// controls inside draw with it, each with the shades its look makes of it. The nearest one wins,
// and none (`null`) brings the color of the system back. rules/input/app-tint.v1.json names where a
// platform says it and the colors of a look that change with it.
import { appearance } from "./appearance.mjs";
import rules from "../../rules/input/app-tint.v1.json" with { type: "json" };

export const shadeOf = (shade, tint) => appearance("shade", { shade, tint });

// Send just tint inputs. Unrelated widget members can contain whole trees.
export function tintAt(platform, widget, around) {
  if (!Object.hasOwn(rules.platforms, platform)) return around;
  const { says } = rules.platforms[platform];
  const args = {};
  for (const by of says) for (const name of by.arguments)
    if (widget.arguments && Object.hasOwn(widget.arguments, name)) args[name] = widget.arguments[name];
  const facts = (widget.facts ?? []).filter(({ path }) => says.some((by) => by.facts.includes(path))).map(({ path, value }) => ({ path, value }));
  const change = appearance("tint", { platform, args, facts, said: around?.said });
  if (!change) return around;
  if (change.reset) return;
  const { said, colors, yields } = change;
  return yields ? { ...around, colors: { ...colors, ...around.colors } } : { said, colors: { ...around?.colors, ...colors } };
}
