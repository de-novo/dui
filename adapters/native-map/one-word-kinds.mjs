// Small conversions to one keyword.
const keyword = (value) => ({ kind: "keyword", value });

/** `then` when the value is set, `none` when it is null. */
export const presence = (value, unit, { then }) =>
  unit === undefined && value !== undefined ? keyword(value === null ? "none" : then) : undefined;

const NAME = /^[A-Za-z0-9_.-]{1,64}$/;

/** `glassEffectUnion(id:namespace:)`: "a view can contribute to a union with other views that
 * have the same shape, effect and `id`" inside one namespace. */
export function glassUnion({ id, namespace }) {
  const names = [namespace?.value, id?.value].filter((name) => name !== undefined && name !== null).map(String);
  return names.length && names.every((name) => NAME.test(name)) ? keyword('"' + names.join(" ") + '"') : undefined;
}
