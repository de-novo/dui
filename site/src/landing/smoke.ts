// A small 2D fluid simulation on WebGL2. It covers a backdrop canvas with smoke that a pointer
// can wipe away. This file owns the GPU resources; the look lives in shaders.ts.
import { COMPOSITE, DENSITY, DIVERGENCE, PRESSURE, PROJECT, VELOCITY, VERTEX } from "./shaders.ts";

const PRESSURE_ITERATIONS = 14;
const WARM_UP_STEPS = 40;
const FLOW_ROWS = { landscape: 160, portrait: 220 };
const DENSITY_ROWS = { landscape: 600, portrait: 760 };
type Point = [x: number, y: number];

export interface Stroke {
  /** 0–1 from the bottom left. */
  pointer: Point;
  lastPointer: Point;
  push: Point;
  wipe: number;
}

export interface Step extends Stroke {
  /** Seconds. */
  dt: number;
  /** How much smoke to keep, and how fast it returns. */
  amount: number;
  refill: number;
  /** Outward wind that carries the last smoke away. */
  wind: number;
}

interface Pass {
  program: WebGLProgram;
  uniforms: Map<string, WebGLUniformLocation>;
}

interface Target {
  texture: WebGLTexture;
  framebuffer: WebGLFramebuffer;
  width: number;
  height: number;
}

/** Two targets: a pass reads `current` and writes the other one. */
interface Field {
  current: Target;
  next: Target;
}

interface Fields {
  aspect: number;
  velocity: Field;
  pressure: Field;
  divergence: Target;
  density: Field;
}

type Uniforms = Record<string, number | Point | WebGLTexture>;

const STILL: Omit<Step, "dt" | "amount" | "refill"> = {
  pointer: [0.5, 0.6],
  lastPointer: [0.5, 0.6],
  push: [0, 0],
  wipe: 0,
  wind: 0,
};

export type Smoke = NonNullable<ReturnType<typeof createSmoke>>;

/** Drivers that draw on the processor. The simulation would block the whole page on them. */
const SOFTWARE_RENDERER = /swiftshader|llvmpipe|softpipe|basic render/i;

function drawsOnProcessor(gl: WebGL2RenderingContext) {
  const info = gl.getExtension("WEBGL_debug_renderer_info");
  const renderer: unknown = gl.getParameter(info?.UNMASKED_RENDERER_WEBGL ?? gl.RENDERER);
  return SOFTWARE_RENDERER.test(String(renderer));
}

/** Returns null when the browser cannot run the simulation on a GPU. */
export function createSmoke(canvas: HTMLCanvasElement) {
  const context = canvas.getContext("webgl2", {
    alpha: false,
    antialias: false,
    powerPreference: "high-performance",
  });
  if (!context?.getExtension("EXT_color_buffer_float") || drawsOnProcessor(context)) return null;
  const gl = context;

  const vertexShader = compile(gl.VERTEX_SHADER, VERTEX);
  const passes = {
    velocity: createPass(VELOCITY),
    divergence: createPass(DIVERGENCE),
    pressure: createPass(PRESSURE),
    project: createPass(PROJECT),
    density: createPass(DENSITY),
    composite: createPass(COMPOSITE),
  };
  const backdrop = createTexture(gl.LINEAR_MIPMAP_LINEAR);
  let backdropLevels = 0;
  let fields: Fields | undefined;
  let time = 0;

  function compile(type: GLenum, source: string) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    return shader;
  }

  function createPass(fragmentSource: string): Pass {
    const program = gl.createProgram();
    gl.attachShader(program, vertexShader);
    gl.attachShader(program, compile(gl.FRAGMENT_SHADER, fragmentSource));
    gl.linkProgram(program);
    if (!gl.getProgramParameter(program, gl.LINK_STATUS))
      throw new Error(`Smoke shader failed: ${gl.getProgramInfoLog(program)}`);
    const uniforms = new Map<string, WebGLUniformLocation>();
    for (let i = 0; i < gl.getProgramParameter(program, gl.ACTIVE_UNIFORMS); i++) {
      const { name } = gl.getActiveUniform(program, i)!;
      uniforms.set(name, gl.getUniformLocation(program, name)!);
    }
    return { program, uniforms };
  }

  function createTexture(minFilter: GLenum) {
    const texture = gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, minFilter);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    return texture;
  }

  function createTarget(format: GLenum, width: number, height: number): Target {
    const texture = createTexture(gl.LINEAR);
    gl.texStorage2D(gl.TEXTURE_2D, 1, format, width, height);
    const framebuffer = gl.createFramebuffer();
    gl.bindFramebuffer(gl.FRAMEBUFFER, framebuffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
    return { texture, framebuffer, width, height };
  }

  function createField(format: GLenum, width: number, height: number): Field {
    return {
      current: createTarget(format, width, height),
      next: createTarget(format, width, height),
    };
  }

  function release({ velocity, pressure, density, divergence }: Fields) {
    const pairs = [velocity, pressure, density].flatMap(({ current, next }) => [current, next]);
    for (const target of [...pairs, divergence]) {
      gl.deleteTexture(target.texture);
      gl.deleteFramebuffer(target.framebuffer);
    }
  }

  function setUniforms({ uniforms }: Pass, values: Uniforms) {
    let unit = 0;
    for (const [name, value] of Object.entries(values)) {
      const location = uniforms.get(name);
      if (!location) continue;
      if (value instanceof WebGLTexture) {
        gl.activeTexture(gl.TEXTURE0 + unit);
        gl.bindTexture(gl.TEXTURE_2D, value);
        gl.uniform1i(location, unit++);
      } else if (Array.isArray(value)) {
        gl.uniform2fv(location, value);
      } else {
        gl.uniform1f(location, value);
      }
    }
  }

  /** Draw to a target, or to the page when `target` is null. `grid` sets the texel size. */
  function draw(pass: Pass, target: Target | null, values: Uniforms, grid = target ?? canvas) {
    const { width, height } = target ?? canvas;
    gl.useProgram(pass.program);
    gl.bindFramebuffer(gl.FRAMEBUFFER, target?.framebuffer ?? null);
    gl.viewport(0, 0, width, height);
    setUniforms(pass, {
      texel: [1 / grid.width, 1 / grid.height],
      aspect: canvas.width / canvas.height,
      time,
      ...values,
    });
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function advance(field: Field, pass: Pass, values: Uniforms) {
    draw(pass, field.next, values);
    [field.current, field.next] = [field.next, field.current];
  }

  function step({ dt, amount, refill, pointer, lastPointer, push, wipe, wind }: Step) {
    if (!fields) return;
    const { velocity, pressure, density, divergence } = fields;
    time += dt;
    advance(velocity, passes.velocity, {
      dt,
      velocity: velocity.current.texture,
      pointer,
      push,
      wind,
    });
    draw(passes.divergence, divergence, { velocity: velocity.current.texture });
    for (let i = 0; i < PRESSURE_ITERATIONS; i++)
      advance(pressure, passes.pressure, {
        pressure: pressure.current.texture,
        divergence: divergence.texture,
      });
    advance(velocity, passes.project, {
      velocity: velocity.current.texture,
      pressure: pressure.current.texture,
      share: 1 - 0.85 * wind,
    });
    advance(density, passes.density, {
      dt,
      velocity: velocity.current.texture,
      density: density.current.texture,
      pointer,
      lastPointer,
      amount,
      refill,
      wipe,
    });
  }

  /** Resize the page canvas. The smoke itself restarts only when the shape changes. */
  function resize(width: number, height: number) {
    canvas.width = width;
    canvas.height = height;
    const aspect = width / height;
    if (fields && Math.abs(fields.aspect - aspect) < 0.05) return;
    if (fields) release(fields);
    const shape = aspect > 1 ? "landscape" : "portrait";
    const flow = [Math.round(FLOW_ROWS[shape] * aspect), FLOW_ROWS[shape]] as const;
    const smoke = [Math.round(DENSITY_ROWS[shape] * aspect), DENSITY_ROWS[shape]] as const;
    fields = {
      aspect,
      velocity: createField(gl.RG16F, ...flow),
      pressure: createField(gl.R16F, ...flow),
      divergence: createTarget(gl.R16F, ...flow),
      density: createField(gl.R16F, ...smoke),
    };
    for (let i = 0; i < WARM_UP_STEPS; i++) step({ ...STILL, dt: 0.05, amount: 1, refill: 40 });
  }

  function setBackdrop(source: HTMLCanvasElement) {
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, backdrop);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, gl.RGBA, gl.UNSIGNED_BYTE, source);
    gl.generateMipmap(gl.TEXTURE_2D);
    backdropLevels = Math.log2(Math.max(source.width, source.height));
  }

  function render(brightness: number) {
    if (!fields) return;
    const density = fields.density.current;
    const values = { density: density.texture, backdrop, backdropLevels, brightness };
    draw(passes.composite, null, values, density);
  }

  return { resize, setBackdrop, step, render };
}
