// The clock and the randomness an application can read are fixed (AGENTS.md, product constraint 9).
import assert from 'node:assert/strict';
import test from 'node:test';
import { defaultNow } from './clock.mjs';
import { evaluateInDocument, runWorker } from './test-support/run-worker.mjs';

test('the time origin is the fixed instant that Date.now() starts from', () => {
  assert.deepEqual(evaluateInDocument('return [performance.timeOrigin, Date.now()];'), [defaultNow, defaultNow]);
});

test('every way to read the clock gives the fixed instant', () => {
  const values = evaluateInDocument(`
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const date = new Intl.DateTimeFormat('en-US', { dateStyle: 'short', timeStyle: 'medium', timeZone: 'UTC' });
    return {
      prototype: (Object.getPrototypeOf(Date).now ?? Date.now)(),
      clone: structuredClone(new Date(0)).constructor.now(),
      frame: [frame.Date.now(), new frame.Date().getTime(), frame.performance.timeOrigin, frame.performance.now()],
      event: [new Event('x').timeStamp, document.createEvent('Event').timeStamp],
      file: new File([], 'x').lastModified,
      lastModified: document.lastModified,
      performance: performance.toJSON().timeOrigin,
      format: [date.format(), date.formatToParts().map((part) => part.value).join(''), date.format(0)]
        .map((text) => text.replace(/\\s/g, ' ')),
      frameFormat: new frame.Intl.DateTimeFormat('en-US', { timeZone: 'UTC' }).format(),
    };`);
  assert.deepEqual(values, {
    prototype: defaultNow,
    clone: defaultNow,
    frame: [defaultNow, defaultNow, defaultNow, 0],
    event: [0, 0],
    file: defaultNow,
    lastModified: '01/01/2025 00:00:00',
    performance: defaultNow,
    format: ['1/1/25, 12:00:00 AM', '1/1/25, 12:00:00 AM', '1/1/70, 12:00:00 AM'],
    frameFormat: '1/1/2025',
  });
});

test('a frame runs on the virtual clock of the document, with the same names', () => {
  const values = evaluateInDocument(`
    const element = document.body.appendChild(document.createElement('iframe'));
    const frame = element.contentWindow;
    const order = [];
    const after = (view, name, ms) => new Promise((resolve) => {
      view.setTimeout((given) => resolve(order.push(given + '@' + performance.now())), ms, name);
    });
    frame.clearTimeout(frame.setTimeout(() => order.push('cancelled'), 1));
    const interval = frame.setInterval(() => { order.push('interval'); frame.clearInterval(interval); }, 5);
    await Promise.all([after(window, 'late', 3_600_000), after(frame, 'early', 60_000), new Promise((resolve) => {
      frame.requestAnimationFrame((time) => resolve(order.push('frame@' + time)));
    })]);
    const later = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const gone = [];
    later.setTimeout(() => gone.push('timer of a removed frame'), 1);
    const start = later.performance.now();
    later.frameElement.remove();
    await after(window, 'end', 10);
    const names = (view) => [view.Event.name, view.AbortSignal.name, view.setTimeout.name, view.EventTarget.prototype.addEventListener.name,
      new view.URL('https://dui.local/').constructor.name];
    return { order, gone, start, frame: names(frame), same: String(names(frame)) === String(names(window)) };`);
  assert.deepEqual(values, {
    order: ['interval', 'frame@16', 'early@60000', 'late@3600000', 'end@3600010'],
    gone: [],
    start: 0,
    frame: ['Event', 'AbortSignal', 'setTimeout', 'addEventListener', 'URL'],
    same: true,
  });
});

test('timers and frames call back with their window as `this`', () => {
  assert.deepEqual(evaluateInDocument(`
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const receiver = (schedule) => new Promise((resolve) => schedule(function () { resolve(this); }));
    return [
      await receiver((callback) => setTimeout(callback)) === window,
      await receiver((callback) => requestAnimationFrame(callback)) === window,
      await receiver((callback) => frame.setTimeout(callback)) === frame,
    ];`), [true, true, true]);
});

test('the focus leaves a disabled element at the next frame', () => {
  assert.deepEqual(evaluateInDocument(`
    const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
    const focused = [];
    for (const view of [window, document.body.appendChild(document.createElement('iframe')).contentWindow]) {
      const input = view.document.body.appendChild(view.document.createElement('input'));
      input.focus();
      input.disabled = true;
      await wait(1);
      focused.push(view.document.activeElement.localName);
      await wait(20);
      focused.push(view.document.activeElement.localName);
    }
    return focused;`), ['input', 'body', 'input', 'body']);
});

test('an event is stamped with the time since the time origin of its window', () => {
  assert.deepEqual(evaluateInDocument(`
    const early = document.body.appendChild(document.createElement('iframe')).contentWindow;
    await new Promise((resolve) => setTimeout(resolve, 250));
    const late = document.body.appendChild(document.createElement('iframe')).contentWindow;
    const fired = await new Promise((resolve) => {
      document.addEventListener('click', resolve, { once: true });
      setTimeout(() => document.body.click(), 50);
    });
    return [fired.timeStamp, performance.now(), new early.Event('x').timeStamp,
      new late.Event('x').timeStamp, late.performance.now(), fired.timeStamp];`), [300, 300, 300, 50, 50, 300]);
});

test('Temporal.Now gives the fixed instant where the engine has it', () => {
  const values = evaluateInDocument(`
    if (typeof Temporal === 'undefined') return null;
    const { Now } = Temporal;
    return [Now.instant(), Now.zonedDateTimeISO('Asia/Seoul'), Now.plainDateTimeISO(), Now.plainDateISO(), Now.plainTimeISO()].map(String);`);
  if (values) {
    assert.deepEqual(values, [
      '2025-01-01T00:00:00Z', '2025-01-01T09:00:00+09:00[Asia/Seoul]', '2025-01-01T00:00:00', '2025-01-01', '00:00:00',
    ]);
  }
});

test('a replaced Date keeps the behavior of the native one', () => {
  assert.deepEqual(evaluateInDocument(`
    class Later extends Date { hour() { return this.getUTCHours(); } }
    const later = new Later(3600000);
    return [new Date() instanceof Date, new Date(0).constructor === Date, Date.name, Date.length, later.hour(),
      later instanceof Later, new Later().getTime() === Date.now(), Date(0) === new Date().toString(),
      Object.prototype.toString.call(new Date()), Date.UTC(1970, 0, 1), Date.parse('1970-01-01T00:00:00Z')];`),
  [true, true, 'Date', 7, 1, true, true, true, '[object Date]', 0, 0]);
});

test('the machine that runs the document is not visible', () => {
  assert.deepEqual(evaluateInDocument(`
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    return [navigator.hardwareConcurrency, frame.navigator.hardwareConcurrency, Object.keys(navigator)];`), [8, 8, []]);
});

test('every random source gives the same values on each run', () => {
  const draw = () => evaluateInDocument(`
    const frame = document.body.appendChild(document.createElement('iframe')).contentWindow;
    return {
      math: [Math.random(), Object.getPrototypeOf(Math).random?.(), frame.Math.random()],
      frame: [frame.crypto.randomUUID(), [...frame.crypto.getRandomValues(new frame.Uint8Array(4))]],
    };`);
  const first = draw();
  assert.deepEqual(draw(), first);
  assert.notEqual(first.math[0], first.math[2]);
});

test('the document waits for the crypto it started, in call order', () => {
  const values = evaluateInDocument(`
    const order = [];
    const { subtle } = crypto;
    const digest = (name, size) => subtle.digest('SHA-512', new Uint8Array(size)).then((hash) => {
      order.push(name + '@' + performance.now());
      return hash.byteLength;
    });
    const raw = async (algorithm, usage) => Array.from(new Uint8Array(
      await subtle.exportKey('raw', await subtle.generateKey(algorithm, true, [usage])))).length;
    const sizes = await Promise.all([digest('slow', 3e7), digest('fast', 1)]);
    const failure = await subtle.importKey('raw', new Uint8Array(3), 'AES-GCM', true, ['encrypt']).catch((error) => error.name);
    const keys = [await raw({ name: 'AES-GCM', length: 256 }, 'encrypt'), await raw({ name: 'HMAC', hash: 'SHA-256' }, 'sign')];
    return { order, sizes, failure, keys };`);
  assert.deepEqual(values, { order: ['slow@0', 'fast@0'], sizes: [64, 64], failure: 'DataError', keys: [32, 64] });
});

test('a failed crypto operation nobody handles is reported once', () => {
  const report = runWorker("<!doctype html><body><script>crypto.subtle.importKey('raw', new Uint8Array(3), 'AES-GCM', true, ['encrypt']);</script></body>");
  assert.deepEqual(report.uncaughtErrors.map(({ type, name }) => [type, name]), [['unhandledRejection', 'DataError']]);
});
