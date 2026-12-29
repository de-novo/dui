// The colors of a design, for the scripts that measure and compare pictures.
import { content } from "./content-host.mts";

type Fields = Record<string, any>;
export const seedColors = (platform: string, seed: unknown) =>
  content("themes.seed", platform, seed);
export const withThemeColors = (control: Fields, around?: Fields) =>
  content("themes.apply", control, around);
