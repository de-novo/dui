// The worker corrects the classes behind some objects of jsdom before the document opens. The DOM
// in Rust needs no such correction: these classes take them and nothing uses them.
export const implementation = class {} as any;
export default { implementation };
