import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import test from 'node:test';
import { runWorker } from './test-support/run-worker.mjs';

const notAFont = Buffer.from('<!doctype html><title>Not found</title>');
const sha256 = createHash('sha256').update(notAFont).digest('hex');
const remoteUrl = 'https://fonts.example/missing.woff2';

function fontRequests(url, options) {
  const { network } = runWorker(`<!doctype html><html><body><script>
    new FontFace('Missing', 'url(${url}) format("woff2")').load().catch(() => {});
  </script></body></html>`, options);
  const ofFonts = (entries) => entries.filter(({ type }) => type === 'font');
  return { answered: ofFonts(network.answered), failed: ofFonts(network.failed) };
}

test('a served file that is no font is recorded as refused', () => {
  const { answered, failed } = fontRequests('/missing.woff2', { files: { 'missing.woff2': notAFont } });
  assert.deepEqual(answered, []);
  assert.equal(failed.length, 1);
  assert.equal(failed[0].source, 'local-file');
  assert.equal(failed[0].sha256, sha256);
  assert.match(failed[0].reason, /\S/);
});

test('a recorded response that is no font is recorded as refused', () => {
  const { answered, failed } = fontRequests(remoteUrl, { state: { environment: { remoteFontResources: { [remoteUrl]: {
    status: 'fetched', requestOrigin: 'https://dui.local', accessControlAllowOrigin: '*',
    bodyBase64: notAFont.toString('base64'), sha256, finalUrl: remoteUrl,
  } } } } });
  assert.deepEqual(answered, []);
  assert.equal(failed.length, 1);
  assert.equal(failed[0].source, 'remote-resource');
  assert.equal(failed[0].sha256, sha256);
  assert.equal(failed[0].finalUrl, remoteUrl);
  assert.match(failed[0].reason, /\S/);
});
