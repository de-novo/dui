(async () => {
  const gl = document.querySelector("canvas").getContext("webgl2");
  const info = gl?.getExtension("WEBGL_debug_renderer_info");
  let frames = 0; const start = performance.now();
  await new Promise((done) => { const step = () => { frames++;
    if (gl) { gl.clearColor(Math.random(), 0, 0, 1); gl.clear(gl.COLOR_BUFFER_BIT); }
    performance.now() - start < 5000 ? requestAnimationFrame(step) : done(); }; requestAnimationFrame(step); setTimeout(done, 9000); });
  const adapter = await navigator.gpu?.requestAdapter().catch(String);
  return { frames, ms: Math.round(performance.now() - start), visible: document.visibilityState, focus: document.hasFocus(),
    size: [innerWidth, innerHeight, devicePixelRatio], gl: info ? gl.getParameter(info.UNMASKED_RENDERER_WEBGL) : String(gl),
    gpu: String(adapter), secure: isSecureContext, agent: navigator.userAgent };
})()
