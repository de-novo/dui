// A Swift key path into an entry of an application's data: `\Entry.name.first` and `name.first`
// are one path.
const own = (object, key) => (object && Object.hasOwn(object, key) ? object[key] : undefined);

/** The names of a path without the type it starts at, or `undefined` for what is no path. */
export const pathOf = (value) => (typeof value === "string" ? value.replace(/^\\\w*\./, "") : undefined);

/** The value that `path` leads to in `entry`. */
export const valueAt = (entry, path) => path?.split(".").reduce((inner, name) => own(inner, name), entry);
