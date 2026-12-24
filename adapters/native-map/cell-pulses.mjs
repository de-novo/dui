// The `pulse` of a cell that shows that something goes on. The app raises the number, and the cell
// moves with it: a block goes to and fro in a bar, or a wheel turns.
//
// Facts: https://docs.gtk.org/gtk4/property.CellRendererProgress.pulse.html,
// https://docs.gtk.org/gtk4/property.CellRendererSpinner.pulse.html. How far one pulse moves was
// measured (scripts/platforms/gtk-host, cases `tree-progress-pulse-*` and `tree-spinner-*`).

/// The number that says that the work is complete.
const COMPLETE = 2 ** 31 - 1;

/** How far a block has gone from the start, 0 to 1, when it needs `steps` pulses for one way. */
export function bounced(pulse, steps) {
  const at = pulse % (2 * steps);
  return (at <= steps ? at : 2 * steps - at) / steps;
}

export const cellPulseActions = {
  /** `bounces`: the pulses for one way. A number below 0 leaves the cell to its value, 0 shows the
   * bar without a block, and the largest number a full bar. */
  bounces(found, value, { rule }) {
    if (!Number.isInteger(value)) return false;
    if (value < 0) return;
    if (value === COMPLETE) return void (found.numbers.complete = 1);
    found.numbers.pulsing = 1;
    if (value > 0) found.numbers.bounce = bounced(value, rule.bounces);
  },
  /** `turns`: the pulses for one turn. */
  turns(found, value, { rule }) {
    if (!Number.isInteger(value) || value < 0) return false;
    found.numbers.turn = (value % rule.turns) / rule.turns;
  },
};
