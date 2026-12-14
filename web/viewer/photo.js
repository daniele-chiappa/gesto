// The photo wizard: a person's build from three photos (front, side, back).
// MediaPipe (vendor/mediapipe, in this page) finds the person and their
// landmarks; gesto_core::photo fits the preset's body to them, step by step
// between frames; the result is a build with its measures and, where the
// page may keep things, the skin from the photos. Nothing leaves the page:
// the photos are read here and dropped when the wizard closes.

const KINDS = [
  ['front', 'Di fronte', true],
  ['side', 'Di lato', true],
  ['back', 'Di spalle', false],
];
/** The long side the photos are brought to. */
const LONG_SIDE = 1280;
/** The skin's texture: this many texels a side. */
const SKIN_SIZE = 1024;
const MEASURES = [
  ['height', 'Altezza', 'cm', 100],
  ['kg', 'Peso', 'kg', 1],
  ['neck', 'Collo', 'cm', 100],
  ['chest', 'Torace', 'cm', 100],
  ['waist', 'Vita', 'cm', 100],
  ['hips', 'Fianchi', 'cm', 100],
  ['thigh', 'Coscia', 'cm', 100],
  ['calf', 'Polpaccio', 'cm', 100],
  ['upperarm', 'Braccio', 'cm', 100],
];

function el(tag, attrs = {}, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (v === undefined || v === null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k === 'text') e.textContent = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v === true ? '' : String(v));
  }
  for (const k of kids.flat()) if (k) e.append(k);
  return e;
}

/** The 35 mm-equivalent focal length a JPEG's EXIF gives, or 0. */
export function exifFocal35(buf) {
  const d = new DataView(buf);
  if (d.byteLength < 4 || d.getUint16(0) !== 0xffd8) return 0;
  let at = 2;
  while (at + 4 <= d.byteLength) {
    const marker = d.getUint16(at);
    const len = d.getUint16(at + 2);
    if (marker === 0xffe1 && d.getUint32(at + 4) === 0x45786966) return tiffFocal(d, at + 10, len - 8);
    if ((marker & 0xff00) !== 0xff00 || marker === 0xffda) break;
    at += 2 + len;
  }
  return 0;
}

function tiffFocal(d, base, len) {
  if (len < 8 || base + 8 > d.byteLength) return 0;
  const le = d.getUint16(base) === 0x4949;
  const u16 = (o) => d.getUint16(base + o, le);
  const u32 = (o) => d.getUint32(base + o, le);
  const find = (ifd, tag) => {
    if (ifd + 2 > len) return -1;
    const n = u16(ifd);
    for (let i = 0; i < n; i++) {
      const e = ifd + 2 + i * 12;
      if (e + 12 > len) return -1;
      if (u16(e) === tag) return e;
    }
    return -1;
  };
  const exif = find(u32(4), 0x8769);
  if (exif < 0) return 0;
  const f = find(u32(exif + 8), 0xa405);
  return f < 0 ? 0 : u16(f + 8);
}

/**
 * ctx: { state, $, fmt, base (the package's URL), host (inside gosidian),
 *        use(build, skin), change(op) or null }
 */
export function createPhotoWizard(ctx) {
  const { state, fmt } = ctx;
  let landmarker = null;
  let wizard = null;
  /** Each kind's photo: its canvas, mask, landmarks, focal length. */
  const photos = {};
  let result = null;
  let skin = null;
  let running = false;

  const slots = {};
  const heightIn = el('input', { type: 'number', min: 120, max: 220, step: 1, id: 'photo-height', required: true });
  const weightIn = el('input', { type: 'number', min: 30, max: 200, step: 0.1, id: 'photo-weight' });
  const status = el('p', { class: 'hint', 'aria-live': 'polite' });
  const progress = el('progress', { max: 1, value: 0, hidden: true });
  const go = el('button', { type: 'button', class: 'primary', text: 'Calcola', disabled: true });
  const results = el('div', { class: 'photo-results', hidden: true });
  const use = el('button', { type: 'button', class: 'primary', text: 'Usa questo corpo' });
  const write = el('button', { type: 'button', text: 'Scrivi nella nota', title: 'Mette nel blocco (`build:`) le misure trovate: solo i numeri, non le foto' });
  const close = el('button', { type: 'button', text: 'Chiudi' });

  for (const [kind, label, needed] of KINDS) {
    const input = el('input', { type: 'file', accept: 'image/jpeg,image/png,image/webp', id: `photo-${kind}`, class: 'photo-file' });
    const canvas = el('canvas', { class: 'photo-thumb', width: 150, height: 200, 'aria-label': label });
    const note = el('span', { class: 'hint' });
    const slot = el('div', { class: 'photo-slot' },
      el('label', { for: `photo-${kind}`, text: needed ? `${label} *` : `${label} (facoltativa)` }),
      canvas, input, note);
    input.addEventListener('change', () => input.files[0] && read(kind, input.files[0]));
    slots[kind] = { input, canvas, note, slot };
  }

  const dialog = el('dialog', { id: 'photo-wizard', 'aria-labelledby': 'photo-title' },
    el('h2', { id: 'photo-title', text: 'Il tuo corpo dalle foto' }),
    el('details', { open: true },
      el('summary', { text: 'Come fare le foto' }),
      el('ul', { class: 'hint' },
        el('li', { text: 'In piedi, a figura intera, testa e piedi dentro la foto: di fronte, di lato e (se puoi) di spalle.' }),
        el('li', { text: 'Indumenti aderenti (costume, intimo sportivo), capelli raccolti, scalzi.' }),
        el('li', { text: 'Braccia un po\' staccate dal corpo, piedi alla larghezza dei fianchi; di lato, le braccia lungo i fianchi.' }),
        el('li', { text: 'Il telefono all\'altezza della vita, dritto, a 2–3 metri; niente zoom né grandangolo. Davanti a una parete chiara, con buona luce.' }),
      ),
      el('p', { class: 'hint', text: 'Le foto restano in questo browser: non vengono inviate né salvate da nessuna parte.' }),
    ),
    el('div', { class: 'photo-slots' }, Object.values(slots).map((s) => s.slot)),
    el('div', { class: 'photo-fields' },
      el('label', { for: 'photo-height', text: 'Altezza *' }), heightIn, el('span', { class: 'unit', text: 'cm' }),
      el('label', { for: 'photo-weight', text: 'Peso' }), weightIn, el('span', { class: 'unit', text: 'kg' }),
    ),
    el('p', { class: 'hint', text: 'L\'altezza serve a dare la scala; il peso, se lo sai, rende più giuste le misure.' }),
    el('div', { class: 'row' }, go, progress),
    status,
    results,
    el('div', { class: 'row photo-actions' }, use, ctx.change && write, close),
  );
  document.body.append(dialog);

  function ready() {
    const h = Number(heightIn.value);
    go.disabled = running || !(photos.front && photos.side) || !(h >= 120 && h <= 220);
    use.disabled = write.disabled = running || !result;
  }
  heightIn.addEventListener('input', ready);

  /** MediaPipe's pose landmarker, loaded the first time a photo comes. */
  async function poseLandmarker() {
    if (landmarker) return landmarker;
    status.textContent = 'Carico il riconoscimento della persona (circa 45 MB, solo la prima volta)…';
    const at = (p) => new URL(`vendor/mediapipe/${p}`, ctx.base).href;
    const vision = await import(at('vision_bundle.mjs'));
    landmarker = await vision.PoseLandmarker.createFromOptions(
      { wasmLoaderPath: at('wasm/vision_wasm_internal.js'), wasmBinaryPath: at('wasm/vision_wasm_internal.wasm') },
      {
        baseOptions: { modelAssetPath: at('pose_landmarker.task'), delegate: 'CPU' },
        runningMode: 'IMAGE',
        numPoses: 1,
        outputSegmentationMasks: true,
      },
    );
    return landmarker;
  }

  /** A photo chosen: brought to size, the person found in it. */
  async function read(kind, file) {
    const s = slots[kind];
    s.note.textContent = 'Analizzo…';
    delete photos[kind];
    result = null;
    results.hidden = true;
    ready();
    try {
      const buf = await file.arrayBuffer();
      const f35 = exifFocal35(buf);
      const bitmap = await createImageBitmap(new Blob([buf]), { imageOrientation: 'from-image' });
      const k = Math.min(1, LONG_SIDE / Math.max(bitmap.width, bitmap.height));
      const w = Math.round(bitmap.width * k);
      const h = Math.round(bitmap.height * k);
      const canvas = new OffscreenCanvas(w, h);
      const g = canvas.getContext('2d', { willReadFrequently: true });
      g.drawImage(bitmap, 0, 0, w, h);
      bitmap.close();
      const lm = await poseLandmarker();
      const found = lm.detect(canvas);
      const marks = found.landmarks?.[0];
      const maskObj = found.segmentationMasks?.[0];
      if (!marks || !maskObj) {
        maskObj?.close();
        throw new Error('nessuna persona trovata in questa foto');
      }
      const soft = maskObj.getAsFloat32Array();
      const mask = new Uint8Array(w * h);
      // The person's box, for the thumbnail.
      let [x0, y0, x1, y1] = [w, h, 0, 0];
      for (let i = 0; i < mask.length; i++) {
        mask[i] = Math.round(Math.min(1, Math.max(0, soft[i])) * 255);
        if (mask[i] >= 128) {
          const x = i % w;
          const y = (i - x) / w;
          if (x < x0) x0 = x;
          if (x > x1) x1 = x;
          if (y < y0) y0 = y;
          if (y > y1) y1 = y;
        }
      }
      maskObj.close();
      if (y1 - y0 < h * 0.2) throw new Error('la persona trovata è troppo piccola: avvicinati o inquadra la figura intera');
      const landmarks = new Float32Array(33 * 3);
      marks.forEach((p, i) => {
        landmarks[i * 3] = p.x * w;
        landmarks[i * 3 + 1] = p.y * h;
        landmarks[i * 3 + 2] = p.visibility ?? 1;
      });
      const rgba = new Uint8Array(g.getImageData(0, 0, w, h).data.buffer);
      // The focal length in these pixels: the 35 mm one's diagonal rule.
      const focal = f35 > 0 ? (f35 / 43.2666) * Math.hypot(w, h) : 0;
      const m = (y1 - y0) * 0.08;
      const box = [Math.max(0, x0 - m), Math.max(0, y0 - m), Math.min(w, x1 + m), Math.min(h, y1 + m)];
      photos[kind] = { w, h, canvas, mask, landmarks, rgba, focal, box };
      s.note.textContent = f35 ? `${w}×${h}, ${f35} mm` : `${w}×${h}, focale non indicata (26 mm)`;
      status.textContent = '';
      draw(kind);
    } catch (e) {
      s.note.textContent = `Non va: ${e.message || e}`;
    }
    ready();
  }

  /** A photo's thumbnail: the photo, the person found, the body fitted. */
  function draw(kind, outline) {
    const p = photos[kind];
    const c = slots[kind].canvas;
    const [bx0, by0, bx1, by1] = p.box;
    const k = Math.min(c.width / (bx1 - bx0), c.height / (by1 - by0));
    const g = c.getContext('2d');
    g.clearRect(0, 0, c.width, c.height);
    g.save();
    g.translate((c.width - (bx1 - bx0) * k) / 2, (c.height - (by1 - by0) * k) / 2);
    g.scale(k, k);
    g.translate(-bx0, -by0);
    g.drawImage(p.canvas, 0, 0);
    g.fillStyle = '#e8a33a';
    for (let i = 0; i < 33; i++) {
      if (p.landmarks[i * 3 + 2] < 0.5) continue;
      g.beginPath();
      g.arc(p.landmarks[i * 3], p.landmarks[i * 3 + 1], 2.5 / k, 0, 7);
      g.fill();
    }
    if (outline) {
      g.fillStyle = '#5bc0eb';
      for (const [x, y] of outline) g.fillRect(x - 0.8 / k, y - 0.8 / k, 1.6 / k, 1.6 / k);
    }
    g.restore();
  }

  async function assets() {
    const get = (p) => fetch(new URL(p, ctx.base)).then((r) => {
      if (!r.ok) throw new Error(`${p}: HTTP ${r.status}`);
      return r.arrayBuffer();
    });
    const [glb, grid] = await Promise.all([get(`assets/anny/anny-${state.body}.glb`), get(`assets/anny/anny-${state.body}-shapes.bin`)]);
    return new state.mod.PhotoWizard(new Uint8Array(glb), new Uint8Array(grid));
  }

  go.addEventListener('click', async () => {
    running = true;
    ready();
    results.hidden = true;
    progress.hidden = false;
    progress.value = 0;
    status.textContent = 'Cerco il corpo che si adatta alle foto…';
    try {
      wizard?.free();
      wizard = await assets();
      const kinds = KINDS.map(([k]) => k).filter((k) => photos[k]);
      for (const k of kinds) {
        const p = photos[k];
        wizard.add_photo(k, p.w, p.h, p.focal, p.landmarks, p.mask, p.rgba);
      }
      const weight = Number(weightIn.value) || 0;
      wizard.start(Number(heightIn.value) / 100, weight);
      const started = performance.now();
      await new Promise((done, fail) => {
        const tick = () => {
          try {
            const end = performance.now() + 40;
            let more = true;
            while (more && performance.now() < end) more = wizard.step();
            progress.value = wizard.progress();
            if (more) setTimeout(tick, 0);
            else done();
          } catch (e) {
            fail(e);
          }
        };
        tick();
      });
      result = JSON.parse(wizard.result());
      status.textContent = 'Preparo la pelle dalle foto…';
      await new Promise((r) => setTimeout(r, 0));
      skin = { preset: state.body, size: SKIN_SIZE, rgba: wizard.texture(SKIN_SIZE) };
      status.textContent = `Fatto in ${fmt((performance.now() - started) / 1000, 0)} s.`;
      kinds.forEach((k, i) => draw(k, result.views[i].outline));
      show();
    } catch (e) {
      status.textContent = `Il calcolo non è riuscito: ${e.message || e}`;
    }
    progress.hidden = true;
    running = false;
    ready();
  });

  /** The measures found, a column for the person's own, how well it fits. */
  function show() {
    const m = result.measures;
    const rows = MEASURES.map(([key, label, unit, k]) => {
      const mine = el('input', { type: 'number', step: 0.5, class: 'photo-mine', 'aria-label': `${label} misurato, ${unit}` });
      const diff = el('td', { class: 'diff' });
      mine.addEventListener('input', () => {
        const v = Number(mine.value);
        diff.textContent = v ? `${m[key] * k - v > 0 ? '+' : ''}${fmt(m[key] * k - v, 1)}` : '';
      });
      return el('tr', {}, el('th', { text: label }), el('td', { text: `${fmt(m[key] * k, key === 'height' ? 0 : 1)} ${unit}` }), el('td', {}, mine), diff);
    });
    const fits = result.views.map((v) => {
      const name = KINDS.find(([k]) => k === v.kind)[1].toLowerCase();
      const good = v.iou >= 0.9 ? 'buona' : v.iou >= 0.8 ? 'discreta' : 'scarsa';
      return `${name}: ${good} (${fmt(v.iou * 100, 0)}%, ${fmt(v.edge_mm / 10, 1)} cm)`;
    });
    const notes = result.notes.map(([at, msg]) => {
      const kind = KINDS.find(([k]) => at === `photo.${k}`);
      if (kind) return el('li', { text: `Foto «${kind[1].toLowerCase()}»: i punti del corpo trovati non tornano con la sagoma, quindi conta solo la sagoma. Se puoi, rifalla seguendo le indicazioni.` });
      if (at === 'build.height') return el('li', { text: `L'altezza indicata è fuori dalla portata del corpo: ${fmt(m.height * 100, 0)} cm.` });
      return el('li', { text: msg });
    });
    results.replaceChildren(
      el('table', { class: 'photo-table' },
        el('thead', {}, el('tr', {}, el('th', {}), el('th', { text: 'Trovato' }), el('th', { text: 'Le tue misure' }), el('th', { text: 'Diff.' }))),
        el('tbody', {}, rows)),
      el('p', { class: 'hint', text: `Come il corpo copre la persona, foto per foto: ${fits.join('; ')}. Le circonferenze sono stimate: con il metro da sarta, a pelle, puoi confrontarle qui.` }),
      notes.length ? el('ul', { class: 'hint' }, notes) : null,
    );
    results.hidden = false;
  }

  use.addEventListener('click', () => {
    if (!result) return;
    ctx.use(result.build, ctx.host ? null : skin);
    dialog.close();
  });
  write.addEventListener('click', () => {
    if (!result) return;
    ctx.change({ op: 'build', value: result.build });
    dialog.close();
  });
  close.addEventListener('click', () => dialog.close());
  dialog.addEventListener('close', () => {
    // The photos go with the wizard.
    for (const k of Object.keys(photos)) delete photos[k];
    for (const s of Object.values(slots)) {
      s.input.value = '';
      s.note.textContent = '';
      s.canvas.getContext('2d').clearRect(0, 0, s.canvas.width, s.canvas.height);
    }
    wizard?.free();
    wizard = null;
    result = null;
    skin = null;
    results.hidden = true;
    status.textContent = '';
    ready();
  });

  return {
    open(height, weight) {
      if (height) heightIn.value = String(Math.round(height * 100));
      if (weight) weightIn.value = String(Math.round(weight * 10) / 10);
      ready();
      dialog.showModal();
    },
    /** For the browser checks: the result shown, or null. */
    get result() {
      return result;
    },
    /** For the browser checks: what MediaPipe found in each photo. */
    found(kind) {
      const p = photos[kind];
      if (!p) return null;
      let bin = '';
      for (let i = 0; i < p.mask.length; i += 0x8000) bin += String.fromCharCode(...p.mask.subarray(i, i + 0x8000));
      return { w: p.w, h: p.h, focal: p.focal, landmarks: Array.from(p.landmarks), mask: btoa(bin) };
    },
  };
}
