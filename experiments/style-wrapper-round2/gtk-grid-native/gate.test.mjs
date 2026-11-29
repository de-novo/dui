import assert from 'node:assert/strict';
import test from 'node:test';
import { evaluatePinned, versionAtLeast } from './gate.mjs';

test('version compare', () => {
  assert.equal(versionAtLeast('4.24.1', '4.24.1'), true);
  assert.equal(versionAtLeast('4.14.5', '4.24.1'), false);
  assert.equal(versionAtLeast('2.80.0', '2.89.3'), false);
  assert.equal(versionAtLeast('2.90.0', '2.89.3'), true);
  assert.equal(versionAtLeast('1.58.1', '1.58'), true);
  assert.equal(versionAtLeast(null, '1.58'), false);
});

test('an older gtk and glib cannot build the pinned release', () => {
  const result = evaluatePinned({
    gtk4: '4.14.5',
    'glib-2.0': '2.80.0',
    pango: '1.52.1',
    cairo: '1.18.0',
    meson: '1.3.2',
    'gobject-introspection-1.0': '1.80.1',
    'wayland-protocols': '1.31',
    'gstreamer-1.0': '1.24.2',
  });
  assert.equal(result.matchesPinnedGtk, false);
  assert.equal(result.canBuildPinned, false);
  assert.ok(result.gaps.some((gap) => gap.name === 'glib-2.0' && gap.required === '2.89.3'));
});

test('matching dependencies can build the pinned release', () => {
  const result = evaluatePinned({
    gtk4: '4.24.1',
    'glib-2.0': '2.90.0',
    pango: '1.58.0',
    cairo: '1.18.2',
    meson: '1.8.0',
    'gobject-introspection-1.0': '1.84.0',
    'wayland-protocols': '1.48',
    'gstreamer-1.0': '1.28.0',
  });
  assert.equal(result.matchesPinnedGtk, true);
  assert.equal(result.canBuildPinned, true);
  assert.deepEqual(result.gaps, []);
});
