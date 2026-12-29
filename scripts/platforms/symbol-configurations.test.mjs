// The settings of a symbol configuration, joined and taken away again. What is left was read
// from UIKit on Mac Catalyst 26.5 by printing each configuration.
import assert from "node:assert/strict";
import { test } from "node:test";
import { convertElement } from "../../adapters/native-map/offline-styles.mts";

const from = { syntax: "inline", text: "symbol", location: { file: "test", line: 1, column: 1, start: 0, end: 6 } };
const NAME = "UIKit.UIImage.SymbolConfiguration";
const wrapped = (args) => Object.fromEntries(Object.entries(args).map(([name, value]) => [name, name === "pointSize" ? { value, unit: "dp" } : { value }]));
const call = (name, args = {}) => ({ api: `${NAME}.${name}`, args: wrapped(args) });

const convert = (value, environment = { contentSize: "large" }) => convertElement([{ platform: "iOS", path: "UIKit.UIImageView.preferredSymbolConfiguration", value, environment, from }]);
function drawn(value) {
  const { style, unresolvedStyle } = convert(value);
  assert.deepEqual(unresolvedStyle, []);
  const of = (name) => style.find(({ property }) => property === name)?.value.value;
  return [of("fontSize"), of("fontWeight")];
}

const headline = call("init(textStyle:)", { textStyle: "headline" });
const black = call("init(weight:)", { weight: "black" });
const point = call("init(pointSize:weight:)", { pointSize: 30, weight: "black" });
const applying = (self, otherConfiguration) => call("applying(_:)", { self, otherConfiguration });
const without = (self, what) => call(`configurationWithout${what}()`, { self });

test("a text style gives a symbol its size and weight", () => {
  assert.deepEqual(drawn(headline), [17, 600]);
  assert.deepEqual(drawn(call("init(textStyle:scale:)", { textStyle: "body", scale: "medium" })), [17, 400]);
  assert.match(convert(headline, {}).unresolvedStyle[0].reason, /contentSize/);
});

test("a weight of its own stays over a text style, and a size replaces the other one", () => {
  assert.deepEqual(drawn(applying(headline, black)), [17, 900]);
  assert.deepEqual(drawn(applying(black, headline)), [17, 900]);
  assert.deepEqual(drawn(applying(headline, point)), [30, 900]);
  assert.deepEqual(drawn(applying(point, headline)), [17, 900]);
});

test("each setting goes away by itself", () => {
  assert.deepEqual(drawn(without(headline, "TextStyle")), [17, undefined]);
  assert.deepEqual(drawn(without(headline, "Weight")), [17, 600]);
  assert.deepEqual(drawn(without(headline, "PointSizeAndWeight")), [17, 600]);
  assert.deepEqual(drawn(without(applying(headline, black), "Weight")), [17, 600]);
  assert.deepEqual(drawn(without(applying(headline, black), "TextStyle")), [17, 900]);
  assert.deepEqual(drawn(without(point, "Weight")), [30, undefined]);
  assert.deepEqual(drawn(without(point, "PointSizeAndWeight")), [undefined, undefined]);
  const large = call("init(pointSize:weight:scale:)", { pointSize: 30, weight: "black", scale: "large" });
  assert.equal(convert(large).unresolvedStyle.length, 1);
  assert.deepEqual(drawn(without(large, "Scale")), [30, 900]);
});
