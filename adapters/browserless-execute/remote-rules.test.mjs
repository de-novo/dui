import test from 'node:test';
import assert from 'node:assert/strict';
import {
  corsAllowsOrigin,
  corsDecision,
  imageContentTypeAccepted,
  imageResponseDecision,
} from './remote-rules.mjs';

const origin = 'https://app.example';
const entry = (accessControlAllowOrigin, contentType = 'application/json') => ({
  status: 'fetched',
  accessControlAllowOrigin,
  contentType,
  bodyBase64: Buffer.from('{}').toString('base64'),
});

test('CORS accepts star or the exact executed document origin only', () => {
  assert.equal(corsAllowsOrigin('*', origin), true);
  assert.equal(corsAllowsOrigin(origin, origin), true);
  assert.equal(corsAllowsOrigin('https://other.example', origin), false);
  assert.equal(corsAllowsOrigin(undefined, origin), false);
  assert.equal(corsAllowsOrigin('*', origin, 'include'), false);
});

test('a failed fetch or XHR CORS check is a refusal', () => {
  for (const initiator of ['fetch', 'XMLHttpRequest']) {
    const decision = corsDecision(entry(undefined), 'https://cdn.example/data.json', {
      initiator,
      mode: 'cors',
      credentialsMode: 'same-origin',
      origin,
    });
    assert.equal(decision.outcome, 'refused');
    assert.match(decision.reason, /failed the CORS check/);
  }
});

test('no-cors script reads produce an opaque response', () => {
  const decision = corsDecision(entry(undefined), 'https://cdn.example/pixel', {
    initiator: 'fetch',
    mode: 'no-cors',
    credentialsMode: 'same-origin',
    origin,
  });
  assert.deepEqual(decision, { outcome: 'opaque' });
});

test('same-origin mode refuses a cross-origin read before any response is applied', () => {
  const decision = corsDecision(entry('*'), 'https://cdn.example/data.json', {
    initiator: 'fetch',
    mode: 'same-origin',
    credentialsMode: 'same-origin',
    origin,
  });
  assert.equal(decision.outcome, 'refused');
  assert.match(decision.reason, /same-origin/);
});

test('element images accept only image content types', () => {
  assert.equal(imageContentTypeAccepted('image/png'), true);
  assert.equal(imageContentTypeAccepted('image/svg+xml; charset=utf-8'), true);
  assert.equal(imageContentTypeAccepted('text/plain'), false);
  for (const type of ['text/html', undefined]) {
    const decision = imageResponseDecision(
      { status: 'fetched', contentType: type, bodyBase64: Buffer.from('x').toString('base64') },
      'https://cdn.example/image',
      { initiator: 'img', origin },
    );
    assert.equal(decision.outcome, 'refused');
    assert.match(decision.reason, /not an image type/);
  }
});

test('an element image in cors mode refuses a failed CORS check', () => {
  const decision = imageResponseDecision(
    { status: 'fetched', contentType: 'image/png', bodyBase64: Buffer.from('x').toString('base64') },
    'https://cdn.example/image.png',
    { initiator: 'img', mode: 'cors', credentialsMode: 'same-origin', origin },
  );
  assert.equal(decision.outcome, 'refused');
  assert.match(decision.reason, /failed the CORS check/);
});

test('unavailable input stays pending rather than becoming a browser refusal', () => {
  const decision = imageResponseDecision(
    { status: 'unavailable', reason: 'offline: the remote resource cache has no copy' },
    'https://cdn.example/image.png',
    { initiator: 'img', origin },
  );
  assert.equal(decision.outcome, 'unavailable');
  assert.match(decision.reason, /offline: the remote resource cache has no copy/);
});
