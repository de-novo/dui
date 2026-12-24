// How a case writes the values of native inputs. A case is a tree of views or layers with
// nothing but the inputs an application sets: `facts` are `[input, value, unit]` as the
// converter takes them. The host sets them on the toolkit's own objects, and the comparison
// converts the same facts into the model, so a case never says how dui should draw it.
export const dp = (value) => ({ value, unit: "dp" });
export const rect = (x, y, width, height) => ({ x: dp(x), y: dp(y), width: dp(width), height: dp(height) });
export const BLUE = [0, 96, 224, 255];
export const RED = [216, 48, 40, 255];
export const GREEN = [32, 144, 72, 255];
export const GREY = [120, 120, 128, 255];
export const WHITE = [255, 255, 255, 255];

/// A view of this class with these facts, a frame in the view around it first.
export const view = (type, frame, facts = [], more = {}) => ({ view: type, facts: [["UIKit.UIView.frame", rect(...frame)], ...facts], ...more });
/// A layer of this class, placed in the layer around it.
export const layer = (type, frame, facts = [], more = {}) => ({ view: type, facts: [["QuartzCore.CALayer.frame", rect(...frame)], ...facts], ...more });

/// The matrix that moves, turns by degrees and scales, as Core Animation keeps it.
export function matrix({ x = 0, y = 0, turn = 0, scale = 1 }) {
  const [cos, sin] = [Math.cos((turn * Math.PI) / 180) * scale, Math.sin((turn * Math.PI) / 180) * scale];
  return [cos, sin, 0, 0, -sin, cos, 0, 0, 0, 0, 1, 0, x, y, 0, 1];
}
