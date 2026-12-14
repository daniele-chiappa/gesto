// The «Corpo» tab: the build of the body the exercise is shown on. The
// preset (Uomo, Donna) is the header's menu; here a height, a weight and a
// muscle reshape it (gesto_core::shape, from the preset's grid of builds,
// fetched the first time one is needed). The person's build can stand in
// for every exercise's (kept in this browser when it may keep things), or
// be written into the block (`build:`), for a note that is the person's
// own; the library's notes keep none.

import { createPhotoWizard } from './photo.js';

const KEY = 'gesto.build';
/** The person's skin from their photos: IndexedDB, this browser only. */
const SKIN_DB = 'gesto';
const SKIN_STORE = 'skin';

function skinDb() {
  return new Promise((done, fail) => {
    const req = indexedDB.open(SKIN_DB, 1);
    req.onupgradeneeded = () => req.result.createObjectStore(SKIN_STORE);
    req.onsuccess = () => done(req.result);
    req.onerror = () => fail(req.error);
  });
}

async function skinDo(mode, fn) {
  const db = await skinDb();
  try {
    return await new Promise((done, fail) => {
      const tx = db.transaction(SKIN_STORE, mode);
      const req = fn(tx.objectStore(SKIN_STORE));
      tx.oncomplete = () => done(req?.result);
      tx.onerror = () => fail(tx.error);
    });
  } finally {
    db.close();
  }
}
const MUSCLE = [[0.2, 'poca'], [0.4, 'sotto la media'], [0.6, 'media'], [0.8, 'sopra la media'], [1.01, 'molta']];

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

/**
 * ctx: { state, $, fmt, stored(key), store(key, value), loadShapes(), apply(),
 *        text(), change(op) or null (no editor), base (the package's URL),
 *        host (inside gosidian: the skin is not kept) }
 */
export function createBodyPane(ctx) {
  const { state, $, fmt } = ctx;
  const viewer = () => state.viewer;
  /** The person's build: values and whether it stands in for the blocks'. */
  let saved = null;
  try {
    saved = JSON.parse(ctx.stored(KEY) || 'null');
  } catch {
    saved = null;
  }
  const mine = {
    on: !!saved?.on,
    height: saved?.height ?? null,
    weight: saved?.weight ?? null,
    muscle: saved?.muscle ?? null,
    /** The proportions from the photos (gesto_core::shape::LOCALS). */
    shape: saved?.shape && typeof saved.shape === 'object' ? saved.shape : null,
  };
  /** The skin from the photos, when this browser keeps one: { preset, size, rgba }. */
  let skin = null;
  let report = null;
  let ready = false;
  let timer = 0;

  const fields = {
    height: field('Altezza', 'cm', 120, 220, 1),
    weight: field('Peso', 'kg', 30, 160, 1),
    muscle: field('Muscolatura', '', 0, 100, 1),
  };
  const muscleWord = el('span', { class: 'unit' });
  fields.muscle.row.querySelector('.unit').replaceWith(muscleWord);
  const reach = el('p', { class: 'hint', 'aria-live': 'polite' });
  const now = el('p', { class: 'body-now' });
  const useBox = el('input', { type: 'checkbox', id: 'body-mine' });
  const write = el('button', { type: 'button', text: 'Scrivi nella nota', title: 'Mette questa corporatura nel blocco (`build:`): per un esercizio solo tuo, non per quelli della libreria' });
  const remove = el('button', { type: 'button', text: 'Togli dalla nota' });
  const fromPhotos = el('button', { type: 'button', text: 'Dalle foto…', title: 'Altezza, peso, muscolatura e proporzioni da tre foto, nel browser' });
  const photoNote = el('p', { class: 'hint' });
  const forget = el('button', { type: 'button', class: 'small', text: 'Togli le proporzioni delle foto' });
  let wizard = null;

  $('pane-body').replaceChildren(
    el('p', { class: 'hint', text: 'Il corpo su cui si vede l\'esercizio: il preset (Uomo o Donna, in alto) con la corporatura che scegli qui.' }),
    now,
    el('div', { class: 'build' }, fields.height.row, fields.weight.row, fields.muscle.row),
    reach,
    el('label', { class: 'body-use', for: 'body-mine' }, useBox, ' Usa questa corporatura per tutti gli esercizi'),
    ctx.change && el('div', { class: 'row' }, write, remove),
    el('div', { class: 'row' }, fromPhotos, forget),
    photoNote,
  );

  function field(label, unit, min, max, step) {
    const id = `build-${label.toLowerCase()}`;
    const range = el('input', { type: 'range', id, min, max, step });
    const num = el('input', { type: 'number', min, max, step, 'aria-label': `${label}${unit ? `, ${unit}` : ''}` });
    const row = el('div', { class: 'dof' }, el('label', { for: id, text: label }), range, num, el('span', { class: 'unit', text: unit }));
    range.addEventListener('input', () => {
      num.value = range.value;
      edited(false);
    });
    range.addEventListener('change', () => edited(true));
    num.addEventListener('change', () => {
      range.value = num.value;
      edited(true);
    });
    return {
      row,
      get value() {
        return Number(num.value);
      },
      set value(v) {
        range.value = num.value = String(Math.round(v));
      },
    };
  }

  /** The fields as a build (metres, kilograms, 0..1), with the photos' proportions. */
  function values() {
    const b = { height: fields.height.value / 100, weight: fields.weight.value, muscle: fields.muscle.value / 100 };
    if (mine.shape) b.shape = mine.shape;
    return b;
  }

  function words(m) {
    return MUSCLE.find(([top]) => m < top)[1];
  }

  /** The reach of the build in the fields, worked out without showing it. */
  function showReach() {
    if (!ready) return;
    const b = values();
    muscleWord.textContent = words(b.muscle);
    let f;
    try {
      f = JSON.parse(viewer().fit_build(JSON.stringify(b)));
    } catch (e) {
      reach.textContent = String(e);
      return;
    }
    const kg = (x) => fmt(x, 0);
    const bits = [`A ${fmt(b.height, 2)} m con questa muscolatura il peso va da ${kg(f.kg_range[0])} a ${kg(f.kg_range[1])} kg.`];
    for (const n of f.notes) {
      if (n.at === 'build.muscle') bits.push(`Per ${kg(b.weight)} kg la muscolatura diventa ${fmt(f.muscle * 100, 0)} (${words(f.muscle)}).`);
      else if (n.at === 'build.weight') bits.push(`${kg(b.weight)} kg sono fuori portata: il corpo pesa ${kg(f.kg)} kg.`);
      else if (n.at === 'build.height') bits.push(`L'altezza va da ${fmt(f.height_range[0], 2)} a ${fmt(f.height_range[1], 2)} m.`);
    }
    reach.textContent = bits.join(' ');
  }

  function edited(done) {
    clearTimeout(timer);
    timer = setTimeout(showReach, 120);
    if (!done) return;
    Object.assign(mine, values());
    keep();
    if (mine.on) {
      viewer().set_mine(JSON.stringify(values()));
      ctx.apply();
    }
  }

  function keep() {
    ctx.store(KEY, JSON.stringify(mine));
  }

  useBox.addEventListener('change', () => {
    mine.on = useBox.checked;
    Object.assign(mine, values());
    keep();
    viewer().set_mine(mine.on ? JSON.stringify(values()) : '');
    paintSkin();
    ctx.apply();
  });

  /** The skin on the body: the person's own body, of the preset the photos fitted. */
  function paintSkin() {
    const v = viewer();
    if (!v) return;
    if (mine.on && skin && skin.preset === state.body) v.set_skin(skin.rgba, skin.size);
    else v.set_skin(new Uint8Array(0), 0);
  }

  function showPhotoState() {
    forget.hidden = !mine.shape;
    const n = mine.shape ? Object.keys(mine.shape).length : 0;
    photoNote.textContent = mine.shape
      ? `Proporzioni dalle foto: ${n} misure${skin ? `, pelle dalle foto (corpo ${skin.preset === 'female' ? 'Donna' : 'Uomo'}, solo in questo browser)` : ''}.`
      : '';
  }

  if (!ctx.host && typeof indexedDB !== 'undefined') {
    skinDo('readonly', (st) => st.get('mine'))
      .then((s) => {
        if (s && s.rgba && s.size) {
          skin = { preset: s.preset, size: s.size, rgba: new Uint8Array(s.rgba) };
          paintSkin();
          showPhotoState();
        }
      })
      .catch(() => {});
  }

  async function keepSkin(s) {
    skin = s;
    if (ctx.host || typeof indexedDB === 'undefined') return;
    try {
      if (s) await skinDo('readwrite', (st) => st.put({ preset: s.preset, size: s.size, rgba: s.rgba }, 'mine'));
      else await skinDo('readwrite', (st) => st.delete('mine'));
    } catch {
      // storage off: the skin lasts the page
    }
  }

  fromPhotos.addEventListener('click', () => {
    wizard ??= createPhotoWizard({
      state, $, fmt, base: ctx.base, host: ctx.host, change: ctx.change,
      use: (build, s) => {
        mine.on = true;
        mine.height = build.height;
        mine.weight = build.weight;
        mine.muscle = build.muscle;
        mine.shape = build.shape && Object.keys(build.shape).length ? build.shape : null;
        fields.height.value = build.height * 100;
        fields.weight.value = build.weight;
        fields.muscle.value = build.muscle * 100;
        useBox.checked = true;
        keep();
        showReach();
        keepSkin(s).finally(() => {
          viewer().set_mine(JSON.stringify(values()));
          paintSkin();
          showPhotoState();
          ctx.apply();
        });
      },
    });
    if (window.__gesto) window.__gesto.photo = wizard;
    const b = ready ? values() : null;
    wizard.open(mine.height ?? b?.height, mine.weight ?? null);
  });
  forget.addEventListener('click', () => {
    mine.shape = null;
    keep();
    showReach();
    keepSkin(null).finally(() => {
      paintSkin();
      showPhotoState();
      if (mine.on) {
        viewer().set_mine(JSON.stringify(values()));
        ctx.apply();
      }
    });
  });
  write.addEventListener('click', () => ctx.change({ op: 'build', value: values() }));
  remove.addEventListener('click', () => ctx.change({ op: 'build' }));

  /** The block's build, if it writes one. */
  function blockBuild() {
    try {
      const o = JSON.parse(viewer().outline(ctx.text()));
      return o.error ? null : o.build || null;
    } catch {
      return null;
    }
  }

  function renderNow() {
    const block = blockBuild();
    remove.hidden = !block;
    const who = mine.on ? 'la tua corporatura' : block ? 'la corporatura scritta nella nota' : `il preset ${state.body === 'female' ? 'Donna' : 'Uomo'}`;
    const size = report?.body_m ? `: ${fmt(report.body_m, 2)} m, ${fmt(report.body_kg, 0)} kg` : '';
    now.textContent = `Adesso: ${who}${size}.`;
  }

  /** The fields' first values: the person's, else the block's, else the preset's. */
  async function start() {
    await ctx.loadShapes();
    const block = blockBuild();
    const base = JSON.parse(viewer().fit_build('{}'));
    const from = mine.height ? mine : block ? { ...base, ...block, height: block.height ?? base.height_m, weight: block.weight ?? base.kg } : { height: base.height_m, weight: base.kg, muscle: base.muscle };
    fields.height.value = from.height * 100;
    fields.weight.value = from.weight;
    fields.muscle.value = (from.muscle ?? base.muscle) * 100;
    ready = true;
    showReach();
  }

  showPhotoState();

  return {
    /** The person's build, when it stands in for the blocks' (JSON, or ''). */
    get mine() {
      if (!mine.on || !mine.height) return '';
      const b = { height: mine.height, weight: mine.weight, muscle: mine.muscle };
      if (mine.shape) b.shape = mine.shape;
      return JSON.stringify(b);
    },
    /** A new viewer (another preset): the skin again, if it is its. */
    viewerCreated() {
      paintSkin();
    },
    /** The tab opened: the fields need the grid of builds. */
    shown() {
      if (!ready) start().catch((e) => {
        reach.textContent = `Le corporature non si caricano: ${e.message || e}`;
      });
      renderNow();
    },
    /** After every load. */
    loaded(r) {
      report = r;
      useBox.checked = mine.on;
      renderNow();
    },
    /** Another preset: its grid, its reach. */
    reset() {
      ready = false;
      if (!$('pane-body').hidden) this.shown();
    },
  };
}
