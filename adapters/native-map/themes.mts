// Proof tools supply table data once. Keep the ordered tree in Rust from
// the first setter through composition, theme inheritance and adaptation.
import { readFileSync, readdirSync } from "node:fs";
import { withLocale } from "./calendar.mts";
import { lengths } from "./tree.mts";
import { transfer } from "./inputs.mts";
import { changeRules, tintInputs } from "./content.mts";

const read = (theme: string, value: object) =>
  transfer({ op: "widget", action: { theme } }, value) ?? undefined;
let installed = false;
function install() {
  if (installed) return;
  const folder = new URL("../../rules/controls/", import.meta.url);
  const tables = readdirSync(folder).filter(
    (k) => k.endsWith(".v1.json") && k !== "bindings.v1.json",
  );
  read(
    "install",
    Object.fromEntries(
      tables.map((k) => [k.slice(0, -8), JSON.parse(readFileSync(new URL(k, folder), "utf8"))]),
    ),
  );
  installed = true;
}
export function ready(view: { platform: string }) {
  const { platform } = view;
  if (changeRules(platform).themes) install();
  return read("ready", { platform, view });
}
export function colorsOf(look: string, kind: string, variant?: string | null) {
  install();
  return new Set<string>(read("used", { look, kind, variant }));
}
export function colorIn(look: string, token: string, scheme: string) {
  install();
  return read("color", { look, token, scheme });
}
export const seedColors = (platform: string, seed: unknown) => read("seed", { platform, seed });
export const shadeOf = (shade: unknown, tint: string) => read("shade", { shade, tint });
export const lightness = (color: number[], tone: number) => read("lightness", { color, tone });
export function withThemeColors(control: object, theme?: object) {
  if (!theme) return control;
  install();
  return read("apply", { control, theme });
}
type Node = { arguments?: Record<string, unknown>; facts?: unknown[] };
export function tintAt(platform: string, view: Node, around?: object) {
  const [args, paths] = tintInputs(platform);
  if (
    !args.some((k) => view.arguments && Object.hasOwn(view.arguments, k)) &&
    !view.facts?.some((f) => paths.includes((f as { path: string }).path))
  )
    return around;
  return read("tint", { platform, view: { arguments: view.arguments, facts: view.facts }, around });
}
export const asCall = (platform: string, value: string, texts?: unknown[]) =>
  texts?.length ? (read("text", { platform, value }) ?? value) : value;
type Parent = { platform: string; icons?: object; texts?: object[] };
export function dressedWidget(parent: Parent, view: Node, theme?: object) {
  const { platform, texts, icons } = parent;
  return unpack(read("dressed", { platform, view, theme, texts, icons }));
}

// The host supplies grapheme counts and ICU data. Most widgets can go
// straight from the inherited environment to both argument plans.
export function widgetStep(parent: Parent & { environment?: object }, view: Node, theme?: object) {
  const { platform, texts, icons, environment: outer } = parent;
  const counts = changeRules(platform).fieldCounter ? lengths(view.arguments) : undefined;
  const reply = withLocale("step", { platform, view, outer, lengths: counts, theme, texts, icons });
  if (reply.ready) reply.ready = unpack(reply.ready);
  return reply;
}

type Dressed = [
  { node: { arguments?: Record<string, { facts?: object[] }> }; look?: string; texts?: object[] },
  string | null,
  { inside: string[] },
];
function unpack([{ node, look, texts }, kind, prepared]: Dressed) {
  const inside = prepared.inside.flatMap((key) => node.arguments?.[key]?.facts ?? []);
  return { node, look, texts, kind: kind ?? undefined, prepared: { ...prepared, inside } };
}
export function iconsInside(
  platform: string,
  node: { type: string; theme?: object; iconTheme?: object },
  around: object,
  control: { look?: string; kind?: string } | undefined,
  slot: string,
  location: object,
) {
  if (!changeRules(platform).icons) return;
  const { type, theme, iconTheme } = node;
  return read("icons", {
    platform,
    view: { type, theme, iconTheme },
    around,
    control: control && { look: control.look, kind: control.kind },
    slot,
    location,
  });
}
type Rule = { styled?: string; piece?: string[] };
function append(
  found: { children: unknown[] },
  value: unknown,
  { rule, given }: { rule: Rule; given: object },
) {
  const children = read("annotated", { rule, value, args: given });
  if (!children) return false;
  found.children.push(...children);
}
export const annotatedTextActions = { styled: append, piece: append, resource: append };
