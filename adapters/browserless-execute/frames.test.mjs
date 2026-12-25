import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluateInDocument, runWorker } from './test-support/run-worker.mjs';

const frames = `
  document.body.insertAdjacentHTML('beforeend', '<iframe></iframe>');
  const parsed = document.querySelector('iframe').contentWindow;
  const created = document.body.appendChild(document.createElement('iframe')).contentWindow;
  const nested = created.document.body.appendChild(created.document.createElement('iframe')).contentWindow;
  const all = [parsed, created, nested];`;

test('frames have the interfaces and functions this runtime adds', () => {
  assert.deepEqual(evaluateInDocument(`${frames}
    const application = window.applicationGlobal = class {};
    const names = ['IntersectionObserver', 'ResizeObserver', 'MessageChannel', 'ReadableStream', 'CompressionStream',
      'Request', 'Response', 'fetch', 'structuredClone', 'requestIdleCallback', 'scheduler', 'DOMMatrix', 'Path2D',
      'FontFace', 'indexedDB', 'EventSource', 'Worker'];
    return {
      missing: all.map((frame) => names.filter((name) => !(name in frame))),
      leaked: all.some((frame) => 'applicationGlobal' in frame),
      own: all.every((frame) => frame.HTMLElement !== HTMLElement && frame.document !== document),
      requests: all.every((frame) => frame.XMLHttpRequest.prototype instanceof XMLHttpRequest && frame.WebSocket === WebSocket),
      streams: await Promise.all(all.map((frame) => new Response(new frame.Blob(['a']).stream()).text())),
      enumerable: Object.keys(created).filter((name) => names.includes(name)),
      message: await new Promise((resolve) => {
        const { port1, port2 } = new created.MessageChannel();
        port1.onmessage = ({ data }) => resolve(data);
        port2.postMessage('received');
      }),
    };`), {
    missing: [[], [], []], leaked: false, own: true, requests: true, streams: ['a', 'a', 'a'], enumerable: [], message: 'received',
  });
});

test('the requests of a frame are resolved in the frame and recorded', () => {
  const files = { 'folder/page.html': '<!doctype html><body></body>', 'folder/data.json': '{"from":"folder"}' };
  const report = runWorker(`<!doctype html><body><iframe src="/folder/page.html"></iframe><script>
    addEventListener('load', async () => {
      const frame = document.querySelector('iframe').contentWindow;
      const answer = await frame.fetch('data.json');
      const request = new frame.XMLHttpRequest();
      request.open('GET', 'data.json');
      request.send();
      await new Promise((resolve) => { request.onload = resolve; });
      document.body.dataset.result = [frame.location.pathname, await answer.text(), request.responseText].join(' ');
    });
  </script></body>`, { files });
  assert.match(report.html, /data-result="\/folder\/page\.html (\{&quot;from&quot;:&quot;folder&quot;\} ?){2}"/);
  assert.deepEqual(report.network.answered.filter(({ url }) => url.endsWith('.json')).map(({ type, url }) => [type, new URL(url).pathname]), [
    ['fetch', '/folder/data.json'], ['XMLHttpRequest', '/folder/data.json'],
  ]);
});

test('a page that shows itself ends', () => {
  const page = `<!doctype html><body><iframe src="/index.html"></iframe><script>
    addEventListener('load', () => {
      if (parent !== window) return;
      const pages = [];
      for (let view = window; view; view = view.frames[0]) pages.push(view.document.querySelectorAll('iframe').length);
      document.body.dataset.result = pages.join(' ');
    });
  </script></body>`;
  const report = runWorker(page, { files: { 'index.html': page } });
  // The document itself is `/`, so `/index.html` stands twice before a frame stays empty.
  assert.match(report.html, /data-result="1 1 1 0"/);
});

test('a message to a frame arrives on the virtual clock and tells its sender', () => {
  assert.deepEqual(evaluateInDocument(`${frames}
    const received = [];
    for (const frame of all) frame.addEventListener('message', (event) => received.push([
      event.data.text, event.origin === location.origin, event.source === window, event.ports.length, event.data === message, performance.now(),
    ]));
    const message = { text: 'hello' };
    const sent = performance.now();
    setTimeout(() => received.push('timer'), 0);
    for (const frame of all) frame.postMessage(message, '*');
    created.postMessage(message, 'https://another.example');
    created.postMessage(message, location.origin);
    await new Promise((resolve) => setTimeout(resolve, 5));
    return received.map((row) => Array.isArray(row) ? [...row.slice(0, 5), row[5] === sent] : row);
  `), ['timer', ...Array(4).fill(['hello', true, true, 0, false, true])]);
});

test('the elements of a frame have the text and the popovers of the document', () => {
  assert.deepEqual(evaluateInDocument(`${frames}
    return all.map((frame) => {
      const host = frame.document.createElement('p');
      host.innerText = 'one\\ntwo';
      const menu = frame.document.body.appendChild(frame.document.createElement('div'));
      menu.popover = 'manual';
      menu.showPopover();
      const shown = menu.matches(':popover-open');
      menu.hidePopover();
      return [host.innerHTML, host.innerText, host.firstChild.ownerDocument === frame.document, shown, menu.matches(':popover-open'),
        typeof host.animate, host.getAnimations().length, typeof host.scrollIntoView];
    });
  `), Array(3).fill(['one<br>two', 'onetwo', true, true, false, 'function', 0, 'function']));
});

test('a frame does not invent sizes and rendered text', () => {
  const report = runWorker(`<!doctype html><body><iframe></iframe><script>
    const { document: inner } = document.querySelector('iframe').contentWindow;
    inner.body.innerHTML = '<p>text</p>';
    const [paragraph, detached] = [inner.querySelector('p'), inner.createElement('p')];
    document.body.dataset.result = JSON.stringify([
      paragraph.innerText, String(paragraph.offsetWidth), String(paragraph.getBoundingClientRect().height),
      detached.offsetWidth, detached.getBoundingClientRect().height, detached.getClientRects().length,
    ]);
  </script></body>`);
  assert.deepEqual(JSON.parse(report.tree.children.find(({ tag }) => tag === 'body').attributes['data-result']), ['', 'NaN', 'NaN', 0, 0, 0]);
  assert.deepEqual(report.measurementReads.nonFiniteAnswers.apis, {
    'frame innerText': 1, 'frame offsetWidth': 1, 'frame getBoundingClientRect': 1,
  });
});

test('the size of a frame is that of its element, once it is measured', () => {
  const html = `<!doctype html><body><iframe></iframe><script>
    const frame = document.querySelector('iframe').contentWindow;
    const matches = (query) => frame.matchMedia(query).matches;
    document.body.dataset.result = JSON.stringify([
      String(frame.innerWidth), String(frame.innerHeight), frame.screen.width === screen.width,
      matches('(min-width: 300px) and (max-height: 150px)'), matches('(min-width: 301px)'),
      matches('(min-device-width: 301px)'), matches('(hover)'), matches('(prefers-color-scheme: dark)'),
    ]);
  </script></body>`;
  const read = ({ tree, measurementReads }) => [
    JSON.parse(tree.children.find(({ tag }) => tag === 'body').attributes['data-result']), measurementReads.nonFiniteAnswers.count > 0,
  ];
  assert.deepEqual(read(runWorker(html)), [['NaN', 'NaN', true, false, false, true, true, false], true]);
  const box = { x: 0, y: 0, width: 304, height: 154, clientWidth: 300, clientHeight: 150 };
  assert.deepEqual(read(runWorker(html, { boxes: { '/html[1]/body[1]/iframe[1]': box } })), [
    ['300', '150', true, true, false, true, true, false], false,
  ]);
});

const svg = (width, height) => `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}"></svg>`;

test('the images of a frame load, decode and tell their size', () => {
  const files = { 'one.svg': svg(30, 20) };
  assert.deepEqual(evaluateInDocument(`${frames}
    return Promise.all(all.map(async (frame) => {
      const image = new frame.Image();
      const loaded = new Promise((resolve) => { image.onload = (event) => resolve(event instanceof frame.Event); });
      image.src = '/one.svg';
      const before = image.complete;
      const decoded = await image.decode().then(() => 'decoded');
      const missing = await new frame.Image().decode().catch((error) => [error.name, error instanceof frame.DOMException]);
      return [before, decoded, await loaded, image.complete, image.naturalWidth, image.naturalHeight, new URL(image.currentSrc).pathname.endsWith('/one.svg'), missing];
    }));
  `, { files }), Array(3).fill([false, 'decoded', true, true, 30, 20, true, ['EncodingError', true]]));
});

test('the images of a page in a frame are requested from its address and are no images of the document', () => {
  const files = {
    'folder/page.html': '<!doctype html><body><img src="two.svg"><img src="two.svg" loading="lazy"><img srcset="two.svg 100w"></body>',
    'folder/two.svg': svg(7, 5),
  };
  const report = runWorker(`<!doctype html><body><iframe src="/folder/page.html"></iframe><script>
    addEventListener('load', () => setTimeout(() => {
      const { images } = document.querySelector('iframe').contentDocument;
      document.body.dataset.result = JSON.stringify([...images].map((image) => [image.complete, image.naturalWidth, image.naturalHeight]));
    }, 10));
  </script></body>`, { files });
  assert.deepEqual(JSON.parse(report.tree.children.find(({ tag }) => tag === 'body').attributes['data-result']), [
    [true, 7, 5], [false, 0, 0], [false, 0, 0],
  ]);
  assert.deepEqual(report.network.answered.filter(({ type }) => type === 'img').map(({ url }) => new URL(url).pathname.split('/').slice(-2).join('/')), ['folder/two.svg']);
  assert.deepEqual(report.images, []);
});
