type Fact = [path: string, value: unknown, more?: { unit?: string; state?: string; on?: string }];
export function convertCase(entry: { platform: string; facts: Fact[]; around?: Fact[] }): {
  on?: string;
  state?: string;
  style: [string, { kind: string; value?: unknown }][];
  open?: string[];
}[];
export function problemOf(
  entry: Parameters<typeof convertCase>[0],
  place: string,
): string | undefined;
