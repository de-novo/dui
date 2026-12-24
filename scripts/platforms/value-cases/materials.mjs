// Materials of UIKit over blocks of color, which they blur and mix with a color of their own.
import { BLUE, GREEN, RED, WHITE, view } from "./given.mjs";

const paint = (color) => ["UIKit.UIView.backgroundColor", color];
const known = (value) => ({ value });
const block = (color, x) => view("UIView", [x, 0, 40, 120], [paint(color)]);
const effect = (value) => ["UIKit.UIVisualEffectView.effect", value];
/// A material in the middle of four blocks, so that its edge shows as well.
const over = (value, children) => ({
  size: [160, 120],
  scenes: ["light", "dark"],
  root: view("UIView", [0, 0, 160, 120], [paint(WHITE)], {
    children: [...[RED, GREEN, BLUE, WHITE].map((color, at) => block(color, at * 40)), view("UIVisualEffectView", [20, 20, 120, 80], [effect(value)], children ? { children } : {})],
  }),
});
const material = (name) => over({ "blurEffect.style": known(name) });

const BLACK = [0, 0, 0, 255];
const HALF = [255, 255, 255, 128];
const [WIDE, HIGH] = [120, 80];
/// Content of four colors in a material, as one style of vibrancy shows it: across all the
/// blocks behind the material, one color above the other.
const vibrant = (style, blur) =>
  over({ "blurEffect.style": known(blur) }, [
    view("UIVisualEffectView", [0, 0, WIDE, HIGH], [effect({ "vibrancyEffect.style": known(style), "vibrancyEffect.effect.style": known(blur) })], {
      children: [WHITE, BLACK, RED, HALF].map((color, at) => view("UIView", [10, 4 + at * 19, 100, 15], [paint(color)])),
    }),
  ]);
const STYLES = ["label", "secondaryLabel", "tertiaryLabel", "quaternaryLabel", "fill", "secondaryFill", "tertiaryFill", "separator"];

export const materials = {
  "material-ultra-thin": material("systemUltraThinMaterial"),
  "material-thin": material("systemThinMaterial"),
  "material-regular": material("systemMaterial"),
  "material-thick": material("systemThickMaterial"),
  "material-chrome": material("systemChromeMaterial"),
  ...Object.fromEntries(STYLES.map((style) => [`vibrant-${style.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`, vibrant(style, "systemMaterial")])),
};
