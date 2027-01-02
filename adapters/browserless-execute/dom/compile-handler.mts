import vm from "node:vm";

export function compileHandler(context: vm.Context, source: string, filename: string): unknown {
  // HTML handler scope includes the document and target element.
  return vm.runInContext(`(function(event){with(document){with(this){\n${source}\n}}})`, context, {
    filename,
  });
}
