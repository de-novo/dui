// Source-derived childClip for one ordinary Compose Box.
// A parent is classified from its own modifier list. Another parent's clip is not an input.

/** Bodies that are known not to clip and not to move the rectangle clipToBounds closes over. */
export const PAINT_PLAIN = Object.freeze(['background']);

/**
 * Known modifiers that do not clip by themselves. Each one can move the
 * rectangle a later or earlier clipToBounds closes over, and this module does
 * not model that order.
 */
export const GEOMETRY = Object.freeze(['offset', 'size', 'padding', 'requiredSize']);

/**
 * Signed source operations. The measured Box cases use the two box-offset lists.
 * Sole clipToBounds is the only other bounds operation this module signs.
 * A proved body is treated as paint-plain: the caller asserts it neither clips
 * nor moves the clip rectangle. An unproved name is opaque.
 */
export const SIGNED_OPERATIONS = Object.freeze({
  'box-empty': Object.freeze({ childClip: 'visible', modifiers: Object.freeze([]) }),
  'box-offset-size-background': Object.freeze({
    childClip: 'visible',
    modifiers: Object.freeze(['offset', 'size', 'background']),
  }),
  'box-clipToBounds': Object.freeze({
    childClip: 'bounds',
    modifiers: Object.freeze(['clipToBounds']),
  }),
  'box-offset-size-clipToBounds-background': Object.freeze({
    childClip: 'bounds',
    modifiers: Object.freeze(['offset', 'size', 'clipToBounds', 'background']),
  }),
});

function listEquals(left, right) {
  return left.length === right.length && left.every((name, index) => name === right[index]);
}

function signedName(modifiers) {
  for (const [name, spec] of Object.entries(SIGNED_OPERATIONS)) {
    if (listEquals(modifiers, spec.modifiers)) return name;
  }
  return null;
}

function provedNames(source, proof) {
  const names = [];
  if (proof && Array.isArray(proof.proved)) names.push(...proof.proved);
  if (source && Array.isArray(source.proved)) names.push(...source.proved);
  return new Set(names.map(String));
}

export function explainChildClip(source, proof) {
  if (!source || source.container !== 'Box') {
    return { childClip: 'unresolved', diagnostic: 'container is not an ordinary Box', signedOperation: null };
  }
  if (source.opaque === true) {
    return { childClip: 'unresolved', diagnostic: 'opaque clip is unresolved', signedOperation: null };
  }
  if (!Array.isArray(source.modifiers)) {
    return { childClip: 'unresolved', diagnostic: 'modifiers array is absent', signedOperation: null };
  }
  const modifiers = source.modifiers.map(String);
  const proved = provedNames(source, proof);
  const opaque = [];
  let boundsClip = 0;
  for (const name of modifiers) {
    if (name === 'clipToBounds') {
      boundsClip += 1;
      continue;
    }
    if (/clip|graphicsLayer/i.test(name)) {
      return {
        childClip: 'unresolved',
        diagnostic: `shaped or graphicsLayer clip is unresolved: ${name}`,
        signedOperation: null,
      };
    }
    if (PAINT_PLAIN.includes(name) || proved.has(name)) continue;
    if (GEOMETRY.includes(name)) continue;
    opaque.push(name);
  }
  if (opaque.length > 0) {
    const listed = opaque.map((name) => JSON.stringify(name)).join(', ');
    return {
      childClip: 'unresolved',
      diagnostic: `opaque modifier ${listed} is unresolved until its body is proved`,
      signedOperation: null,
    };
  }
  if (boundsClip > 1) {
    return { childClip: 'unresolved', diagnostic: 'repeated clipToBounds is unresolved', signedOperation: null };
  }
  const signed = signedName(modifiers);
  if (boundsClip === 0) {
    return { childClip: 'visible', diagnostic: null, signedOperation: signed };
  }
  if (signed && SIGNED_OPERATIONS[signed].childClip === 'bounds') {
    return { childClip: 'bounds', diagnostic: null, signedOperation: signed };
  }
  const geometry = modifiers.filter((name) => GEOMETRY.includes(name));
  if (geometry.length === 0) {
    return {
      childClip: 'bounds',
      diagnostic: null,
      signedOperation: signed ?? 'clipToBounds-with-proved-paint',
    };
  }
  return {
    childClip: 'unresolved',
    diagnostic: `order-sensitive bounds change is not modeled: ${modifiers.join(', ')}`,
    signedOperation: null,
  };
}

export function deriveChildClip(source, proof) {
  return explainChildClip(source, proof).childClip;
}

export function clipChildrenFor(childClip) {
  if (childClip === 'visible') return false;
  if (childClip === 'bounds') return true;
  return null;
}
