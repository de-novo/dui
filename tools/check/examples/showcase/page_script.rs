//! Give a Chrome page the clock, randomness, language and time zone of the browserless executor.
use crate::{Result, chrome::Page};
use serde_json::{Value, json};

#[path = "../../../../adapters/browserless-execute/input-rules/lib.rs"]
pub mod inputs;
#[path = "../../../../adapters/browserless-execute/seeded_words.rs"]
mod seeded_words;

const RULES: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../adapters/browserless-execute/input-rules/compiled.json"
));

/// Chrome runs only JavaScript and WebAssembly in a page. This binding replaces the page's
/// objects. The executor's own compiled input rules calculate every value.
const PAGE: &str = r#"(given) => {
'use strict';
const { wasm, now, seed, locale, processors } = given;
const code = Uint8Array.from(atob(wasm), (letter) => letter.charCodeAt(0));
const rules = new WebAssembly.Instance(new WebAssembly.Module(code)).exports;
// Some members exist only on the interface, others only on the object.
const redefine = (name, instance, members) => {
  for (const target of [globalThis[name]?.prototype, instance]) {
    if (!target) continue;
    for (const [member, descriptor] of Object.entries(members)) {
      try {
        Object.defineProperty(target, member, { ...descriptor, configurable: true });
      } catch {}
    }
  }
};

const NativeDate = Date;
const clock = new Proxy(NativeDate, {
  construct: (target, args, as) =>
    Reflect.construct(target, args.length === 0 ? [now] : args, as === clock ? target : as),
  apply: () => new NativeDate(now).toString(),
});
const dateNow = { now: () => now }.now;
Object.defineProperty(NativeDate, 'now', { value: dateNow, configurable: true, writable: true });
NativeDate.prototype.constructor = clock;
Object.defineProperty(globalThis, 'Date', { value: clock, configurable: true, writable: true });
if (globalThis.performance) {
  redefine('Performance', performance, {
    now: { value: { now: () => 0 }.now, writable: true },
    timeOrigin: { get: () => now },
  });
}

let cursor = seed;
const word = () => {
  cursor = rules.dui_advance(cursor);
  return rules.dui_word(cursor) >>> 0;
};
const random = { random: () => rules.dui_fraction(word()) }.random;
Object.defineProperty(Math, 'random', { value: random, configurable: true, writable: true });
const integers = /^\[object (?:(?:Ui|I)nt(?:8|16|32)|Uint8Clamped|Big(?:Ui|I)nt64)Array\]$/;
const refuse = (reason, name) => {
  const message = `Failed to execute 'getRandomValues' on 'Crypto': ${reason}`;
  throw name ? new DOMException(message, name) : new TypeError(message);
};
redefine('Crypto', globalThis.crypto, {
  getRandomValues: {
    writable: true,
    value: function getRandomValues(view) {
      if (!ArrayBuffer.isView(view)) refuse("parameter 1 is not of type 'ArrayBufferView'.");
      if (!integers.test(Object.prototype.toString.call(view)))
        refuse('The provided ArrayBufferView is not an integer array type.', 'TypeMismatchError');
      if (rules.dui_quota_exceeded(view.byteLength))
        refuse(`The ArrayBufferView's byte length (${view.byteLength}) exceeds the number of bytes of entropy available via this API (65536).`, 'QuotaExceededError');
      const bytes = new Uint8Array(view.buffer, view.byteOffset, view.byteLength);
      let value = 0;
      for (let index = 0; index < bytes.length; index += 1) {
        value = index % 4 === 0 ? word() : value >>> 8;
        bytes[index] = value;
      }
      return view;
    },
  },
  randomUUID: {
    writable: true,
    value: function randomUUID() {
      const address = rules.dui_uuid(word(), word(), word(), word());
      return String.fromCharCode(...new Uint8Array(rules.memory.buffer, address, 36));
    },
  },
});

if (globalThis.navigator) {
  const languages = Object.freeze([locale]);
  redefine('Navigator', navigator, {
    language: { get: () => locale },
    languages: { get: () => languages },
    hardwareConcurrency: { get: () => processors },
  });
}
}"#;

/// The page script for recorded inputs.
fn script(record: &Value) -> Result<String> {
    let compiled: Value = serde_json::from_str(RULES)?;
    let given = json!({
        "wasm": compiled["wasm"].as_str().ok_or("missing input rules")?,
        "now": record["fixedNow"].as_i64().ok_or("invalid fixedNow")?,
        "seed": record["seed"].as_u64().ok_or("invalid seed")?,
        "locale": record["locale"].as_str().ok_or("invalid locale")?,
        "processors": inputs::dui_processors(),
    });
    Ok(format!("({PAGE})({given});"))
}

/// Apply recorded inputs to a page before its navigation.
pub fn apply(page: &mut Page, record: &Value) -> Result {
    let source = script(record)?;
    for (method, params) in [
        ("Network.enable", json!({})),
        (
            "Network.setExtraHTTPHeaders",
            json!({"headers":{"Accept-Language":record["acceptLanguage"]}}),
        ),
        (
            "Emulation.setLocaleOverride",
            json!({"locale":record["locale"]}),
        ),
        (
            "Emulation.setTimezoneOverride",
            json!({"timezoneId":record["timezone"]}),
        ),
        (
            "Page.addScriptToEvaluateOnNewDocument",
            json!({"source":source}),
        ),
    ] {
        page.call(method, params)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_needs_valid_inputs() {
        let record = json!({"fixedNow":5,"seed":7,"locale":"a\"b"});
        let text = script(&record).expect("script");
        assert!(text.contains(r#""locale":"a\"b""#) && text.contains(r#""now":5"#));
        for (key, value) in [
            ("fixedNow", json!(1.5)),
            ("seed", json!(-1)),
            ("locale", json!(null)),
        ] {
            let mut record = record.clone();
            record[key] = value;
            assert!(script(&record).is_err(), "{key}");
        }
    }
}
