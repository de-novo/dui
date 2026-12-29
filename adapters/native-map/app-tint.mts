// The tint of a widget, for the picture comparison of render-gpui.
import { content } from "./content-host.mts";

type Fact = { path: string; value: unknown };
export const tintAt = (platform: string, widget: { facts?: Fact[] }, around?: { said?: unknown }) =>
  content("moments.tint", platform, widget, around);
