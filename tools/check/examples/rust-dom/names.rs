//! The APIs that a page finds on jsdom, so that the document can refuse one that it lacks by name.
//! What jsdom lacks as well stays absent, and the worker reports it as it does today.
use crate::Result;
use std::process::Command;

pub const FILE: &str = "crates/dui-dom/src/names.txt";

/// Only the engine itself can say what it defines. One line for each interface, parents first:
/// `Interface:Parent` and its own members. `name/2` is a function of two arguments, `^name/2` one
/// of the interface object, `name` an accessor, `name=` one with a setter and `NAME:1` a number.
/// `Name=Interface` is a second constructor.
const SCRIPT: &str = r#"
const { JSDOM } = require("jsdom");
const vm = require("node:vm");
const page = new JSDOM("", { url: "https://dui.test/", pretendToBeVisual: true, runScripts: "outside-only" }).window;
const language = new Set(vm.runInNewContext("Object.getOwnPropertyNames(globalThis)"));
const members = (target, mark = "", skip = () => false) =>
  Object.getOwnPropertyNames(target).sort().flatMap((name) => {
    if (!/^[A-Za-z]/.test(name) || name === "constructor" || skip(name)) return [];
    const { value, get, set, writable } = Object.getOwnPropertyDescriptor(target, name);
    if (typeof value === "function") return [`${mark}${name}/${value.length}`];
    if (typeof value === "number" && !writable) return [`${mark}${name}:${value}`];
    return get || !mark ? [`${mark}${name}${set || writable ? "=" : ""}`] : [];
  });
const interfaces = new Map();
const others = [];
for (const name of Object.getOwnPropertyNames(page)) {
  const { value } = Object.getOwnPropertyDescriptor(page, name);
  if (language.has(name) || !/^[A-Z]/.test(name) || !value?.prototype) continue;
  if (interfaces.has(value) || ["Image", "Option", "Audio"].includes(name)) {
    others.push([name, interfaces.get(value.prototype.constructor)]);
  } else interfaces.set(value, name);
}
const written = new Set();
function write(value, name) {
  if (written.has(name)) return;
  written.add(name);
  const parent = interfaces.get(Object.getPrototypeOf(value));
  if (parent) write(Object.getPrototypeOf(value), parent);
  const own = members(value.prototype);
  // These belong to each object, not to the prototype.
  if (name === "Location") own.push(...members(page.location));
  if (name === "Document") own.push(...members(page.document));
  if (name === "Window") {
    // `webkitURL` is another name of a class that the worker's URL library defines.
    const known = (name) => language.has(name) || /^[A-Z]|^webkitURL$/.test(name);
    own.push(...members(page, "", known));
  }
  const skip = (name) => ["length", "name", "prototype"].includes(name) || name in value.prototype;
  own.push(...members(value, "^", skip));
  console.log(`${name}:${name === "Window" ? "EventTarget" : (parent ?? "")} ${own.join(" ")}`);
}
for (const [value, name] of interfaces) write(value, name);
for (const [name, value] of others) console.log(`${name}=${value}`);
const constants = members(page.NodeFilter, "^").filter((name) => name.includes(":"));
console.log(`NodeFilter: ${constants.join(" ")}`);
console.log(`CSS: ${members(page.CSS).join(" ")}`);
"#;

pub fn names() -> Result<String> {
    let ran = Command::new("node").args(["-e", SCRIPT]).output()?;
    if !ran.status.success() {
        return Err(String::from_utf8_lossy(&ran.stderr).into());
    }
    Ok(String::from_utf8(ran.stdout)?)
}
