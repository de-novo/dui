//! A minimal start export and the asset references of the pinned Trunk format.
pub const BRIDGE: &str = "// fixture";
pub const GLUE: &str = r#"import * as import1 from "./snippets/fixture/bridge.js"
function initSync(module) {
    const wasm = new WebAssembly.Instance(module).exports;
    wasm.__wbindgen_start();
    return wasm;
}
async function __wbg_init(module_or_path) {
    return initSync(await WebAssembly.compileStreaming(fetch(module_or_path.module_or_path)));
}
export { initSync, __wbg_init as default };"#;
pub const MODULE: &[u8] = b"\0asm\x01\0\0\0\x01\x04\x01\x60\0\0\x03\x02\x01\0\x07\x14\x01\x10__wbindgen_start\0\0\x0a\x04\x01\x02\0\x0b";
pub const LINKS: &str = concat!(
    r#"<link rel="modulepreload" href="./dui-render-gpui-web-a1.js" crossorigin="anonymous" integrity="sha384-xPGKPcRD1oFylj5OYCk5pEig+jLpKnDBvOj4fB12KOli1q9bmJDIvnPM5wdrdf6j">"#,
    r#"<link rel="modulepreload" href="./snippets/fixture/bridge.js" integrity="sha384-LJsWCLW1jmUvo8WKaP9Fzb02PHR7+np0gp4pAT3+9hQtzaLc6uOSlJcNP0twRu+T">"#,
    r#"<link rel="preload" href="./dui-render-gpui-web-b2_bg.wasm" crossorigin="anonymous" integrity="sha384-VgQr0sb0LFrIGgw7e9gMepc5IIYEHIV3KsdLuiqTG0gAH8hDxe19JgRpA2a/SYkH" as="fetch" type="application/wasm">"#,
);
