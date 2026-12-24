// A value of Flutter that is the same in every state of the widget, such as the background of a
// button style: `WidgetStatePropertyAll(Colors.red)`. The fact holds the value inside.
//
// https://api.flutter.dev/flutter/widgets/WidgetStatePropertyAll-class.html
const ALL = new Set(["WidgetStatePropertyAll", "MaterialStatePropertyAll", "WidgetStateProperty.all", "MaterialStateProperty.all"]);

export function inEveryState(fact) {
  const { type, arguments: { value } = {} } = fact.value ?? {};
  if (fact.platform !== "Flutter" || typeof type !== "string" || !ALL.has(type.replace(/^(widgets|material)\./, ""))) return fact;
  const isMeasured = value !== null && typeof value === "object" && Object.hasOwn(value, "value");
  return { ...fact, ...(isMeasured ? { value: value.value, unit: value.unit } : { value }) };
}
