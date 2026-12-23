import assert from "node:assert/strict";
import { test } from "node:test";
import { androidLayout } from "./android.mjs";

const NAMES = 'xmlns:android="http://schemas.android.com/apk/res/android"';
/// The last value of each property that a layout gives its one view.
function style(attributes, tag = "View") {
  const xml = `<FrameLayout ${NAMES}><${tag} ${attributes}/></FrameLayout>`;
  const [, view] = androidLayout("a.xml", xml);
  return Object.fromEntries(view.style.map(({ property, value }) => [property, value.value]));
}
const under = (attributes, tag) => {
  const { elevationAmbientColor: ambient, elevationSpotColor: spot, elevationUnderBox: box } = style(
    `android:elevation="4dp" ${attributes}`,
    tag,
  );
  return { ambient, spot, box };
};
const UNTOUCHED = { ambient: undefined, spot: undefined, box: undefined };
const NONE = { ambient: "#00000000", spot: "#00000000", box: undefined };

test("the shadow of a raised view is as strong as its outline is opaque", () => {
  assert.deepEqual(under('android:background="#80ff0000"'), { ambient: "#00000080", spot: "#00000080", box: "whole" });
  assert.deepEqual(under('android:background="#ff0000"'), UNTOUCHED);
  assert.deepEqual(under('android:background="@null"'), NONE);
  const colored = under('android:background="#80ff0000" android:outlineSpotShadowColor="#80112233"');
  assert.deepEqual(colored, { ambient: "#00000080", spot: "#11223340", box: "whole" });
});

test("a raised view without a background has no outline, unless the layout asks for one", () => {
  assert.deepEqual(under(""), NONE);
  assert.deepEqual(under('android:outlineProvider="bounds"'), { ...UNTOUCHED, box: "band" });
  assert.deepEqual(under('android:background="#ff0000" android:outlineProvider="none"'), NONE);
  // What the layout does not tell stays as it is: a drawable, a style and a class of an application.
  assert.deepEqual(under('android:background="@drawable/card"'), UNTOUCHED);
  assert.deepEqual(under('style="@style/Card"'), UNTOUCHED);
  assert.deepEqual(under("", "com.example.Card"), UNTOUCHED);
});

test("a faded view shows its shadow through itself", () => {
  const faded = (attributes, inside = "", tag = "View") => {
    const raised = `<${tag} android:elevation="4dp" android:alpha="0.5" ${attributes}>${inside}</${tag}>`;
    const [, view] = androidLayout("a.xml", `<FrameLayout ${NAMES}>${raised}</FrameLayout>`);
    const own = Object.fromEntries(view.style.map(({ property, value }) => [property, value.value]));
    return [own.opacity, own.elevationSpotColor, own.elevationUnderBox, own.opacityCompositing];
  };
  assert.deepEqual(faded('android:background="#ff0000"'), [0.5, undefined, "whole", "per-draw"]);
  assert.deepEqual(faded('android:background="#80ff0000"'), [0.5, "#00000080", "whole", "per-draw"]);
  assert.deepEqual(faded('android:outlineProvider="bounds"'), [0.5, undefined, "whole", "per-draw"]);
  assert.deepEqual(faded(""), [0.5, "#00000000", undefined, undefined]);
  // What stands on the background fades with it as one picture, but not the shadow.
  const [red, group] = ['android:background="#ff0000"', [0.5, undefined, "whole", "shadow-apart"]];
  assert.deepEqual(faded(red, "<View/>", "FrameLayout"), group);
  assert.deepEqual(faded(`${red} android:text="a"`, "", "TextView"), group);
});

test("a text view of any class rounds the advances of its glyphs", () => {
  const view = "androidx.appcompat.widget.AppCompatTextView";
  assert.equal(style('android:text="a"', view).glyphAdvanceRounding, "device-pixel");
  assert.equal(style('android:hint="a"', view).glyphAdvanceRounding, "device-pixel");
  assert.equal(style('android:text="a"', view).letterSpacingEdges, "trim");
  assert.equal(style("").glyphAdvanceRounding, undefined);
});
