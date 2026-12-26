type FrameRule = {
  by: string;
  of: Record<string, string>;
  control: string;
  slot: string;
  picture: string[];
  declares?: [string, unknown][];
};
type Fact = { path: string; value?: unknown };
type View = {
  platform: string;
  type?: string;
  arguments?: Record<string, unknown>;
  facts?: Fact[];
};
type Picture = Pick<View, "type" | "arguments" | "facts"> & { declares?: FrameRule["declares"] };

export function framed(
  view: View,
  rule: FrameRule,
):
  | View
  | {
      platform: string;
      type?: string;
      facts: Fact[];
      control: { kind: string; variant: string };
      slots: Record<string, Picture[]>;
    };
