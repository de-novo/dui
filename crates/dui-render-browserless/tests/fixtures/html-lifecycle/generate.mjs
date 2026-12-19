import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';

const root = path.dirname(new URL(import.meta.url).pathname);

const harness = `<script>
(() => {
  const events = [];
  const record = (type, source, extra = {}) => {
    events.push({ type, source, readyState: document.readyState, ...extra });
  };
  window.__lifecycleEvents = events;
  window.__recordLifecycle = record;
  record('script', 'harness');
  for (const type of ['readystatechange', 'DOMContentLoaded']) {
    document.addEventListener(type, () => record(type, 'document'));
  }
  for (const type of ['load', 'pageshow']) {
    window.addEventListener(type, (event) => {
      record(type, 'window', type === 'pageshow' ? { persisted: event.persisted } : {});
      if (type === 'pageshow') {
        document.getElementById('out').textContent = JSON.stringify(events);
      }
    });
  }
})();
</script>`;

function page(head, body = '') {
  return `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>lifecycle fixture</title>${harness}${head}</head><body><main id="target">lifecycle fixture</main><pre id="out"></pre>${body}</body></html>\n`;
}

function write(dir, files) {
  const target = path.join(root, dir);
  mkdirSync(target, { recursive: true });
  for (const [name, contents] of Object.entries(files)) {
    writeFileSync(path.join(target, name), contents);
  }
}

write('inline-module-load', {
  'index.html': page(`<script type="module">
const record = window.__recordLifecycle;
record('script', 'inline-module');
window.addEventListener('load', () => {
  record('load-listener', 'inline-module');
  document.getElementById('target').setAttribute('data-inline-module-load', 'yes');
});
</script>`),
});

write('external-module-domcontentloaded', {
  'index.html': page('<script type="module" src="./module.js"></script>'),
  'module.js': `const record = window.__recordLifecycle;
record('script', 'external-module');
document.addEventListener('DOMContentLoaded', () => {
  record('domcontentloaded-listener', 'external-module');
  document.getElementById('target').setAttribute('data-external-module-domcontentloaded', 'yes');
});
`,
});

write('mixed-defer-module-order', {
  'index.html': page(`<script defer src="./first-defer.js"></script>
<script type="module" src="./second-module.js"></script>
<script type="module">window.__recordLifecycle('script', 'inline-module-middle');</script>
<script defer src="./third-defer.js"></script>
<script type="module" src="./fourth-module.js"></script>
<script src="./sync.js"></script>
<script>window.__recordLifecycle('script', 'sync-inline');</script>`),
  'first-defer.js': `window.__recordLifecycle('script', 'first-defer');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'first-defer'));
`,
  'second-module.js': `window.__recordLifecycle('script', 'second-module');
`,
  'third-defer.js': `window.__recordLifecycle('script', 'third-defer');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'third-defer'));
`,
  'fourth-module.js': `window.__recordLifecycle('script', 'fourth-module');
`,
  'sync.js': `window.__recordLifecycle('script', 'sync-external');
document.currentScript.addEventListener('load', () => window.__recordLifecycle('script-load', 'sync-external'));
`,
});

write('async-module', {
  'index.html': page('<script async type="module" src="./async.js"></script>'),
  'async.js': `window.__recordLifecycle('script', 'async-module');
document.getElementById('target').setAttribute('data-async-module', 'yes');
`,
});

write('ready-states', {
  'index.html': page(`<script defer src="./defer-first.js"></script>
<script type="module">window.__recordLifecycle('script', 'inline-module');</script>
<script type="module" src="./module-external.js"></script>
<script defer src="./defer-last.js"></script>
<script src="./sync-external.js"></script>
<script>window.__recordLifecycle('script', 'sync-inline');</script>`),
  'sync-external.js': `window.__recordLifecycle('script', 'sync-external');
`,
  'defer-first.js': `window.__recordLifecycle('script', 'defer-first');
`,
  'module-external.js': `window.__recordLifecycle('script', 'module-external');
`,
  'defer-last.js': `window.__recordLifecycle('script', 'defer-last');
`,
});
