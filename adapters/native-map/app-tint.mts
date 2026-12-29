// The tint of a widget, from the rules of its platform.
import { around as run } from "./appearance.mts";
import rules from "../../rules/input/app-tint.v1.json" with { type: "json" };

type Fact = { path: string; value: unknown };
export const tintAt = (platform: string, widget: { facts?: Fact[] }, around?: { said?: unknown }) =>
  run("tint", rules.platforms, platform, widget, around);
