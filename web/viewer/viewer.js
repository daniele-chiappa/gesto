// Gesto's minimal viewer: an exercise's text on the right, the body that
// performs it on the left, the validation report and the muscles at work.
// Layout of the served package: app/ (this page), pkg/, assets/, examples/.
// In gosidian's window (?host=gosidian&origin=…) it edits the note's
// ```gesto block through the bridge block/1 (gosidian docs/plugins.md);
// with view=inline, inside the note, it plays the block in a loop, read-only;
// gosidian's bar under the frame opens the editor.
// Elsewhere the page is the pose editor too (editor.js).
import { loadGesto } from '../loader.js';
import { createEditor } from './editor.js';
import { createBodyPane } from './body.js';

const params = new URLSearchParams(location.search);
const BRIDGE = 'block/1';
/** gosidian's origin, when a window of it frames the page. */
const HOST = params.get('host') === 'gosidian' && window.parent !== window ? params.get('origin') || '' : '';
/** Inside a note: the body alone, read-only. */
const INLINE = !!HOST && params.get('view') === 'inline';
const BASE = new URL('../', import.meta.url);
const EXAMPLES = {
  squat: 'Squat a corpo libero',
  pushup: 'Piegamenti sulle braccia',
  lunge: 'Affondo, mani sui fianchi',
  'curl-manubri': 'Curl con manubri',
  'goblet-squat': 'Squat goblet con kettlebell',
  'panca-manubri': 'Distensioni su panca con manubri',
  'rematore-elastico': 'Rematore con elastico',
  'rematore-trx': 'Rematore alle cinghie (TRX)',
  trazioni: 'Trazioni alla sbarra',
  plank: 'Plank sul tappetino',
};
const $ = (id) => document.getElementById(id);
const fmt = (n, d = 1) => n.toLocaleString('it-IT', { minimumFractionDigits: d, maximumFractionDigits: d });
const esc = (s) => String(s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);

// The effort colours' names (crates/gesto-render: the colours themselves
// come from there, effort_colour). Red unless chosen otherwise; the choice
// stays in this browser, as the body's view does.
const PALETTES = ['red', 'amber', 'blue', 'purple', 'green'];
const stored = (key) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null; // storage off (a sandboxed frame): the default
  }
};
const store = (key, value) => {
  try {
    localStorage.setItem(key, value);
  } catch {
    // storage off: the choice lasts the page
  }
};
const firstPalette = [params.get('palette'), stored('gesto.palette')].find((p) => PALETTES.includes(p)) || 'red';
const firstView = [params.get('look'), stored('gesto.look')].find((v) => v === 'skin' || v === 'muscles') || 'skin';
const state = {
  viewer: null, mod: null, playing: true, t: 0, last: 0, rep: 0, catalogue: null, body: params.get('body') || 'male',
  palette: firstPalette, look: firstView,
  /** The muscle picked out: hovered in the legend or the report, or pinned by a click. */
  hover: '', pinned: '',
};
/** The pose editor (not inside a note). */
let editor = null;
/** The «Corpo» tab (not in the note's inline view). */
let bodyPane = null;

/** The preset's grid of builds, fetched once a build is first needed. */
const shapes = {};
async function loadShapes() {
  const body = state.body;
  shapes[body] ??= fetch(new URL(`assets/anny/anny-${body}-shapes.bin`, BASE)).then((r) => {
    if (!r.ok) throw new Error(`HTTP ${r.status}`);
    return r.arrayBuffer();
  });
  let buf;
  try {
    buf = await shapes[body];
  } catch (e) {
    delete shapes[body];
    throw e;
  }
  if (body === state.body && state.viewer) state.viewer.set_shapes(new Uint8Array(buf));
}

function setPalette(name) {
  state.palette = PALETTES.includes(name) ? name : 'red';
  state.viewer?.set_palette(state.palette);
  paintScale();
}

/** The meters' and the legend's colours, the renderer's own. */
function paintScale() {
  if (!state.mod) return;
  const colour = (a) => state.mod.effort_colour(state.palette, a, state.look === 'muscles');
  document.documentElement.style.setProperty('--effort-light', colour(0.6));
  document.documentElement.style.setProperty('--effort-full', colour(1));
  for (const li of $('ramp').children) li.firstElementChild.style.background = colour(Number(li.dataset.a));
}

// The theme: gosidian's (the bridge's `theme`), else ?theme=, else the
// system's. The body's backdrop follows it.
const lightQuery = matchMedia('(prefers-color-scheme: light)');
let hostTheme = '';
function applyTheme() {
  const asked = params.get('theme');
  const theme = hostTheme || (asked === 'light' || asked === 'dark' ? asked : lightQuery.matches ? 'light' : 'dark');
  document.documentElement.dataset.theme = theme;
  state.theme = theme;
  state.viewer?.set_theme(theme === 'light');
}
function themeFrom(d) {
  if ((d.theme === 'light' || d.theme === 'dark') && d.theme !== hostTheme) {
    hostTheme = d.theme;
    applyTheme();
  }
}
lightQuery.addEventListener('change', applyTheme);
applyTheme();

/** Skin (only the muscles at work show) or muscles (all, outlined). */
function setLook(look) {
  state.look = look === 'muscles' ? 'muscles' : 'skin';
  state.viewer?.set_muscle_view(state.look === 'muscles');
  $('view-skin').setAttribute('aria-pressed', String(state.look === 'skin'));
  $('view-muscles').setAttribute('aria-pressed', String(state.look === 'muscles'));
  paintScale();
}

/** Picks a muscle out on the body and draws its curve on the timeline. */
function pick() {
  const key = state.hover || state.pinned;
  if (key === state.picked) return;
  state.picked = key;
  state.viewer?.set_pick(key);
  for (const el of document.querySelectorAll('#now li, #report .muscle[data-key]')) el.classList.toggle('picked', el.dataset.key === key);
  drawCurve();
}

function drawCurve() {
  const svg = $('curve');
  const values = state.picked && state.viewer && !INLINE ? state.viewer.curve(state.picked) : [];
  // An SVG element has no `hidden` property: the attribute.
  svg.toggleAttribute('hidden', !values.length);
  if (!values.length) return;
  // The curve runs the repetition, 0 at the bottom of the timeline, 1 at
  // its top; the last moment is the first again.
  const n = values.length;
  const pts = [...values, values[0]].map((v, i) => `${(i / n).toFixed(4)},${(1 - Math.min(v, 1)).toFixed(3)}`);
  svg.firstElementChild.setAttribute('points', pts.join(' '));
}

// The legend's list: the muscles at work at this moment, a few times a second.
let nowShown = '';
function legendNow() {
  if (!state.viewer || INLINE) return;
  const list = JSON.parse(state.viewer.muscles_now()).slice(0, 6);
  if (state.picked && !list.some(([k]) => k === state.picked.replace(/_[lr]$/, ''))) list.push([state.picked, null]);
  const html = list
    .map(([k, v]) => `<li data-key="${esc(k)}"${k === state.picked ? ' class="picked"' : ''}><span>${esc(nameOf(k))}</span><span class="meter"><span data-v="${v === null ? 0 : Math.round(v * 100)}"></span></span><span class="num">${v === null ? '' : `${Math.round(v * 100)}%`}</span></li>`)
    .join('');
  if (html === nowShown) return;
  nowShown = html;
  $('now').innerHTML = html;
  for (const m of $('now').querySelectorAll('.meter > span[data-v]')) m.style.width = `${m.dataset.v}%`;
}

function legendEvents() {
  const keyOf = (e) => e.target.closest('[data-key]')?.dataset.key || '';
  for (const box of [$('now'), $('report')]) {
    box.addEventListener('pointerover', (e) => {
      state.hover = keyOf(e);
      pick();
    });
    box.addEventListener('pointerleave', () => {
      state.hover = '';
      pick();
    });
    box.addEventListener('click', (e) => {
      const key = keyOf(e);
      if (!key) return;
      state.pinned = state.pinned === key ? '' : key;
      state.hover = '';
      pick();
    });
  }
  $('view-skin').addEventListener('click', () => {
    setLook('skin');
    store('gesto.look', state.look);
  });
  $('view-muscles').addEventListener('click', () => {
    setLook('muscles');
    store('gesto.look', state.look);
  });
}
window.__gesto = state;

async function muscleMap(url) {
  // Raw ids: no colour conversion, no premultiplication.
  const blob = await (await fetch(url)).blob();
  const img = await createImageBitmap(blob, { colorSpaceConversion: 'none', premultiplyAlpha: 'none' });
  const c = new OffscreenCanvas(img.width, img.height);
  const ctx = c.getContext('2d', { willReadFrequently: true });
  ctx.drawImage(img, 0, 0);
  const rgba = ctx.getImageData(0, 0, img.width, img.height).data;
  // Red: the muscle id. Green: texels to bare skin.
  const ids = new Uint8Array(img.width * img.height);
  const edge = new Uint8Array(img.width * img.height);
  for (let i = 0; i < ids.length; i++) {
    ids[i] = rgba[i * 4];
    edge[i] = rgba[i * 4 + 1];
  }
  return { ids, edge, width: img.width, height: img.height };
}

function sizeCanvas() {
  const canvas = $('view');
  const dpr = Math.min(window.devicePixelRatio || 1, 2);
  const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
  const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
  if (canvas.width !== w || canvas.height !== h) {
    canvas.width = w;
    canvas.height = h;
    state.viewer?.resize(w, h);
  }
}

async function createViewer() {
  const [glb, map] = await Promise.all([
    fetch(new URL(`assets/anny/anny-${state.body}.glb`, BASE)).then((r) => r.arrayBuffer()),
    muscleMap(new URL('assets/muscles/muscles.png', BASE)),
  ]);
  sizeCanvas();
  // Nothing may reach the old viewer once freed (a frame, a timer).
  const old = state.viewer;
  state.viewer = null;
  old?.free();
  state.viewer = await state.mod.Viewer.create($('view'), 'auto', new Uint8Array(glb), map.ids, map.width, map.height, 4, map.edge);
  state.viewer.set_body_name(state.body);
  if (bodyPane?.mine) state.viewer.set_mine(bodyPane.mine);
  bodyPane?.viewerCreated();
  state.viewer.set_yaw(Number($('yaw').value));
  setPalette(state.palette);
  applyTheme();
  setLook(state.look);
  state.viewer.set_pick(state.picked || '');
  $('engine').textContent = `${state.viewer.backend()} · ${state.kind}`;
}

function nameOf(key) {
  const side = /_([lr])$/.exec(key)?.[1];
  const base = side ? key.slice(0, -2) : key;
  const m = state.catalogue?.muscles.find((x) => x.key === base);
  const name = m ? m.it : base.replace(/_/g, ' ');
  return side ? `${name} (${side === 'l' ? 'sin.' : 'des.'})` : name;
}

function renderReport(r) {
  const out = [];
  if (r.ok) out.push(`<p class="ok">Esercizio valido: ${r.reps} ripetizioni da ${fmt(r.rep_seconds)} s${r.body_kg ? `; corpo di ${fmt(r.body_kg, 1)} kg` : ''}.</p>`);
  else out.push('<p class="error">L\'esercizio ha errori: il corpo mostra l\'ultimo esercizio valido.</p>');
  const issues = (list, cls, title) => {
    if (!list?.length) return;
    out.push(`<h2>${title}</h2><ul>`);
    for (const i of list) out.push(`<li class="issue ${cls}"><code>${esc(i.at)}</code> ${esc(i.message)}</li>`);
    out.push('</ul>');
  };
  issues(r.errors, 'error', 'Errori');
  issues(r.warnings, 'warning', 'Avvisi');
  if (r.phases?.length) {
    out.push('<h2>Fasi</h2><ul>');
    const kinds = { concentric: 'concentrica', eccentric: 'eccentrica', isometric: 'isometrica' };
    for (const p of r.phases) {
      const top = (p.muscles || []).slice(0, 3).map(([k, v]) => `${nameOf(k)} ${Math.round(v * 100)}%`).join(', ');
      out.push(`<li>${esc(p.label)} <span class="num">${kinds[p.kind] || p.kind} · ${fmt(p.seconds)} s</span>${top ? `<br><span class="num">${esc(top)}</span>` : ''}</li>`);
    }
    out.push('</ul>');
  }
  if (r.poses && Object.keys(r.poses).length) {
    out.push('<h2>Pose</h2><ul>');
    for (const [name, p] of Object.entries(r.poses)) {
      const bits = [`bacino ${fmt(p.body_pitch, 0)}°`];
      if (p.balance_cm !== undefined) bits.push(p.balance_cm >= 0 ? `equilibrio: ${fmt(p.balance_cm, 0)} cm dentro l'appoggio` : `baricentro ${fmt(-p.balance_cm, 0)} cm fuori`);
      const ik = Object.entries(p.ik_degrees || {}).filter(([, d]) => Math.abs(d) >= 1);
      if (ik.length) bits.push(`IK: ${ik.map(([j, d]) => `${j} ${fmt(d)}°`).join(', ')}`);
      for (const [id, g] of Object.entries(p.equipment || {})) {
        bits.push(g.stretch_pct !== undefined && g.stretch_pct !== null
          ? `${id}: ${fmt(g.kg, 1)} kg, allungato del ${fmt(g.stretch_pct, 0)}%`
          : `${id}: ${fmt(g.kg, 1)} kg`);
      }
      out.push(`<li><b>${esc(name)}</b> <span class="num">${esc(bits.join(' · '))}</span></li>`);
    }
    out.push('</ul>');
  }
  if (r.muscles?.length) {
    out.push('<h2>Muscoli al lavoro</h2><ul>');
    for (const [key, v] of r.muscles) {
      out.push(`<li class="muscle" data-key="${esc(key)}"><span>${esc(nameOf(key))}</span><span class="meter"><span data-v="${Math.round(v * 100)}"></span></span><span class="num">${Math.round(v * 100)}%</span></li>`);
    }
    out.push('</ul>');
    const t = r.targets;
    const names = (keys) => keys.map(nameOf).join(', ');
    if (t?.primary?.length) out.push(`<p class="targets" title="free-exercise-db: ${esc(t.free_exercise_db.primary.join(', '))}"><b>Principali</b> ${esc(names(t.primary))}</p>`);
    if (t?.secondary?.length) out.push(`<p class="targets" title="free-exercise-db: ${esc(t.free_exercise_db.secondary.join(', '))}"><b>Secondari</b> ${esc(names(t.secondary))}</p>`);
  }
  $('report').innerHTML = out.join('');
  // The page's CSP takes no style attribute: the meters' widths by script.
  for (const m of $('report').querySelectorAll('.meter > span[data-v]')) m.style.width = `${m.dataset.v}%`;
}

function apply() {
  if (!state.viewer) return;
  if (!$('source').value.trim()) {
    $('report').innerHTML = '';
    state.rep = 0;
    return;
  }
  // A build (the block's, the person's) wants the preset's grid of builds:
  // fetched, then loaded again; the preset's body if it fails.
  if (!state.shapesFailed && state.viewer.needs_shapes($('source').value)) {
    loadShapes().then(apply, (e) => {
      console.error(e);
      state.shapesFailed = true;
      apply();
    });
    return;
  }
  const report = JSON.parse(state.viewer.load_exercise($('source').value));
  state.report = report;
  state.rep = state.viewer.rep_seconds();
  state.t = state.rep > 0 ? state.t % state.rep : 0;
  renderReport(report);
  editor?.loaded(report);
  bodyPane?.loaded(report);
  // A curve takes a hundred frames: once the edits pause.
  clearTimeout(state.curveTimer);
  state.curveTimer = setTimeout(drawCurve, 200);
}

/** The text the editor changed: the text area, and the note's state. */
function setText(text) {
  $('source').value = text;
  if (HOST) edited();
}

// An example's block: the first replaces the text, the others are a step
// the editor can undo (in a note nothing is saved until asked).
/** The library's exercises, by name (`lib:` in the menu's values). */
let LIBRARY = {};

async function loadExample(name, first = false) {
  const note = name.startsWith('lib:')
    ? state.mod.exercise_note(name.slice(4)) ?? ''
    : await (await fetch(new URL(`examples/${name}.md`, BASE))).text();
  const text = state.mod.block_of_note(note) ?? note;
  if (first || !editor) {
    editor?.reset();
    setText(text);
    apply();
  } else {
    editor.commit(text);
  }
}

// The note's block (the bridge block/1): what the note holds (`saved`, at
// `etag`), what the text area holds, a save under way.
const note = { etag: '', saved: '', sending: null, seq: 0, found: false };

const dirty = () => $('source').value !== note.saved;

function post(msg) {
  try {
    window.parent.postMessage({ bridge: BRIDGE, ...msg }, HOST);
  } catch (e) {
    console.error(e);
  }
}

function noteState(text, kind = '', actions = []) {
  $('note').hidden = false;
  $('note').className = kind;
  $('note-state').textContent = text;
  $('reload').hidden = !actions.includes('reload');
  $('force').hidden = !actions.includes('force');
}

function edited() {
  $('save').disabled = !dirty() || !!note.sending;
  if (note.sending) return;
  if (dirty()) noteState('Modifiche non salvate.');
  else noteState(note.found ? 'Il blocco della nota.' : 'La nota non ha ancora un blocco gesto: scrivi l\'esercizio o parti da un esempio.');
}

function take(block, etag) {
  note.saved = block.content;
  note.found = block.found;
  note.etag = etag;
  editor?.reset();
  $('source').value = block.content;
  apply();
  edited();
}

function onNote(n) {
  const block = n.block;
  if (!block) return;
  if ($('source').value === block.content) {
    // The note holds what the page shows: a save of ours (which keeps
    // saying so until the next edit), or the same text.
    Object.assign(note, { saved: block.content, found: block.found, etag: n.etag, remote: null });
    if ($('note').className === 'saved' && !note.sending) $('save').disabled = true;
    else edited();
  } else if (!dirty() || !note.etag) {
    note.remote = null;
    take(block, n.etag);
  } else if (block.content === note.saved) {
    // The note changed elsewhere, its block did not: the edits here still
    // start from it.
    note.etag = n.etag;
  } else if (n.etag !== note.etag) {
    note.remote = { block, etag: n.etag };
    noteState('Il blocco è cambiato fuori da qui; il testo qui non è salvato.', 'conflict', ['reload', 'force']);
  }
}

function save(etag = note.etag) {
  if (!HOST || note.sending || !etag) return;
  const content = $('source').value;
  note.sending = { id: ++note.seq, content };
  $('save').disabled = true;
  noteState('Salvataggio…');
  post({ type: 'save', id: note.sending.id, content, etag });
}

function onSaved(d) {
  if (!note.sending || d.id !== note.sending.id) return;
  const sent = note.sending;
  note.sending = null;
  if (d.ok) {
    note.saved = sent.content;
    note.found = true;
    note.etag = d.etag;
    note.remote = null;
    edited();
    noteState(dirty() ? 'Salvato; ci sono altre modifiche.' : 'Salvato nella nota.', 'saved');
  } else if (d.conflict) {
    note.remote = { etag: d.etag };
    $('save').disabled = false;
    noteState('La nota è cambiata dopo che l\'hai aperta: il blocco non è salvato.', 'conflict', ['reload', 'force']);
  } else {
    $('save').disabled = false;
    noteState(`Non salvato: ${d.error || 'errore'}.`, 'error');
  }
}

function bridge() {
  $('save').hidden = false;
  $('example').add(new Option('Parti da un esempio…', ''), 0);
  $('example').value = '';
  $('source').addEventListener('input', edited);
  $('save').addEventListener('click', () => save());
  document.addEventListener('keydown', (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      save();
    }
  });
  $('reload').addEventListener('click', () => {
    if (note.remote?.block) take(note.remote.block, note.remote.etag);
    else {
      note.saved = $('source').value = '';
      note.etag = '';
      post({ type: 'refresh' });
    }
    note.remote = null;
  });
  $('force').addEventListener('click', () => save(note.remote?.etag || note.etag));
  window.addEventListener('message', (e) => {
    const d = e.data;
    if (e.source !== window.parent || e.origin !== HOST || !d || d.bridge !== BRIDGE) return;
    if (d.type === 'note') themeFrom(d);
    if (d.type === 'note' && d.note) onNote(d.note);
    else if (d.type === 'saved') onSaved(d);
  });
  noteState('Apro la nota…');
  post({ type: 'ready' });
}

// Inside the note: the block gosidian hands, played on the body its preset
// names, read-only.
function inlineBridge() {
  document.body.classList.add('inline');
  let showing = Promise.resolve();
  window.addEventListener('message', (e) => {
    const d = e.data;
    if (e.source !== window.parent || e.origin !== HOST || !d || d.bridge !== BRIDGE) return;
    if (d.type === 'note') themeFrom(d);
    if (d.type === 'note' && d.note?.block) {
      const text = d.note.block.content;
      showing = showing.then(() => showBlock(text)).catch((err) => console.error(err));
    }
  });
  post({ type: 'ready' });
}

async function showBlock(text) {
  const body = /^preset:\s*(male|female)\s*$/m.exec(text)?.[1] || 'male';
  if (body !== state.body) {
    state.body = body;
    await createViewer();
  }
  $('source').value = text;
  apply();
  const ok = !!state.report?.ok;
  $('inline-msg').hidden = ok;
  $('inline-msg').textContent = ok ? '' : 'L\'esercizio ha errori: aprilo nell\'editor.';
}

// Dragging across the body turns it, as the view's slider does.
function dragToTurn() {
  const canvas = $('view');
  let from = null;
  canvas.addEventListener('pointerdown', (e) => {
    if (e.button !== 0) return;
    from = e.clientX;
    canvas.setPointerCapture(e.pointerId);
    canvas.classList.add('turning');
  });
  canvas.addEventListener('pointermove', (e) => {
    if (from === null) return;
    let yaw = Number($('yaw').value) + (e.clientX - from) * 0.01;
    from = e.clientX;
    yaw = ((((yaw + Math.PI) % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI)) - Math.PI;
    $('yaw').value = String(yaw);
    state.viewer?.set_yaw(yaw);
  });
  const end = () => {
    from = null;
    canvas.classList.remove('turning');
  };
  canvas.addEventListener('pointerup', end);
  canvas.addEventListener('pointercancel', end);
}

function tick(now) {
  sizeCanvas();
  const dt = state.last ? (now - state.last) / 1000 : 0;
  state.last = now;
  if (state.viewer) {
    if (state.playing && state.rep > 0) state.t = (state.t + dt) % state.rep;
    const t = state.t;
    state.viewer.play(t);
    if (state.rep > 0) {
      $('time').value = String(t / state.rep);
      $('clock').textContent = `${fmt(t)} s`;
      if (!editor) $('phase').textContent = state.viewer.phase_at(t);
    }
    editor?.frame(t, state.rep);
    if (now - (state.legendAt || 0) > 250) {
      state.legendAt = now;
      legendNow();
    }
  }
  requestAnimationFrame(tick);
}

try {
  const [{ mod, kind }, catalogue] = await Promise.all([
    loadGesto(new URL('pkg/', BASE).href),
    fetch(new URL('assets/muscles/muscles.json', BASE)).then((r) => r.json()),
  ]);
  Object.assign(state, { mod, kind, catalogue });
  const examples = document.createElement('optgroup');
  examples.label = 'Esempi';
  for (const [e, title] of Object.entries(EXAMPLES)) examples.append(new Option(title, e));
  $('example').append(examples);
  try {
    const lib = JSON.parse(mod.exercises());
    LIBRARY = Object.fromEntries(lib.map((x) => [x.name, x]));
    if (lib.length) {
      const group = document.createElement('optgroup');
      group.label = 'Libreria';
      for (const x of lib.sort((a, b) => a.title.localeCompare(b.title, 'it'))) group.append(new Option(x.title, `lib:${x.name}`));
      $('example').append(group);
    }
  } catch (e) {
    console.error(e);
  }
  $('body').value = state.body;
  if (INLINE) {
    // The preset of the block decides the body: none built before it comes.
    state.body = 'male';
  } else {
    bodyPane = createBodyPane({
      state, $, fmt, stored, store, loadShapes, apply, base: BASE, host: !!HOST,
      text: () => $('source').value,
      change: (op) => editor?.change(op),
    });
  }
  await createViewer();
  dragToTurn();
  legendEvents();
  if (!INLINE) {
    editor = createEditor({
      state, $, fmt, text: () => $('source').value, setText, load: apply,
      tabShown: (t) => t === 'body' && bodyPane.shown(),
    });
    window.__gesto.editor = editor;
  }
  if (INLINE) {
    inlineBridge();
  } else if (HOST) {
    bridge();
  } else {
    const asked = params.get('example') || '';
    const first = asked in EXAMPLES ? asked : asked.replace(/^lib:/, '') in LIBRARY ? `lib:${asked.replace(/^lib:/, '')}` : 'squat';
    $('example').value = first;
    await loadExample(first, true);
  }
  $('apply').addEventListener('click', apply);
  $('example').addEventListener('change', async (e) => {
    if (!e.target.value) return;
    await loadExample(e.target.value);
    if (HOST) e.target.value = '';
  });
  $('body').addEventListener('change', async (e) => {
    state.body = e.target.value;
    await createViewer();
    bodyPane?.reset();
    apply();
  });
  $('play').addEventListener('click', () => {
    if (editor?.pose) {
      editor.unselect();
      state.playing = false;
    }
    state.playing = !state.playing;
    $('play').textContent = state.playing ? '❚❚' : '▶';
    $('play').setAttribute('aria-label', state.playing ? 'Pausa' : 'Riproduci');
  });
  $('time').addEventListener('input', (e) => {
    editor?.unselect();
    state.playing = false;
    $('play').textContent = '▶';
    state.t = Number(e.target.value) * state.rep;
  });
  $('yaw').addEventListener('input', (e) => state.viewer?.set_yaw(Number(e.target.value)));
  $('palette').value = state.palette;
  $('palette').addEventListener('change', (e) => {
    setPalette(e.target.value);
    store('gesto.palette', state.palette);
  });
  state.ready = true;
  requestAnimationFrame(tick);
} catch (e) {
  state.error = String(e?.stack || e);
  $('report').innerHTML = `<p class="error">${esc(e?.message || e)}</p>`;
  console.error(e);
}
