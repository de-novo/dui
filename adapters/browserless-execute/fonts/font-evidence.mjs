// Runtime font faces as evidence.
import { sha256Hex } from '../host/digest.mjs';
import { FONT_FACE_MAX_SOURCES } from './font-descriptors.mjs';
import { runtimeFontFaces } from './font-face-state.mjs';

const FONT_FACE_EVIDENCE_MAX_TOTAL_BYTES = 12 * 1024 * 1024;

function serializeFontSourceEvidence(bytes, bodyBudget) {
  if (!bytes) return {};
  const sha256 = sha256Hex(bytes);
  if (bytes.length + bodyBudget.used <= FONT_FACE_EVIDENCE_MAX_TOTAL_BYTES) {
    bodyBudget.used += bytes.length;
    return { sha256, bytes: bytes.length, bodyBase64: bytes.toString('base64') };
  }
  return {
    sha256,
    bytes: bytes.length,
    bodyUnavailableReason: 'the bounded font evidence byte budget was exhausted',
  };
}
export function fontFaceEvidence() {
  const bodyBudget = { used: 0 };
  return runtimeFontFaces
    .filter((internal) => internal.everAdded || internal.loadCalled)
    .map((internal) => {
      const binary = internal.sourceKind === 'binary' ? serializeFontSourceEvidence(internal.bytes, bodyBudget) : null;
      let loadedSource = null;
      if (internal.loadEvidence.source) {
        const source = internal.loadEvidence.source;
        loadedSource = {
          kind: source.sourceKind ?? 'binary',
          ...(source.url ? { url: source.url } : {}),
          ...(source.resolvedUrl ? { resolvedUrl: source.resolvedUrl } : {}),
          ...(source.file ? { file: source.file } : {}),
          ...(source.finalUrl ? { finalUrl: source.finalUrl } : {}),
          ...(source.contentType ? { contentType: source.contentType } : {}),
          ...(source.formatHint ? { formatHint: source.formatHint } : {}),
          ...(source.format ? { format: source.format } : {}),
        };
        if (source.sourceKind !== 'binary') {
          Object.assign(loadedSource, serializeFontSourceEvidence(source.bytes, bodyBudget));
        } else if (internal.bytes) {
          loadedSource.sha256 = sha256Hex(internal.bytes);
          loadedSource.bytes = internal.bytes.length;
        }
      }
      const text = internal.sourceText ?? '';
      return {
        id: `browserless-runtime-fontface/fontface-${String(internal.sequence).padStart(6, '0')}`,
        family: internal.family,
        style: internal.style,
        weight: internal.weight,
        stretch: internal.width,
        width: internal.width,
        unicodeRange: internal.unicodeRange,
        variant: internal.variant,
        featureSettings: internal.featureSettings,
        variationSettings: internal.variationSettings,
        display: internal.display,
        ascentOverride: internal.ascentOverride,
        descentOverride: internal.descentOverride,
        lineGapOverride: internal.lineGapOverride,
        sizeAdjust: internal.sizeAdjust,
        source: internal.sourceKind === 'binary'
          ? { kind: 'binary', ...binary }
          : {
              kind: 'css',
              text: text.length <= 256 * 1024 ? text : text.slice(0, 256 * 1024),
              textBytes: text.length,
              ...(text.length > 256 * 1024 ? { textTruncated: true } : {}),
            },
        ...(internal.sources ? { parsedSources: internal.sources.map((source) => ({ ...source })) } : {}),
        status: internal.status,
        everAdded: internal.everAdded,
        inFontSet: [...internal.sets].some((setInternal) => setInternal.documentSet),
        loadCalled: internal.loadCalled,
        load: {
          state: internal.loadEvidence.state,
          ...(internal.loadEvidence.reason ? { reason: internal.loadEvidence.reason } : {}),
          ...(internal.loadEvidence.errorName ? { errorName: internal.loadEvidence.errorName } : {}),
          ...(loadedSource ? { source: loadedSource } : {}),
          attempts: internal.loadEvidence.attempts.slice(0, FONT_FACE_MAX_SOURCES).map((attempt) => ({ ...attempt })),
        },
        ...(internal.provenance ? { provenance: internal.provenance } : {}),
      };
    });
}
