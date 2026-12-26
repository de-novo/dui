type ScrollRule = {
  says: string;
  position?: string;
  id?: string;
  anchor?: string;
  offset?: string;
  holder?: string;
  inset?: string;
  edges?: Record<string, string>;
  named?: string;
  inside?: string[];
  anchors?: Record<string, string>;
  reveal?: Record<string, unknown>;
};
type View = {
  platform: string;
  type?: string;
  arguments?: Record<string, unknown>;
  facts?: { path: string; value?: unknown }[];
  declares?: [string, unknown][];
  unread?: string[];
};
export function scrolled(node: View, rule: ScrollRule): View;
