import type { controlScreen } from "../../adapters/native-map/controls.mts";

type Widget = Omit<Parameters<typeof controlScreen>[0], "platform" | "location">;
type Screen = ReturnType<typeof controlScreen>;
type ShortChild = string | ShortNode;
type ShortNode = {
  tag: string;
  control?: Omit<NonNullable<Screen["node"]["control"]>, "slots">;
  slots?: Record<string, ShortChild[]>;
  symbol?: string;
  image?: string;
  style?: Record<string, unknown>;
  content?: ShortChild[];
  open?: string[];
};

export function convertWidget(platform: string, widget: Widget): ShortNode & Omit<Screen, "node">;
