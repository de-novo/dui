// Keep the original children and knob objects out of the wire format.
import { Missing } from "./missing-fact.mjs";
import { motion, MotionGap } from "./motion-table.mts";

function view(scroll, facts) {
  try {
    return motion({ scroll }, facts);
  } catch (error) {
    if (error instanceof MotionGap) throw new Missing(error.message);
    throw error;
  }
}

function frameOf(frame) {
  return Array.isArray(frame) ? frame.slice(-2) : { width: frame?.width, height: frame?.height };
}

export const scrollViewActions = {
  indicators(found, config, { rule }) {
    const { [rule.indicators[0]]: down, [rule.indicators[1]]: across, ...others } = config?.arguments ?? {};
    const pair = view("indicators", { down, across, extra: Object.keys(others).length > 0 });
    if (!pair) return false;
    found.style.push(pair);
  },

  scrollers(found, style, { rule, given }) {
    const names = Object.entries(rule.scrollers).map(([as, argument]) => [as, given[argument]]);
    const { down, across, hides, knobStyle, frame, document } = Object.fromEntries(names);
    const plan = view("scrollers", {
      style, down, across, hides, knob: !!knobStyle,
      frame: frameOf(frame), document: frameOf(document?.arguments?.frame),
    });
    if (plan === false) return false;
    if (!plan) return;
    const attach = (node) => {
      if (node === null) return found.children.length === 1 ? found.children[0] : { type: "content", children: found.children };
      if (node.arguments?.knobStyle) node.arguments.knobStyle = knobStyle;
      if (node.children) node.children = node.children.map(attach);
      return node;
    };
    found.children = [attach(plan)];
  },
};
