// The particles of a Compose `Modifier.particles`, as the app's own code has moved them: the
// caller runs `onSpawn` and `onUpdate` and gives the particles of one moment, in the order in
// which they were spawned.
//   { atlas, particles: [{ centerX, centerY, width, height, rotationDegrees, alpha, color,
//     spriteIndex }], blend, maxParticles, emitter: { particlesPerSecond }, seconds }
// A particle is the sprite of the atlas in a turned rectangle about its center, multiplied by
// its color. An emitter has spawned as many as its rate gives in `seconds`, and never more
// than `maxParticles` are there at once.
import { rectSegments } from "../../adapters/native-map/drawn-shapes.mjs";

const WHITE = "#ffffff";
const DEGREES = Math.PI / 180;

function numberOf({ particles, maxParticles = Infinity, emitter, seconds }) {
  const spawned = emitter ? Math.floor(emitter.particlesPerSecond * seconds) : particles.length;
  return Math.min(particles.length, spawned, maxParticles);
}

/** The commands of the particles, drawn with `image` and `painted` of the drawing converter. */
export function particleCommands(v, { image, painted, unsupported }) {
  const refuse = (reason) => [unsupported("particles", reason)];
  if (!Array.isArray(v.particles)) return refuse("the app's own code moves the particles, and what it made was not recorded");
  const count = numberOf(v);
  if (!Number.isFinite(count)) return refuse("the rate or the time of the emitter was not recorded");
  return v.particles.slice(0, count).flatMap((particle) => {
    const { centerX, centerY, width, height, rotationDegrees = 0, alpha = 1, color = WHITE, spriteIndex = 0 } = particle;
    const sprite = v.atlas?.sprites?.[spriteIndex];
    if (!sprite) return refuse(`the atlas has no sprite ${spriteIndex}`);
    if (![centerX, centerY, width, height, rotationDegrees, alpha].every(Number.isFinite)) return refuse("the place or the size of a particle was not recorded");
    const rect = { left: -width / 2, top: -height / 2, right: width / 2, bottom: height / 2 };
    const [cos, sin] = [Math.cos(rotationDegrees * DEGREES), Math.sin(rotationDegrees * DEGREES)];
    const tint = color.toLowerCase() === WHITE ? [] : painted({ segments: rectSegments(rect) }, { color, blend: "modulate" });
    return [
      { op: "save" },
      { op: "transform", matrix: [cos, sin, -sin, cos, centerX, centerY] },
      { op: "beginLayer", opacity: alpha, blend: v.blend ?? "source-over" },
      ...image({ atlas: v.atlas, sourceRect: sprite.rect, rect }),
      ...tint,
      { op: "endLayer" },
      { op: "restore" },
    ];
  });
}
