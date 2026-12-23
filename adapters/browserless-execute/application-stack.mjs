// Error stacks as evidence about the application: its own frames, without the runtime's.
// Those hold a temporary path, and an excerpt of the bundle is one line of 65 KB.

// The bundle and, unbundled, the sources of the worker lie next to this module. `build.rs`
// names the bundle `dui-runtime` in stacks, so that an application never sees a random path.
const runtimeFolder = new URL('.', import.meta.url).href;
const inRuntime = (location) =>
  location.startsWith(runtimeFolder) || location.startsWith('node:') || location === 'dui-runtime';

// Node puts the source line that threw before the stack: its place, the line, a marker, a blank.
// The marker is cut off after 1,023 columns, so it can be blank too.
function withoutRuntimeExcerpt(lines) {
  const place = /^(\S.*):\d+$/.exec(lines[0])?.[1];
  if (place === undefined || !inRuntime(place) || !/^\s*\^*$/.test(lines[2] ?? '')) return lines;
  return lines.slice(lines[3] === '' ? 4 : 3);
}

export function applicationStack(stack) {
  const lines = withoutRuntimeExcerpt(stack.split('\n'));
  const kept = [];
  // A native frame has no place. It belongs to whoever called it, the frame below.
  let calledByApplication = false;
  for (const line of lines.reverse()) {
    if (/^ {4}at /.test(line)) {
      const place = /(?:\(|at (?:async )?)([^()]*):\d+:\d+\)?$/.exec(line)?.[1];
      if (place !== undefined) calledByApplication = !inRuntime(place);
      else if (line.includes('eval at ')) calledByApplication = true;
      if (!calledByApplication) continue;
    }
    kept.push(line);
  }
  return kept.reverse().join('\n');
}
