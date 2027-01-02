type Text = { kind: "text"; id: string; location: object; parts: unknown[] };
export type FactElement = {
  kind: "element";
  id: string;
  location: object;
  style: {
    property: string;
    value: { kind: string; unit?: string; value?: unknown };
    when?: unknown;
  }[];
  children: (FactElement | Text)[];
  unresolvedStyle?: unknown[];
};
