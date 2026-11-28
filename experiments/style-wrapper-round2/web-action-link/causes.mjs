// Compare measured arm counts. The numbers are inputs from a run, not constants.

export function interpretButton(counts) {
  const notes = [];
  if (counts.repeat !== 0) notes.push({ code: "repeat-unstable", repeat: counts.repeat });
  else notes.push({ code: "repeat-stable" });
  if (number(counts.uaDisabled) && number(counts.inheritDisabled) && counts.uaDisabled < counts.inheritDisabled) {
    notes.push({ code: "ua-font-reduces-mismatch", uaDisabled: counts.uaDisabled, inheritDisabled: counts.inheritDisabled });
  }
  if (number(counts.uaDisabled) && number(counts.uaEnabled) && counts.uaDisabled < counts.uaEnabled) {
    notes.push({ code: "disabled-attribute-reduces-mismatch", uaDisabled: counts.uaDisabled, uaEnabled: counts.uaEnabled });
  }
  if (counts.uaEnabled === counts.negative) notes.push({ code: "enabled-cell-matches-negative-pixels" });
  if (counts.inheritEnabled === counts.stock) notes.push({ code: "inherit-enabled-matches-stock-pixels" });
  if (counts.neutralRepeat === counts.neutral) notes.push({ code: "neutral-repeat-matches" });
  notes.push({ code: "neutral-residual", mismatch: counts.neutral });
  return notes;
}

export function interpretLink(counts, behavior) {
  const notes = [];
  if (counts.repeat !== 0) notes.push({ code: "repeat-unstable", repeat: counts.repeat });
  else notes.push({ code: "repeat-stable" });
  if (number(counts.neutral) && number(counts.stock) && counts.neutral < counts.stock) {
    notes.push({ code: "physical-margin-reduces-mismatch", neutral: counts.neutral, stock: counts.stock });
  }
  notes.push({ code: "visual-residual", mismatch: counts.neutral });
  if (!behavior) return notes;
  notes.push({
    code: "channels-separated",
    visualMismatch: counts.neutral,
    localDispatched: behavior.localDispatched,
    historyStates: behavior.historyStates,
    localHistoryUnchanged: behavior.localHistoryUnchanged,
    destinationRequests: behavior.destinationRequests,
    captionsEqualDestinationsDiffer: behavior.captionsEqualDestinationsDiffer,
  });
  return notes;
}

export function interpretClicks(clicks) {
  const present = ["chrome", "neutral", "uaDisabled", "inheritDisabled"];
  const absent = ["negative", "uaEnabled", "inheritEnabled"];
  const presentQuiet = present.every((name) => clicks[name] === 0);
  const absentFire = absent.every((name) => clicks[name] === 1);
  return {
    code: presentQuiet && absentFire ? "activation-follows-disabled-attribute" : "activation-mixed",
    presentQuiet,
    absentFire,
    stockClicks: clicks.stock ?? null,
  };
}

function number(value) {
  return typeof value === "number" && Number.isFinite(value);
}
