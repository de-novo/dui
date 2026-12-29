type Source = {
  syntax: string;
  text: string;
  location: { file: string; line: number; column: number; start: number; end: number };
};
type Fact = {
  platform: string;
  path: string;
  from: Source;
  value?: unknown;
  unit?: string;
  on?: string;
  state?: string;
};
type Output = {
  style: { property: string; value: { kind: string; value?: unknown }; from: Source }[];
  unresolvedStyle: { reason: string }[];
};
export function convertElements(
  elements: Fact[][],
): (Output & { parts?: (Output & { on?: string; state?: string })[] })[];
export function convertElement(
  facts: Fact[],
  sourceForGroup?: (...args: any[]) => Source,
  options?: Record<string, unknown>,
): ReturnType<typeof convertElements>[number];
