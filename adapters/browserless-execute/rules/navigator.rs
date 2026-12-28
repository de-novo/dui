//! Generate the fixed facts once, alongside the worker module. The host
//! supplies the selected language, online override and fixed processor count.
//! https://html.spec.whatwg.org/multipage/system-state.html#navigatorid
use serde_json::{Value, json};

pub fn profile() -> Value {
    // Keep the Window's compatibility mode without including the machine
    // name, operating system, Node version or an installed browser version.
    let version = "5.0 (dui) AppleWebKit/537.36 (KHTML, like Gecko)";
    // The current job has no cross-origin isolated capability. A trustworthy
    // URL alone says nothing about the opener, embedder or permissions policy.
    json!({
        "identity": {
            "appCodeName": "Mozilla",
            "appName": "Netscape",
            "appVersion": version,
            "platform": "",
            "product": "Gecko",
            "userAgent": format!("Mozilla/{version}"),
        },
        "onLine": true,
        "crossOriginIsolated": false,
        "unexposedGlobals": ["SharedArrayBuffer"],
    })
}
