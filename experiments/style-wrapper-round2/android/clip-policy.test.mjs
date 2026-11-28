import assert from 'node:assert/strict';
import test from 'node:test';
import { clipChildrenFor, deriveChildClip, explainChildClip } from './clip-policy.mjs';

test('ordinary Box clips are source-derived and per parent', () => {
  assert.equal(deriveChildClip({ container: 'Box', modifiers: [] }), 'visible');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['offset', 'size', 'background'] }), 'visible');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['clipToBounds'] }), 'bounds');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['clip(CircleShape)'] }), 'unresolved');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['graphicsLayer(clip=true)'] }), 'unresolved');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: [], opaque: true }), 'unresolved');
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['clipToBounds'], opaque: true }), 'unresolved');
  assert.equal(deriveChildClip({ container: 'Column', modifiers: [] }), 'unresolved');
  assert.equal(deriveChildClip({ container: 'Box' }), 'unresolved');
  assert.equal(clipChildrenFor('visible'), false);
  assert.equal(clipChildrenFor('bounds'), true);
  assert.equal(clipChildrenFor('unresolved'), null);
});

test('an unproved modifier is opaque even when its name has no clip', () => {
  const unknown = explainChildClip({ container: 'Box', modifiers: ['decorate'] });
  assert.equal(unknown.childClip, 'unresolved');
  assert.equal(unknown.diagnostic, 'opaque modifier "decorate" is unresolved until its body is proved');
  assert.equal(unknown.signedOperation, null);

  const proved = explainChildClip({ container: 'Box', modifiers: ['decorate'] }, { proved: ['decorate'] });
  assert.equal(proved.childClip, 'visible');
  assert.equal(proved.diagnostic, null);

  const provedOnSource = explainChildClip({ container: 'Box', modifiers: ['decorate'], proved: ['decorate'] });
  assert.equal(provedOnSource.childClip, 'visible');
});

test('padding and clipToBounds stay unresolved in both orders', () => {
  const clipThenPad = explainChildClip({ container: 'Box', modifiers: ['clipToBounds', 'padding'] });
  const padThenClip = explainChildClip({ container: 'Box', modifiers: ['padding', 'clipToBounds'] });
  assert.equal(clipThenPad.childClip, 'unresolved');
  assert.equal(padThenClip.childClip, 'unresolved');
  assert.equal(clipThenPad.diagnostic, 'order-sensitive bounds change is not modeled: clipToBounds, padding');
  assert.equal(padThenClip.diagnostic, 'order-sensitive bounds change is not modeled: padding, clipToBounds');
  assert.notEqual(clipThenPad.diagnostic, padThenClip.diagnostic);
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['padding'] }), 'visible');
});

test('measured Box cases use signed operations and do not share a parent clip', () => {
  const ordinary = explainChildClip({ container: 'Box', modifiers: ['offset', 'size', 'background'] });
  const ancestor = explainChildClip({
    container: 'Box',
    modifiers: ['offset', 'size', 'clipToBounds', 'background'],
  });
  const reversed = explainChildClip({
    container: 'Box',
    modifiers: ['size', 'offset', 'clipToBounds', 'background'],
  });
  assert.deepEqual(ordinary, {
    childClip: 'visible',
    diagnostic: null,
    signedOperation: 'box-offset-size-background',
  });
  assert.deepEqual(ancestor, {
    childClip: 'bounds',
    diagnostic: null,
    signedOperation: 'box-offset-size-clipToBounds-background',
  });
  assert.equal(reversed.childClip, 'unresolved');
  assert.equal(
    reversed.diagnostic,
    'order-sensitive bounds change is not modeled: size, offset, clipToBounds, background',
  );
  assert.equal(deriveChildClip({ container: 'Box', modifiers: ['clipToBounds'] }), 'bounds');
  assert.equal(explainChildClip({ container: 'Box', modifiers: ['clipToBounds'] }).signedOperation, 'box-clipToBounds');

  const innerOpaque = explainChildClip({ container: 'Box', modifiers: ['decorate'] });
  assert.equal(innerOpaque.childClip, 'unresolved');
  assert.equal(ancestor.childClip, 'bounds');
  assert.equal(ordinary.childClip, 'visible');
});
