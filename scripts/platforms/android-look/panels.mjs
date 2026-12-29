import { android } from "../../../adapters/native-map/rust.mts";
// The panel with the buttons of a player.
const { centred, look } = android.views;

/// Each mark is white with a faint line around it.
const mark = (name, only) => ({
  name,
  ...(only ? { only } : {}),
  style: { position: "absolute", square: 32 },
  parts: ["Edge", ""].map((layer) => ({ name: layer ? "edge" : "face", style: { position: "absolute", square: 32, color: layer ? "$mediaEdge" : "#ffffff" }, glyph: `${name}${layer}` })),
});

const time = (facts, name, at) => {
  const [{ width }, { frame }] = [facts.view("media-controls", "TextView", at), facts.label("media-controls", at)];
  const above = frame.y - facts.view("media-controls", "SeekBar").y;
  return { name, type: "body1", style: { alignSelf: "start", padding: [above, (width - frame.width) / 2, 0, (width - frame.width) / 2], fontWeight: 700 }, slot: name, text: "00:00" };
};

function track(facts) {
  const id = "media-controls";
  const [seek, line] = [facts.view(id, "SeekBar"), facts.drawable(id, "SeekBar", "progress")];
  // The first pixel of the knob is painted in part, so it is found by the panel that ends there.
  const round = facts.probe(id, "knob").filter(([, , paint]) => !facts.shows("$mediaPanel", paint, "light"));
  const knob = { start: round[0][0], length: round.reduce((sum, [, length]) => sum + length, 0) };
  const bar = facts.run(id, "bar", "$accent");
  const side = line.x - seek.x;
  const top = bar.start - seek.y;
  const strip = { position: "absolute", top, height: bar.length, borderRadius: bar.length / 2, left: 0 };
  return {
    name: "seek",
    style: { grow: 1, height: seek.height, paddingX: side },
    parts: [
      {
        name: "area",
        style: { grow: 1 },
        parts: [
          { name: "track", style: { ...strip, right: 0, background: facts.paint(id, "track", "$controlTrack", { ground: "$mediaPanel" }) } },
          { name: "fill", style: { ...strip, width: { times: "value", percent: 100 }, background: "$accent" } },
          { name: "thumb", style: { position: "absolute", left: { times: "value", percent: 100 }, top: knob.start - seek.y, marginStart: -knob.length / 2, square: knob.length, borderRadius: knob.length / 2, background: "$accent" } },
        ],
      },
    ],
  };
}

export function mediaControls(facts) {
  const id = "media-controls";
  const button = facts.view(id, "ImageButton");
  const cell = (name, ...marks) => ({ name, style: { ...centred, width: button.width, height: button.height }, parts: marks.map((one) => ({ name: "place", ...(one.only ? { only: one.only } : {}), style: { square: 32 }, parts: [{ ...one, only: undefined }] })) });
  return {
    defaults: { value: 0 },
    ...look({
      name: "panel",
      style: { direction: "column", width: "fill", background: facts.paint(id, "panel", "$mediaPanel"), color: facts.textColor(id, "$mediaText") },
      parts: [
        {
          name: "buttons",
          style: { ...centred, paddingTop: button.y },
          parts: [cell("previous", mark("previous")), cell("rewind", mark("rewind")), cell("play", mark("play", ["!checked"]), mark("pause", ["checked"])), cell("forward", mark("forward")), cell("next", mark("next"))],
        },
        { name: "time", parts: [time(facts, "elapsed", 0), track(facts), time(facts, "total", 1)] },
      ],
    }),
  };
}
