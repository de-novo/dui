//! The application only sees the realm's objects. Exercise the Wasm rules
//! through the context and check the values which survive rejected setters.
mod support;
use serde_json::json;
use support::observe;

#[test]
fn canvas_state_and_transform_round_trip() {
    let actual = observe(
        r#"
const ctx = document.createElement('canvas').getContext('2d');
ctx.globalAlpha = .75;
ctx.globalAlpha = Infinity;
ctx.font = 'italic .5rem/2 serif';
ctx.font = '10.px sans';
ctx.lineJoin = 'bevel';
ctx.lineJoin = 'BEVEL';
ctx.setLineDash([1,2,3]);
ctx.setLineDash([1,-1]);
ctx.translate(3, 4);
ctx.scale(2, 4);
const matrix = ctx.getTransform();
const point = matrix.transformPoint({ x: 2, y: 3 });
const original = matrix.inverse().transformPoint(point);
return [ctx.globalAlpha, ctx.font, ctx.lineJoin, ctx.getLineDash(),
        point.x, point.y, original.x, original.y];
"#,
    );
    assert_eq!(
        actual,
        json!([
            0.75,
            "italic .5rem/2 serif",
            "bevel",
            [1, 2, 3, 1, 2, 3],
            7,
            16,
            2,
            3
        ])
    );
}

#[test]
fn canvas_errors_precede_later_getters_and_allocation() {
    let actual = observe(
        r#"
const ctx = new OffscreenCanvas(10, 20).getContext('2d');
const trace = [];
class Pixels extends Uint8ClampedArray {
  get length() { trace.push('length'); return super.length; }
}
for (const read of [
  () => new ImageData(new Pixels(4), 0),
  () => new ImageData(new Pixels(7), 1),
  () => new ImageData(4097, 4096),
  () => ctx.createRadialGradient(0,0,-1,0,0,NaN),
  () => ctx.createRadialGradient(0,0,-1,0,0,1),
  () => ctx.createPattern(null, 'invalid')
]) {
  try { read(); } catch (error) { trace.push(error.name); }
}
return trace;
"#,
    );
    assert_eq!(
        actual,
        json!([
            "IndexSizeError",
            "length",
            "length",
            "IndexSizeError",
            "RangeError",
            "TypeError",
            "IndexSizeError",
            "SyntaxError"
        ])
    );
}

#[test]
fn canvas_exotic_lengths_and_invalid_receivers_preserve_host_errors() {
    let actual = observe(
        r#"
const failure = operation => {
  try { operation(); } catch (error) { return [error.name, error.message]; }
  return null;
};
const same = (actual, expected) =>
  JSON.stringify(failure(actual)) === JSON.stringify(failure(expected));
const result = [];
for (const read of [2, 3, 4]) {
  let count = 0;
  class Pixels extends Uint8ClampedArray {
    get length() { return ++count === read ? 4n : 4; }
  }
  result.push(same(() => new ImageData(new Pixels(4), 1), () => 4n / 4), count);
}
const missing = new WeakMap();
for (const method of ['multiply', 'multiplySelf', 'preMultiplySelf']) {
  result.push(same(() => DOMMatrix.prototype[method].call({}), () => missing.get({})[0]));
}
for (const method of ['inverse', 'transformPoint']) {
  result.push(same(() => DOMMatrix.prototype[method].call({}), () => {
    const [a, b, c, d, e, f] = missing.get({});
  }));
}
return result;
"#,
    );
    assert_eq!(
        actual,
        json!([true, 2, true, 3, true, 4, true, true, true, true, true])
    );
}

#[test]
fn canvas_font_validation_and_measured_size_are_separate_results() {
    let actual = observe(
        r#"
const ctx = document.createElement('canvas').getContext('2d');
ctx.font = '12px sans-serif';
const small = ctx.measureText('한').width;
ctx.font = '24px sans-serif';
const large = ctx.measureText('한').width;
ctx.font = '10.px sans';
return [small, large, ctx.font, ctx.measureText('한').width];
"#,
    );
    assert_eq!(actual, json!([12, 24, "24px sans-serif", 24]));
}
