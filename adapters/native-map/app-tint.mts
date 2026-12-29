// Keep cyclic SDK trees and inherited JS color references off the JSON wire.
import { appearance } from "./appearance.mts";
import { project } from "./rust.mts";
import rules from "../../rules/input/app-tint.v1.json" with { type: "json" };

type Fact = { path: string; value: unknown };
export function tintAt(platform: string, widget: { facts?: Fact[] }, around?: { said?: unknown }) {
  const input = project("tint_observations", rules.platforms, platform, widget);
  if (!input) return around;
  // Native filter skips sparse slots and rejects malformed SDK lists.
  // Never read the value of a fact that Rust did not select.
  const facts = (widget.facts ?? [])
    .filter(({ path }) => input.paths.includes(path))
    .map(({ path, value }) => ({ path, value }));
  const change = appearance("tint", { platform, args: input.args, facts, said: around?.said });
  return project("tint_result", change, around);
}
