// Picks the wasm package: webgpu/ (small) where the browser has a WebGPU
// adapter, full/ (WebGPU and WebGL2) everywhere else.
export async function loadGesto(pkgBase) {
  let kind = 'full';
  if (globalThis.navigator?.gpu) {
    try {
      if (await navigator.gpu.requestAdapter()) kind = 'webgpu';
    } catch {
      // no adapter: WebGL2
    }
  }
  const mod = await import(`${pkgBase}${kind}/gesto_web.js`);
  await mod.default();
  return { mod, kind };
}
