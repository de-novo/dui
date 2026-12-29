// The host supplies recorded fields and resolves Buffer objects. Rust
// determines the outcome and its explanation without issuing any request.
import { dom, putUnits, readUnits, rules } from './worker-rules.mts';

function result(length) {
  return readUnits(rules.dui_remote_result(), length);
}

export function mimeEssence(type) {
  if (typeof type !== 'string') return null;
  putUnits(type);
  return result(rules.dui_remote_mime());
}

export function stylesheetContentTypeRefused(type) {
  putUnits(typeof type === 'string' ? type : '');
  return !!rules.dui_remote_type(false);
}

export function imageContentTypeAccepted(type) {
  putUnits(typeof type === 'string' ? type : '');
  return !!rules.dui_remote_type(true);
}

function field(index, text) {
  putUnits(text);
  rules.dui_remote_field(index);
}

export function corsAllowsOrigin(allow, origin, credentialsMode = 'same-origin') {
  field(3, origin ?? '');
  field(4, typeof allow === 'string' ? allow : '');
  return !!rules.dui_remote_allows(credentialsMode === 'include');
}

function decide(kind, entry, href, { initiator, mode, origin, credentialsMode }) {
  const allow = entry?.accessControlAllowOrigin;
  const type = entry?.contentType;
  const refused = entry?.stylesheetRefused;
  const fields = [initiator, href, mode ?? 'unknown', origin ?? '',
    typeof allow === 'string' ? allow : '', typeof type === 'string' ? type : '', entry?.reason ?? 'no copy'];
  fields.forEach((text, index) => field(index, text));
  const wire = result(rules.dui_remote_decide(kind, entry?.status === 'fetched',
    credentialsMode === 'include', typeof type === 'string',
    typeof refused === 'boolean' ? Number(refused) : -1,
    typeof entry?.bodyBase64 === 'string' || typeof entry?.body === 'string'));
  const split = wire.indexOf('\0');
  const outcome = wire.slice(0, split);
  const reason = wire.slice(split + 1);
  return reason ? { outcome, reason } : { outcome };
}

export function remoteStylesheetDecision(entry, href) {
  const decision = decide(dom.REMOTE_SHEET, entry, href, { initiator: 'stylesheet' });
  if (decision.outcome !== 'unavailable') {
    decision.contentType = typeof entry.contentType === 'string' ? entry.contentType : undefined;
  }
  return decision;
}

export function remoteBodyBytes(entry) {
  if (typeof entry?.bodyBase64 === 'string') return Buffer.from(entry.bodyBase64, 'base64');
  if (typeof entry?.body === 'string') return Buffer.from(entry.body, 'utf8');
  return null;
}

export function corsDecision(entry, href, request) {
  return decide(dom.REMOTE_SCRIPT, entry, href, request);
}

export function imageResponseDecision(entry, href, { initiator, mode = 'no-cors', credentialsMode = 'include', origin }) {
  const decision = decide(dom.REMOTE_IMAGE, entry, href, { initiator, mode, credentialsMode, origin });
  if (decision.outcome === 'accepted') {
    decision.bytes = remoteBodyBytes(entry);
    decision.contentType = entry.contentType;
  }
  return decision;
}
