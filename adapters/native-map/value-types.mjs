// What a resolved SDK value is. Kept apart so that every step of the converter can ask.

// The kind of value an object holds, such as `color` or `insets`, and why a value could
// not be resolved. Both travel with the object through bundles and arguments.
const types = new WeakMap();
const problems = new WeakMap();
export const typed = (type, value, unit) => {
  if (value !== null && typeof value === "object") types.set(value, type);
  return unit === undefined ? { value } : { value, unit };
};
export const problem = (reason) => {
  const value = Object.freeze({});
  problems.set(value, reason);
  return { value };
};
export const typeOf = (value) =>
  value !== null && typeof value === "object" ? types.get(value) : undefined;
export const problemOf = (value) =>
  value !== null && typeof value === "object" ? problems.get(value) : undefined;

