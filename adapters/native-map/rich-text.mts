// Keep UTF-16 code units and opaque callbacks on the Node side.
import { checkedProject } from "./rust.mts";
const textPorts = {
  declarations: {},
  unit: (s: string, i: number) => s.charCodeAt(i),
  point: String.fromCodePoint,
  cut: (s: string, start: number, end?: number) => s.slice(start, end),
  join: (items: string[]) => items.join(""),
  push: (target: unknown[], values: unknown[]) => target.push(...values),
  invalidSpans: (value: unknown[]) => value.map((span) => span),
  cycle: () => {
    throw new RangeError("Maximum call stack size exceeded");
  },
  omit: (args: Record<string, unknown>, key: string) => {
    const { [key]: _removed, ...rest } = args;
    return rest;
  },
};
export function rich(
  name: string,
  a: unknown,
  b?: unknown,
  c?: unknown,
  ports: object = textPorts,
) {
  return checkedProject("rich_content", name, a, b, c, ports);
}
export const pangoMarkup = (value: string) => rich("pangoMarkup", value);
export { textPorts };
