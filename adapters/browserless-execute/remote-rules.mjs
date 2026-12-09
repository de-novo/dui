export function mimeEssence(type) {
  return typeof type === 'string' ? type.split(';', 1)[0].trim().toLowerCase() : null;
}

export function remoteBodyBytes(entry) {
  if (typeof entry?.bodyBase64 === 'string') return Buffer.from(entry.bodyBase64, 'base64');
  if (typeof entry?.body === 'string') return Buffer.from(entry.body, 'utf8');
  return null;
}

function unavailable(entry, href, initiator) {
  return {
    outcome: 'unavailable',
    reason: `remote ${initiator} ${href} was not read: ${entry?.reason ?? 'no copy'}`,
  };
}

export function imageContentTypeAccepted(contentType) {
  return mimeEssence(contentType)?.startsWith('image/') === true;
}

export function corsAllowsOrigin(accessControlAllowOrigin, origin, credentialsMode = 'same-origin') {
  const allow = typeof accessControlAllowOrigin === 'string' ? accessControlAllowOrigin.trim() : '';
  if (!allow) return false;
  if (credentialsMode === 'include') return allow === origin;
  return allow === '*' || allow === origin;
}

export function corsDecision(entry, href, { initiator, mode, credentialsMode, origin }) {
  if (entry?.status !== 'fetched') return unavailable(entry, href, initiator);
  if (mode === 'no-cors') return { outcome: 'opaque' };
  if (mode === 'same-origin') {
    return {
      outcome: 'refused',
      reason: `${initiator} ${href} is cross-origin while its request mode is same-origin; a browser stops the request with a network error`,
    };
  }
  if (mode !== 'cors') {
    return {
      outcome: 'unavailable',
      reason: `${initiator} ${href} has unsupported request mode ${mode ?? 'unknown'}; no browser response can be proven`,
    };
  }
  if (corsAllowsOrigin(entry.accessControlAllowOrigin, origin, credentialsMode)) {
    return { outcome: 'accepted' };
  }
  return {
    outcome: 'refused',
    reason: `${initiator} ${href} failed the CORS check against ${origin}; a browser rejects the read`,
  };
}

export function imageResponseDecision(entry, href, { initiator, mode = 'no-cors', credentialsMode = 'include', origin }) {
  if (entry?.status !== 'fetched') return unavailable(entry, href, initiator);
  if (mode === 'cors' && !corsAllowsOrigin(entry.accessControlAllowOrigin, origin, credentialsMode)) {
    return {
      outcome: 'refused',
      reason: `${initiator} ${href} failed the CORS check against ${origin}; a browser fires error on the element`,
    };
  }
  if (!imageContentTypeAccepted(entry.contentType)) {
    return {
      outcome: 'refused',
      reason: `${initiator} ${href} is served as ${entry.contentType ?? 'no content type'}, not an image type; a browser fires error on the element`,
    };
  }
  const bytes = remoteBodyBytes(entry);
  if (!bytes) {
    return {
      outcome: 'unavailable',
      reason: `remote ${initiator} ${href} has no recorded body bytes`,
    };
  }
  return { outcome: 'accepted', bytes, contentType: entry.contentType };
}
