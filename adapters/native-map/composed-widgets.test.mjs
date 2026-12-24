import assert from "node:assert/strict";
import test from "node:test";
import { composedArguments } from "./composed-widgets.mjs";

const composed = (type, given) => composedArguments({ platform: "flutter", type, arguments: given });

test("a row takes its switch at the end, or at the start when the application says so", () => {
  const given = { title: "Wi-Fi", value: true, onChanged: null, secondary: "icon" };
  // A list tile gives its switch the small tap target.
  const own = { type: "material.Switch", arguments: { value: true, onChanged: null, materialTapTargetSize: "MaterialTapTargetSize.shrinkWrap" } };
  assert.deepEqual(composed("material.SwitchListTile", given), { title: "Wi-Fi", onChanged: null, trailing: own, leading: "icon" });
  const turned = composed("material.SwitchListTile", { ...given, controlAffinity: "ListTileControlAffinity.leading" });
  assert.deepEqual(turned, { title: "Wi-Fi", onChanged: null, trailing: "icon", leading: own });
});

test("a form row gives its field everything that it does not keep", () => {
  assert.deepEqual(composed("cupertino.CupertinoTextFormFieldRow", { prefix: "Name", placeholder: "Ada" }), {
    prefix: "Name",
    child: { type: "cupertino.CupertinoTextField.borderless", arguments: { placeholder: "Ada" } },
  });
});

test("the arguments of any other widget stay as they are", () => {
  const given = { value: true };
  assert.equal(composed("material.Switch", given), given);
});
