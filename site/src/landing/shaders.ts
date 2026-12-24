// GLSL for smoke.ts. Every pass draws one full-screen triangle. Coordinates are 0–1 from the
// bottom left; multiplying by (aspect, 1) gives square units.
export const VERTEX = `#version 300 es
out vec2 uv;
void main() {
  uv = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}`;

const HEADER = `#version 300 es
precision highp float;
precision highp sampler2D;
in vec2 uv;
out vec4 color;
uniform vec2 texel;
uniform float dt, time, aspect;
`;

const NOISE = `
float hash(vec2 p) {
  p = fract(p * vec2(0.1031, 0.103));
  p += dot(p, p.yx + 33.33);
  return fract((p.x + p.y) * p.x * 7.13);
}
float valueNoise(vec2 p) {
  vec2 i = floor(p), f = fract(p);
  f = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x),
             mix(hash(i + vec2(0, 1)), hash(i + 1.0), f.x), f.y);
}
float fbm(vec2 p, int octaves) {
  float sum = 0.0, amplitude = 0.5;
  for (int i = 0; i < octaves; i++) {
    sum += amplitude * valueNoise(p);
    p = mat2(0.8, 0.6, -0.6, 0.8) * p * 2.03 + 7.3;
    amplitude *= 0.5;
  }
  return sum;
}
`;

/** Move the flow along itself, then add slow curls, the pointer push and the clearing wind. */
export const VELOCITY = `${HEADER}${NOISE}
uniform sampler2D velocity;
uniform vec2 pointer, push;
uniform float wind;
vec2 curl(vec2 p) {
  float e = 0.02;
  float up = fbm(p + vec2(0, e), 3), down = fbm(p - vec2(0, e), 3);
  float right = fbm(p + vec2(e, 0), 3), left = fbm(p - vec2(e, 0), 3);
  return vec2(up - down, left - right) / (2.0 * e);
}
void main() {
  vec2 square = vec2(aspect, 1.0);
  vec2 p = uv * square;
  vec2 u = texture(velocity, uv - dt * texture(velocity, uv).xy / square).xy;
  u *= exp(-dt * 0.7);
  u += dt * (curl(p * 1.7 + vec2(time * 0.03, -time * 0.05)) * 0.045
           + curl(p * 4.6 + vec2(-time * 0.06, -time * 0.11)) * 0.028
           + curl(p * 10.0 + vec2(time * 0.1, -time * 0.2)) * 0.012
           + vec2(0.006, 0.012));
  vec2 away = p - pointer * square;
  float near = exp(-dot(away, away) / 0.012);
  u += (push * 0.17 + normalize(away + 1e-4) * length(push) * 0.04)
     * near * (0.5 + valueNoise(p * 9.0 + time));
  u += dt * wind * ((p - vec2(0.5 * aspect, 0.52)) * 1.3 + vec2(0.25, 0.15));
  color = vec4(u, 0, 1);
}`;

export const DIVERGENCE = `${HEADER}
uniform sampler2D velocity;
void main() {
  float left = texture(velocity, uv - vec2(texel.x, 0)).x;
  float right = texture(velocity, uv + vec2(texel.x, 0)).x;
  float down = texture(velocity, uv - vec2(0, texel.y)).y;
  float up = texture(velocity, uv + vec2(0, texel.y)).y;
  color = vec4(0.5 * (right - left + up - down), 0, 0, 1);
}`;

/** One Jacobi iteration. */
export const PRESSURE = `${HEADER}
uniform sampler2D pressure, divergence;
void main() {
  float around = texture(pressure, uv - vec2(texel.x, 0)).x
               + texture(pressure, uv + vec2(texel.x, 0)).x
               + texture(pressure, uv - vec2(0, texel.y)).x
               + texture(pressure, uv + vec2(0, texel.y)).x;
  color = vec4((around - texture(divergence, uv).x) * 0.25, 0, 0, 1);
}`;

/** Remove the pressure gradient. A share below 1 lets the clearing wind expand the smoke. */
export const PROJECT = `${HEADER}
uniform sampler2D pressure, velocity;
uniform float share;
void main() {
  vec2 gradient = 0.5 * vec2(
    texture(pressure, uv + vec2(texel.x, 0)).x - texture(pressure, uv - vec2(texel.x, 0)).x,
    texture(pressure, uv + vec2(0, texel.y)).x - texture(pressure, uv - vec2(0, texel.y)).x);
  color = vec4(texture(velocity, uv).xy - gradient * share, 0, 1);
}`;

/** Carry the smoke with the flow, refill it from noise and wipe it along the pointer path. */
export const DENSITY = `${HEADER}${NOISE}
uniform sampler2D velocity, density;
uniform vec2 pointer, lastPointer;
uniform float amount, refill, wipe;
float distanceToSegment(vec2 p, vec2 a, vec2 b) {
  vec2 q = p - a, r = b - a;
  return length(q - r * clamp(dot(q, r) / max(dot(r, r), 1e-6), 0.0, 1.0));
}
void main() {
  vec2 square = vec2(aspect, 1.0);
  vec2 p = uv * square;
  float d = texture(density, uv - dt * texture(velocity, uv).xy / square).x;
  vec2 warp = vec2(fbm(p * 1.6 + vec2(time * 0.02, -time * 0.035), 4),
                   fbm(p * 1.6 + vec2(5.2, 1.3 - time * 0.03), 4));
  float plume = fbm(p * 2.1 + warp * 2.6 + vec2(0, -time * 0.05), 6);
  float target = smoothstep(0.22, 0.74, plume) * 1.9 + 0.42;
  d += (target * amount - d) * (1.0 - exp(-dt * refill));
  float ragged = 1.0 + 1.5 * (fbm(p * 5.0 + vec2(time * 0.3, -time * 0.4), 4) - 0.5);
  float reach = distanceToSegment(p, pointer * square, lastPointer * square) * ragged;
  d *= 1.0 - wipe * exp(-pow(reach / 0.125, 1.5));
  color = vec4(max(d, 0.0), 0, 0, 1);
}`;

/** Blur the backdrop by smoke density, light the smoke and let the backdrop glow through it. */
export const COMPOSITE = `${HEADER}${NOISE}
uniform sampler2D density, backdrop;
uniform float brightness, backdropLevels;
const vec3 LUMA = vec3(0.3, 0.5, 0.2);

// Jittered disc blur. Mipmaps alone show square blocks in large letters.
vec3 blurred(vec2 p, float level) {
  if (level < 0.6) return textureLod(backdrop, p, level).rgb;
  vec2 radius = exp2(level) * 0.95 / vec2(textureSize(backdrop, 0));
  float turn = hash(gl_FragCoord.xy) * 6.283;
  vec3 sum = vec3(0);
  float total = 0.0;
  for (int i = 0; i < 18; i++) {
    float f = (float(i) + 0.5) / 18.0, angle = turn + float(i) * 2.39996;
    float weight = exp(-f * 1.6);
    vec2 offset = vec2(cos(angle), sin(angle)) * sqrt(f) * radius;
    sum += textureLod(backdrop, p + offset, max(0.0, level - 1.9)).rgb * weight;
    total += weight;
  }
  return sum / total;
}

vec3 toneMap(vec3 c) {
  return (c * (2.51 * c + 0.03)) / (c * (2.43 * c + 0.59) + 0.14);
}

void main() {
  float d = texture(density, uv).x;
  float thick = min(1.0, d * 1.4);
  vec2 e = texel * 1.6;
  vec2 slope = vec2(
    texture(density, uv + vec2(e.x, 0)).x - texture(density, uv - vec2(e.x, 0)).x,
    texture(density, uv + vec2(0, e.y)).x - texture(density, uv - vec2(0, e.y)).x);

  float shade = 0.0;
  for (int i = 1; i <= 6; i++)
    shade += texture(density, uv + vec2(-0.010 / aspect, 0.017) * float(i)).x;
  shade = exp(-shade * 0.21);

  vec2 p = vec2(uv.x, 1.0 - uv.y);
  float haze = 1.0 - exp(-d * 2.4);
  vec3 scene = pow(blurred(p + slope * 0.010, haze * (backdropLevels - 3.2)), vec3(2.2));
  scene = mix(scene, vec3(dot(scene, LUMA)), smoothstep(0.12, 0.75, haze));

  vec3 near = blurred(p, backdropLevels - 4.2);
  vec3 middle = blurred(p, backdropLevels - 3.0);
  vec3 far = blurred(p, backdropLevels - 2.0);
  vec3 light = near * near * 0.55 + middle * middle * 0.8 + far * far * 0.8;
  vec3 glow = dot(light, LUMA) * vec3(0.97, 0.99, 1.02);

  float rim = clamp(dot(normalize(vec3(-slope * 2.0, 0.55)),
                        normalize(vec3(-0.45, 0.75, 0.5))), 0.0, 1.0);
  vec3 smoke = vec3(0.115, 0.12, 0.128) * (0.25 + shade) * (0.7 + 0.6 * rim)
             + glow * (0.20 + 0.62 * shade) * (0.75 + 0.35 * rim);

  vec3 c = vec3(0.0032, 0.0036, 0.004) + scene * exp(-d * 2.5) * 1.08
         + smoke * (1.0 - exp(-d * 1.5));
  // Keep the copy at the top and bottom edges readable while the smoke is thick.
  c *= mix(1.0, smoothstep(-0.12, 0.42, uv.y), 0.62 * thick);
  c *= mix(1.0, 0.45 + 0.55 * smoothstep(1.0, 0.82, uv.y), thick);
  c = pow(clamp(toneMap(c * brightness) * 1.04, 0.0, 1.0), vec3(1.0 / 2.2));
  float grain = hash(gl_FragCoord.xy + fract(time) * 77.0) - 0.5;
  color = vec4(c + grain * 0.02, 1);
}`;
