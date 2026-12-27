// Only the DOM registry knows which live wrappers implement File, including
// subclasses, form entries and objects from another realm.
// @ts-expect-error jsdom does not publish declarations for File handles.
import file from "jsdom/lib/generated/idl/File.js";
import { unspecifiedFilePath } from "../worker-rules.mts";

type Realm = Pick<typeof globalThis, "File" | "Function" | "TypeError">;

export function installFilePath(realm: Realm) {
  const Type = realm.TypeError;
  const descriptors = Object.getOwnPropertyDescriptors({
    get webkitRelativePath() {
      if (!file.is(this)) throw new Type("Illegal invocation");
      return unspecifiedFilePath;
    },
  });
  Object.setPrototypeOf(descriptors.webkitRelativePath.get!, realm.Function.prototype);
  Object.defineProperties(realm.File.prototype, descriptors);
}
