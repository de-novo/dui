// Compare measured arm counts. The numbers are inputs from a run.

function number(value) {
  return typeof value === "number" && Number.isFinite(value);
}

export function interpretButton(counts) {
  const notes = [];
  notes.push(counts.repeat === 0 ? { code: "reference-repeat-stable" } : { code: "reference-repeat-unstable", repeat: counts.repeat });
  notes.push(counts.candidateRepeat === 0 ? { code: "candidate-repeat-stable" } : { code: "candidate-repeat-unstable", repeat: counts.candidateRepeat });
  if (counts.flipClicks === 1 && counts.candidateClicks === 0) notes.push({ code: "activation-follows-plan-enabled" });
  else notes.push({ code: "activation-mixed", candidateClicks: counts.candidateClicks ?? null, flipClicks: counts.flipClicks ?? null });
  notes.push({ code: "candidate-residual", mismatch: counts.candidate ?? null });
  return notes;
}

export function interpretLink(counts) {
  const notes = [];
  notes.push(counts.repeat === 0 ? { code: "reference-repeat-stable" } : { code: "reference-repeat-unstable", repeat: counts.repeat });
  notes.push(counts.candidateRepeat === 0 ? { code: "candidate-repeat-stable" } : { code: "candidate-repeat-unstable", repeat: counts.candidateRepeat });
  if (number(counts.hrefVsCandidate) && counts.hrefVsCandidate === 0) notes.push({ code: "href-not-painted" });
  else notes.push({ code: "href-pixel-delta", mismatch: counts.hrefVsCandidate ?? null });
  if (counts.marginClaimed === true) notes.push({ code: "physical-margin-located" });
  else notes.push({ code: "physical-margin-unresolved", diagnostics: counts.marginDiagnostics || [] });
  if (number(counts.candidate) && number(counts.href) && counts.candidate === counts.href) {
    notes.push({ code: "href-leaves-oracle-gap", mismatch: counts.candidate });
  }
  return notes;
}

export function interpretBehavior(record) {
  if (!record) return [];
  return [{
    code: "channels-separated",
    localHistoryUnchanged: record.localHistoryUnchanged ?? null,
    localLocationUnchanged: record.localLocationUnchanged ?? null,
    historyLocationUnchanged: record.historyLocationUnchanged ?? null,
    urlChanged: record.urlChanged ?? null,
    urlBack: record.urlBack ?? null,
    keyboardSeparate: record.keyboardSeparate === true,
    captionsEqualDestinationsDiffer: record.captionsEqualDestinationsDiffer ?? null,
  }];
}
