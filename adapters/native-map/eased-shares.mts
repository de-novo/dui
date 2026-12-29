// How far a value is on its way at a share of the time, by an easing of the model (source model §9).
import { around } from "./appearance.mts";
export const eased = (easing: unknown, share: number): number =>
  around("eased", undefined, easing, share);
