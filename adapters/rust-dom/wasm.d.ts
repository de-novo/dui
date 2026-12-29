/** The document in Rust, which the build of the worker compiles and embeds. */
declare module "dui-dom.wasm" {
  const bytes: Uint8Array<ArrayBuffer>;
  export default bytes;
}
