// Gesto's pose editor, on the viewer's page: the key poses with their
// joints and handles, the phases on a timeline, tempo, reps and contacts,
// the pose library, undo and redo. The block's text stays the one truth:
// every change is an operation the core writes into it (gesto_core::edit),
// touching only the entry it changes; the page then reloads the text.
// During a drag (a handle, a slider) each step only compiles the block and
// shows the pose; letting go validates it and makes one step of undo.

const JOINTS = {
  trunk: 'Tronco',
  neck: 'Collo',
  hip: 'Anca',
  knee: 'Ginocchio',
  ankle: 'Caviglia',
  shoulder: 'Spalla',
  elbow: 'Gomito',
  forearm: 'Avambraccio',
  wrist: 'Polso',
};
const GROUPS = [
  ['Tronco e testa', ['trunk', 'neck']],
  ['Gambe', ['hip', 'knee', 'ankle']],
  ['Braccia', ['shoulder', 'elbow', 'forearm', 'wrist']],
];
const DOFS = { flexion: 'flessione', abduction: 'abduzione', rotation: 'rotazione', lateral: 'inclinazione', deviation: 'deviazione' };
/** What a positive angle does, briefly (the catalogue says it in full). */
const POSITIVE = {
  'trunk.flexion': 'in avanti',
  'trunk.lateral': 'verso destra',
  'trunk.rotation': 'verso destra',
  'neck.flexion': 'in avanti',
  'neck.lateral': 'verso destra',
  'neck.rotation': 'verso destra',
  'hip.flexion': 'coscia avanti',
  'hip.abduction': 'in fuori',
  'hip.rotation': 'interna',
  'knee.flexion': 'piega',
  'ankle.flexion': 'punta in su',
  'shoulder.flexion': 'braccio avanti',
  'shoulder.abduction': 'in fuori',
  'shoulder.rotation': 'interna',
  'elbow.flexion': 'piega',
  'forearm.rotation': 'pronazione',
  'wrist.flexion': 'verso il palmo',
  'wrist.deviation': 'verso il pollice',
};
const SIDES = { l: 'sinistra', r: 'destra' };
const HANDLES = {
  hand_l: 'Mano sinistra',
  hand_r: 'Mano destra',
  foot_l: 'Piede sinistro',
  foot_r: 'Piede destro',
  pelvis: 'Bacino',
  head: 'Testa',
};
const LOCKS = {
  held: 'La mano poggia sul corpo o sulla sbarra: il braccio lo muove l\'IK.',
  pinned: 'Appoggiato: resta dove lo mette la prima posa; lì si sposta.',
  free: 'Senza arti appoggiati il bacino non ha un punto fermo: muovi gli arti.',
};
const SHAPES = { open: 'aperta', relaxed: 'rilassata', fist: 'pugno', grip: 'presa', hip: 'sul fianco', flat: 'piatta' };
const KINDS = { eccentric: 'eccentrica', concentric: 'concentrica', isometric: 'isometrica' };
const SITES = {
  foot_l: 'piede sinistro',
  foot_r: 'piede destro',
  toes_l: 'punta del piede sinistro',
  toes_r: 'punta del piede destro',
  heel_l: 'tallone sinistro',
  heel_r: 'tallone destro',
  hand_l: 'mano sinistra',
  hand_r: 'mano destra',
  knee_l: 'ginocchio sinistro',
  knee_r: 'ginocchio destro',
  forearm_l: 'avambraccio sinistro',
  forearm_r: 'avambraccio destro',
  seat: 'glutei',
  back: 'schiena',
  head: 'testa',
};
const SURFACES = {
  floor: 'pavimento',
  mat: 'tappetino',
  hip_l: 'fianco sinistro',
  hip_r: 'fianco destro',
  thigh_l: 'coscia sinistra',
  thigh_r: 'coscia destra',
  knee_l: 'ginocchio sinistro',
  knee_r: 'ginocchio destro',
  chest: 'petto',
  head: 'dietro la testa',
  shoulder_l: 'spalla sinistra',
  shoulder_r: 'spalla destra',
};
/** The equipment's kinds: their Italian name, the id a new one takes, its fields. */
const GEAR = {
  mat: { name: 'tappetino', id: 'tappetino', fields: ['thickness', 'length'] },
  pullup_bar: { name: 'sbarra', id: 'sbarra', fields: ['height'] },
  bench: { name: 'panca', id: 'panca', fields: ['height', 'length'] },
  chair: { name: 'sedia', id: 'sedia', fields: ['height', 'hold'] },
  box: { name: 'rialzo', id: 'rialzo', fields: ['height', 'length', 'width'] },
  dumbbell: { name: 'manubrio', id: 'manubrio', fields: ['mass'], start: { mass: 8 } },
  kettlebell: { name: 'kettlebell', id: 'kb', fields: ['mass', 'hold'], start: { mass: 12 } },
  band: { name: 'elastico', id: 'elastico', fields: ['anchor', 'force', 'height', 'distance', 'rest'], start: { anchor: 'front' } },
  suspension: { name: 'cinghie (TRX)', id: 'trx', fields: ['anchor', 'height', 'length'], start: { anchor: 'front' } },
};
const ANCHORS = { front: 'davanti', behind: 'dietro', left: 'a sinistra', right: 'a destra', above: 'in alto', feet: 'sotto i piedi', hands: 'fra le mani' };
/** Where the hands go on a chair. */
const CHAIR_HOLDS = { back: 'sullo schienale', seat: 'sul sedile' };
const GEAR_FIELDS = {
  mass: { label: 'kg', step: 0.5, title: 'Il peso in kg' },
  height: { label: 'm d\'altezza', step: 0.05, title: 'Metri dal pavimento: sbarra, piano della panca, ancoraggio' },
  thickness: { label: 'm di spessore', step: 0.005 },
  length: { label: 'm di lunghezza', step: 0.05, title: 'Tappetino, panca, rialzo; cinghie: dall\'ancoraggio alle maniglie' },
  width: { label: 'm di larghezza', step: 0.05, title: 'Del rialzo' },
  distance: { label: 'm di distanza', step: 0.1, title: 'Dell\'ancoraggio dalle mani, in orizzontale' },
  force: { label: 'kg al doppio', step: 0.5, title: 'Quanti kg tira l\'elastico allungato al doppio' },
  rest: { label: 'm a riposo', step: 0.05, title: 'La lunghezza dell\'elastico non teso: se manca, quella della prima posa' },
  hold: { label: 'presa', options: { hang: 'appeso alla mano', rack: 'sull\'avambraccio (rack)' } },
  anchor: { label: 'ancoraggio', options: ANCHORS },
};
const BODY_PLACES = ['hip_l', 'hip_r', 'thigh_l', 'thigh_r', 'knee_l', 'knee_r', 'chest', 'head', 'shoulder_l', 'shoulder_r'];

/** A surface's words: a place, or a piece of equipment by its kind and name. */
function surfaceName(s, gear = []) {
  if (SURFACES[s] && !gear.some((g) => g.id === s)) return SURFACES[s];
  const g = gear.find((e) => e.id === s);
  if (!g) return SURFACES[s] || s;
  const kind = GEAR[g.kind]?.name || g.kind;
  return kind === s ? kind : `${kind} «${s}»`;
}

/** A new element: tag, attributes (`class`, `text`, others as attributes), children. */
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

const TABS = ['pose', 'move', 'lib', 'body', 'text'];

function option(value, label, selected) {
  const o = new Option(label, value);
  o.selected = !!selected;
  return o;
}

/**
 * ctx: { state, $, fmt, text(), setText(text), load(), preview(text), edited(), tabShown(name) }
 * state.viewer is the wasm Viewer (it is replaced when the body changes).
 */
export function createEditor(ctx) {
  const { state, $, fmt } = ctx;
  const ed = {
    pose: null,
    outline: null,
    info: null,
    undo: [],
    redo: [],
    gesture: null,
    typing: null,
    settled: '',
    tab: 'pose',
    lib: null,
    libPreview: null,
    renaming: false,
    shapeKey: '',
  };
  const viewer = () => state.viewer;

  // ---- Changes, undo and redo ----

  function message(text) {
    const m = $('edit-msg');
    m.hidden = !text;
    m.textContent = text || '';
  }

  /** Applies operations to `base` in order: the new text, or null (with the reason shown). */
  function written(ops, base) {
    let text = base;
    for (const op of ops) {
      const r = JSON.parse(viewer().edit(text, typeof op === 'string' ? op : JSON.stringify(op)));
      if (!r.ok) {
        message(`Non applicato: ${r.error}`);
        return null;
      }
      text = r.text;
    }
    message('');
    return text;
  }

  /** One step of undo: the operations applied to the text and the text reloaded. */
  function change(...ops) {
    endPreview();
    if (ed.gesture) {
      const text = written(ops, ed.gesture.base);
      if (text === null || text === ctx.text()) return;
      ctx.setText(text);
      if (viewer().preview(text)) refreshPose();
      return;
    }
    const text = written(ops, ctx.text());
    if (text !== null) commit(text);
  }

  function commit(text) {
    if (text === ctx.text()) return;
    ed.undo.push(ctx.text());
    ed.redo = [];
    ctx.setText(text);
    ctx.load();
  }

  function begin() {
    if (!ed.gesture) ed.gesture = { base: ctx.text() };
  }

  function end() {
    const g = ed.gesture;
    if (!g) return;
    ed.gesture = null;
    if (ctx.text() !== g.base) {
      ed.undo.push(g.base);
      ed.redo = [];
      ctx.load();
    }
  }

  function undo() {
    if (!ed.undo.length) return;
    endPreview();
    ed.redo.push(ctx.text());
    ctx.setText(ed.undo.pop());
    ctx.load();
  }

  function redo() {
    if (!ed.redo.length) return;
    endPreview();
    ed.undo.push(ctx.text());
    ctx.setText(ed.redo.pop());
    ctx.load();
  }

  function buttons() {
    $('undo').disabled = !ed.undo.length;
    $('redo').disabled = !ed.redo.length;
  }

  // Typing in the text: a pause loads it; the text before the burst is one step of undo.
  $('source').addEventListener('input', () => {
    if (ed.typing === null) {
      ed.undo.push(ed.settled);
      ed.redo = [];
      buttons();
    }
    clearTimeout(ed.typing);
    ed.typing = setTimeout(() => {
      ed.typing = null;
      ctx.load();
    }, 700);
  });

  // ---- Choosing a pose ----

  function select(name) {
    endPreview();
    ed.pose = name;
    ed.renaming = false;
    ed.handsSplit = false;
    state.playing = false;
    $('play').textContent = '▶';
    $('play').setAttribute('aria-label', 'Riproduci');
    viewer()?.show_pose(name || '');
    if (name) state.t = viewer().pose_time(name);
    renderAll();
  }

  /** Back to the movement. */
  function unselect() {
    if (!ed.pose) return;
    ed.pose = null;
    viewer()?.show_pose('');
    renderAll();
  }

  // ---- After every load ----

  function loaded(report) {
    ed.settled = ctx.text();
    const o = JSON.parse(viewer().outline(ctx.text()));
    ed.outline = o.error ? null : o;
    ed.report = report;
    if (ed.pose && !(ed.outline?.poses || []).includes(ed.pose)) ed.pose = null;
    viewer().show_pose(ed.pose || '');
    renderAll();
  }

  function renderAll() {
    buttons();
    renderStatus();
    renderTimeline();
    renderPoseList();
    renderPose(true);
    renderMove();
    renderLibrary();
  }

  function renderStatus() {
    const r = ed.report;
    const s = $('status');
    if (!r) {
      s.textContent = '';
      return;
    }
    const n = (k, one, many) => (k === 1 ? `1 ${one}` : `${k} ${many}`);
    const bits = [];
    if (r.errors?.length) bits.push(n(r.errors.length, 'errore', 'errori'));
    if (r.warnings?.length) bits.push(n(r.warnings.length, 'avviso', 'avvisi'));
    s.className = r.errors?.length ? 'error' : r.warnings?.length ? 'warning' : 'ok';
    s.textContent = r.ok
      ? `Valido: ${r.reps} × ${fmt(r.rep_seconds)} s${bits.length ? ` · ${bits.join(', ')}` : ''}`
      : `Non valido: ${bits.join(', ')}`;
  }

  // ---- Timeline ----

  function renderTimeline() {
    const segs = $('segments');
    const marks = $('markers');
    segs.replaceChildren();
    marks.replaceChildren();
    const phases = ed.report?.phases || [];
    const written = ed.outline?.phases || [];
    const rep = ed.report?.rep_seconds || 0;
    if (!phases.length || !rep) return;
    const at = new Map(); // time → pose names
    const mark = (t, name) => {
      if (!name) return;
      const key = Math.round(t * 1000);
      const list = at.get(key) || [];
      if (!list.includes(name)) list.push(name);
      at.set(key, list);
    };
    phases.forEach((p, i) => {
      const w = written[i] || {};
      const left = (p.start / rep) * 100;
      const width = (p.seconds / rep) * 100;
      const seg = el('button', {
        class: `seg ${p.kind}`,
        type: 'button',
        title: `${p.label} · ${KINDS[p.kind] || p.kind} · ${fmt(p.seconds)} s`,
        'aria-label': `Fase ${i + 1}: ${p.label}, ${fmt(p.seconds)} secondi`,
        onclick: () => {
          unselect();
          state.t = p.start;
          state.playing = false;
          $('play').textContent = '▶';
        },
      }, el('span', { text: w.hold ? `fermo ${fmt(p.seconds)} s` : `${fmt(p.seconds)} s` }));
      seg.style.left = `${left}%`;
      seg.style.width = `${width}%`;
      segs.append(seg);
      mark(p.start, w.from || w.hold);
      mark(p.start + p.seconds, w.to || w.hold);
    });
    for (const [key, names] of at) {
      const t = key / 1000;
      const at = Math.min(t, rep) / rep;
      const box = el('div', { class: `mark${at < 0.03 ? ' start' : at > 0.97 ? ' end' : ''}` });
      box.style.left = `${at * 100}%`;
      for (const name of names) {
        box.append(el('button', {
          type: 'button',
          class: name === ed.pose ? 'selected' : '',
          'aria-pressed': name === ed.pose ? 'true' : 'false',
          title: `Modifica la posa «${name}»`,
          text: name,
          onclick: () => (ed.pose === name ? unselect() : select(name)),
        }));
      }
      marks.append(box);
    }
  }

  // ---- Handles ----

  const handleEls = {};
  function handleEl(id) {
    if (handleEls[id]) return handleEls[id];
    const b = el('button', { type: 'button', class: `handle ${id.split('_')[0]}`, 'data-id': id, 'aria-label': HANDLES[id] });
    let frame = 0;
    let last = null;
    b.addEventListener('pointerdown', (e) => {
      if (e.button !== 0 || b.classList.contains('locked')) return;
      e.preventDefault();
      e.stopPropagation();
      if (!viewer().grab(id, e.altKey)) return;
      begin();
      b.setPointerCapture(e.pointerId);
      b.classList.add('dragging');
    });
    b.addEventListener('pointermove', (e) => {
      if (!b.classList.contains('dragging')) return;
      const r = $('view').getBoundingClientRect();
      last = [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height];
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        const op = viewer().drag(last[0], last[1]);
        if (op) change(op);
      });
    });
    const stop = () => {
      if (!b.classList.contains('dragging')) return;
      b.classList.remove('dragging');
      cancelAnimationFrame(frame);
      frame = 0;
      viewer().release();
      end();
    };
    b.addEventListener('pointerup', stop);
    b.addEventListener('pointercancel', stop);
    $('handles').append(b);
    handleEls[id] = b;
    return b;
  }

  function placeHandles() {
    const box = $('handles');
    box.hidden = !ed.pose || !!ed.libPreview;
    if (box.hidden) return;
    const list = JSON.parse(viewer().handles());
    const canvas = $('view');
    const w = canvas.clientWidth;
    const h = canvas.clientHeight;
    for (const hd of list) {
      const b = handleEl(hd.id);
      b.hidden = hd.depth < 0 || hd.depth > 1;
      b.style.left = `${hd.x * w}px`;
      b.style.top = `${hd.y * h}px`;
      b.classList.toggle('locked', !!hd.lock);
      b.title = hd.lock ? `${HANDLES[hd.id]}: ${LOCKS[hd.lock]}` : `${HANDLES[hd.id]}: trascina per muoverla (Alt: solo questo lato)`;
    }
  }

  // ---- The pose: list, joints, hands, effort ----

  function usedByPhases(name) {
    return (ed.outline?.phases || []).some((p) => [p.from, p.to, p.hold].includes(name));
  }

  function freshName(base) {
    const names = ed.outline?.poses || [];
    if (!names.includes(base)) return base;
    for (let i = 2; ; i++) if (!names.includes(`${base}_${i}`)) return `${base}_${i}`;
  }

  function renderPoseList() {
    const box = $('pose-list');
    box.replaceChildren();
    if (!ed.outline) {
      box.append(el('p', { class: 'hint', text: 'Il blocco non si legge: correggilo nella scheda Testo.' }));
      return;
    }
    const chips = el('div', { class: 'chips', role: 'group', 'aria-label': 'Pose' });
    for (const name of ed.outline.poses) {
      chips.append(el('button', {
        type: 'button',
        class: name === ed.pose ? 'chip selected' : 'chip',
        'aria-pressed': name === ed.pose ? 'true' : 'false',
        text: name,
        onclick: () => (name === ed.pose ? unselect() : select(name)),
      }));
    }
    chips.append(el('button', {
      type: 'button',
      class: 'chip add',
      text: '+ Nuova',
      title: ed.pose ? `Una posa nuova, copia di «${ed.pose}»` : 'Una posa nuova, vuota',
      onclick: () => {
        const name = freshName(ed.pose ? `${ed.pose}_copia` : 'posa');
        change({ op: 'add_pose', name, after: ed.pose || undefined, copy: ed.pose || undefined });
        select(name);
      },
    }));
    box.append(chips);
    if (!ed.pose) return;
    const tools = el('div', { class: 'pose-tools' });
    if (ed.renaming) {
      const input = el('input', { type: 'text', value: ed.pose, 'aria-label': 'Nome della posa', spellcheck: 'false' });
      const done = (ok) => {
        ed.renaming = false;
        const to = input.value.trim();
        if (ok && to && to !== ed.pose) {
          const from = ed.pose;
          const text = written([{ op: 'rename_pose', from, to }], ctx.text());
          if (text !== null) {
            ed.pose = to;
            viewer().show_pose(to);
            commit(text);
            return;
          }
        }
        renderPoseList();
      };
      input.addEventListener('keydown', (e) => {
        if (e.key === 'Enter') done(true);
        if (e.key === 'Escape') done(false);
      });
      tools.append(input, el('button', { type: 'button', text: 'Rinomina', onclick: () => done(true) }), el('button', { type: 'button', text: 'Annulla', onclick: () => done(false) }));
      box.append(tools);
      input.focus();
      input.select();
      return;
    }
    const used = usedByPhases(ed.pose);
    tools.append(
      el('button', { type: 'button', text: 'Rinomina', onclick: () => { ed.renaming = true; renderPoseList(); } }),
      el('button', {
        type: 'button',
        text: 'Togli',
        disabled: used,
        title: used ? 'Le fasi la usano: cambia prima le fasi' : 'Togli la posa',
        onclick: () => {
          const name = ed.pose;
          unselect();
          change({ op: 'remove_pose', name });
        },
      }),
      el('button', { type: 'button', text: 'Torna al movimento', onclick: unselect }),
    );
    box.append(tools);
  }

  function angleOp(joint, dof, value) {
    return { op: 'angles', pose: ed.pose, joints: { [joint]: { [dof]: Number(value) } } };
  }

  /** The background of a range input: the coupled range in the fixed one. */
  function band(input, lo, hi, min, max) {
    const a = ((lo - min) / (max - min)) * 100;
    const b = ((hi - min) / (max - min)) * 100;
    input.style.background = `linear-gradient(to right, var(--off) 0 ${a}%, var(--band) ${a}% ${b}%, var(--off) ${b}% 100%)`;
  }

  function dofRow(joint, key, d, disabled) {
    const id = `j-${key}-${d.dof}`;
    const range = el('input', { type: 'range', id, min: d.min, max: d.max, step: 1, value: d.value, disabled, 'data-key': key, 'data-dof': d.dof });
    const num = el('input', { type: 'number', min: d.min, max: d.max, step: 1, value: d.value, disabled, 'aria-label': `${JOINTS[joint.base]} ${DOFS[d.dof]}, gradi` });
    const ik = el('span', { class: 'ik' });
    const row = el('div', { class: 'dof' },
      el('label', { for: id, title: `positivo: ${POSITIVE[`${joint.base}.${d.dof}`] || ''}` }, DOFS[d.dof] || d.dof),
      range, num, ik);
    range.addEventListener('pointerdown', begin);
    range.addEventListener('input', () => {
      begin();
      num.value = range.value;
      change(angleOp(key, d.dof, range.value));
    });
    range.addEventListener('change', end);
    num.addEventListener('change', () => change(angleOp(key, d.dof, num.value)));
    row.update = (dd, held) => {
      if (document.activeElement !== range || !ed.gesture) range.value = dd.value;
      if (document.activeElement !== num) num.value = dd.value;
      band(range, dd.lo, dd.hi, dd.min, dd.max);
      const off = Math.abs(dd.placed - dd.value) >= 1.5;
      ik.textContent = off ? `IK ${fmt(dd.placed, 0)}°` : '';
      ik.title = off ? 'L\'angolo dopo l\'IK (appoggi, collisioni)' : '';
      range.disabled = num.disabled = held;
    };
    row.update(d, disabled);
    return row;
  }

  function jointBlock(joints, title, key, linkable) {
    const j = joints[0];
    const block = el('div', { class: 'joint', 'data-joint': key });
    const head = el('div', { class: 'joint-head' }, el('span', { class: 'joint-name', text: title }));
    if (linkable) {
      const linked = j.linked;
      head.append(el('button', {
        type: 'button',
        class: 'link',
        'aria-pressed': linked ? 'true' : 'false',
        title: linked ? 'I due lati si muovono insieme: separali' : 'I lati sono separati: uniscili (prende il sinistro)',
        text: linked ? 'lati insieme' : 'lati separati',
        onclick: () => change(linked ? { op: 'unlink', pose: ed.pose, joint: j.base } : { op: 'link', pose: ed.pose, joint: j.base, from: 'l' }),
      }));
    }
    block.append(head);
    if (j.held) block.append(el('p', { class: 'hint', text: 'La mano poggia: gli angoli del braccio li trova l\'IK.' }));
    block.rows = j.dofs.map((d) => {
      const r = dofRow(j, key, d, j.held);
      block.append(r);
      return r;
    });
    block.update = (jj) => {
      jj.dofs.forEach((d, k) => block.rows[k]?.update(d, jj.held));
      block.classList.toggle('strained', (jj.strain ?? 0) >= 0.9);
      block.title = (jj.strain ?? 0) >= 0.9 ? 'Vicino al limite dell\'articolazione' : '';
    };
    block.update(j);
    return block;
  }

  function shapeSelect(value, label, onPick) {
    const s = el('select', { 'aria-label': label });
    s.append(option('', 'dall\'appoggio', !value));
    for (const [k, v] of Object.entries(SHAPES)) s.append(option(k, v, value === k));
    s.addEventListener('change', () => onPick(s.value || null));
    return s;
  }

  function poseIssues(name) {
    const r = ed.report;
    if (!r) return [];
    const mine = (i) => i.at === `poses.${name}` || i.at.startsWith(`poses.${name}.`);
    return [...(r.errors || []).filter(mine).map((i) => ['error', i]), ...(r.warnings || []).filter(mine).map((i) => ['warning', i])];
  }

  function refreshPose() {
    if (!ed.pose) return;
    ed.info = JSON.parse(viewer().pose_info(ed.pose));
    renderPose(false);
  }

  /** The pose's panel: rebuilt when its layout changes, else updated in place. */
  function renderPose(fetch) {
    const box = $('pose-body');
    if (!ed.pose) {
      ed.shapeKey = '';
      box.replaceChildren(el('p', { class: 'hint', text: 'Scegli una posa qui sopra o sulla linea del tempo: il corpo la mostra, con le maniglie su mani, piedi, bacino e testa.' }));
      return;
    }
    if (fetch) ed.info = JSON.parse(viewer().pose_info(ed.pose));
    const info = ed.info;
    if (!info?.joints) {
      box.replaceChildren(el('p', { class: 'hint', text: 'La posa non si mostra: l\'esercizio ha errori (scheda Testo).' }));
      ed.shapeKey = '';
      return;
    }
    const byName = Object.fromEntries(info.joints.map((j) => [j.name, j]));
    const key = [info.name, info.hands.split || ed.handsSplit, (info.lift || []).join(','), JSON.stringify(ed.outline?.contacts || []), ...info.joints.map((j) => `${j.name}:${j.linked}:${j.held}`)].join('|');
    if (key === ed.shapeKey && box.blocks) {
      for (const b of box.blocks) b.update(b.pick(byName));
      box.effort.update(info.effort);
      box.issues.update();
      return;
    }
    ed.shapeKey = key;
    const blocks = [];
    const kids = [];
    // Effort.
    const effort = el('input', { type: 'range', id: 'effort', min: 0, max: 1, step: 0.05, value: info.effort ?? 1 });
    const effortNum = el('span', { class: 'num' });
    const effortReset = el('button', { type: 'button', class: 'small', text: 'predefinito', title: 'Togli lo sforzo scritto (vale 1)', onclick: () => change({ op: 'effort', pose: ed.pose }) });
    effort.addEventListener('pointerdown', begin);
    effort.addEventListener('input', () => {
      begin();
      effortNum.textContent = fmt(Number(effort.value), 2);
      change({ op: 'effort', pose: ed.pose, value: Number(effort.value) });
    });
    effort.addEventListener('change', end);
    const effortRow = el('div', { class: 'row' }, el('label', { for: 'effort', text: 'Sforzo' }), effort, effortNum, effortReset);
    effortRow.update = (v) => {
      if (!ed.gesture) effort.value = v ?? 1;
      effortNum.textContent = v === null || v === undefined ? '1 (predefinito)' : fmt(v, 2);
      effortReset.hidden = v === null || v === undefined;
    };
    effortRow.update(info.effort);
    kids.push(effortRow);
    // Contacts this pose lets go of (not what the hands hold).
    const held = new Set((ed.outline?.equipment || []).filter((e) => ['dumbbell', 'kettlebell', 'band'].includes(e.kind)).map((e) => e.id));
    const liftable = (ed.outline?.contacts || []).filter(([, surface]) => !held.has(surface) && !BODY_PLACES.includes(surface));
    if (liftable.length) {
      const lifted = new Set(info.lift || []);
      const row = el('div', { class: 'row lift' }, el('span', { class: 'label', text: 'Staccati' }));
      for (const [site] of liftable) {
        const box = el('input', { type: 'checkbox', checked: lifted.has(site) });
        box.addEventListener('change', () => {
          const next = liftable.map(([s]) => s).filter((s) => (s === site ? box.checked : lifted.has(s)));
          change({ op: 'lift', pose: ed.pose, sites: next });
        });
        row.append(el('label', { title: 'In questa posa la parte lascia la sua superficie; prende il suo posto nella prima posa che la tiene' }, box, ` ${SITES[site] || site}`));
      }
      kids.push(row);
    }
    // Hands.
    const hands = el('div', { class: 'row hands' }, el('span', { class: 'label', text: 'Mani' }));
    if (info.hands.split || ed.handsSplit) {
      hands.append(
        shapeSelect(info.hands.l, 'Mano sinistra', (v) => change({ op: 'hand', pose: ed.pose, side: 'l', shape: v ?? undefined })),
        shapeSelect(info.hands.r, 'Mano destra', (v) => change({ op: 'hand', pose: ed.pose, side: 'r', shape: v ?? undefined })),
        el('button', { type: 'button', class: 'small', text: 'uguali', title: 'La stessa forma alle due mani (la sinistra)', onclick: () => { ed.handsSplit = false; change({ op: 'hand', pose: ed.pose, shape: info.hands.l ?? undefined }); } }),
      );
    } else {
      hands.append(
        shapeSelect(info.hands.both, 'Mani', (v) => change({ op: 'hand', pose: ed.pose, shape: v ?? undefined })),
        el('button', { type: 'button', class: 'small', text: 'una per mano', title: 'Una forma per ciascuna mano', onclick: () => { ed.handsSplit = true; renderPose(false); } }),
      );
    }
    kids.push(hands);
    // Issues of this pose.
    const issues = el('ul', { class: 'pose-issues' });
    issues.update = () => {
      issues.replaceChildren(...poseIssues(ed.pose).map(([cls, i]) => el('li', { class: `issue ${cls}` }, el('code', { text: i.at.replace(`poses.${ed.pose}`, '') || '·' }), ` ${i.message}`)));
    };
    issues.update();
    kids.push(issues);
    // Joints.
    for (const [title, bases] of GROUPS) {
      const group = el('section', { class: 'group' }, el('h3', { text: title }));
      for (const base of bases) {
        if (byName[base]) {
          const b = jointBlock([byName[base]], JOINTS[base], base, false);
          b.pick = (m) => m[base];
          blocks.push(b);
          group.append(b);
          continue;
        }
        const l = byName[`${base}_l`];
        const r = byName[`${base}_r`];
        if (!l || !r) continue;
        if (l.linked) {
          const b = jointBlock([l, r], `${JOINTS[base]} (i due lati)`, base, true);
          b.pick = (m) => m[`${base}_l`];
          blocks.push(b);
          group.append(b);
        } else {
          for (const [side, j] of [['l', l], ['r', r]]) {
            const b = jointBlock([j], `${JOINTS[base]} ${SIDES[side]}`, j.name, side === 'l');
            b.pick = (m) => m[j.name];
            blocks.push(b);
            group.append(b);
          }
        }
      }
      kids.push(group);
    }
    box.replaceChildren(...kids);
    box.blocks = blocks;
    box.effort = effortRow;
    box.issues = issues;
  }

  // ---- Movement: phases, tempo, reps, contacts ----

  function tempoNumbers() {
    const t = ed.outline?.tempo;
    return t ? t.split(/[-\s:]+/).filter(Boolean) : null;
  }

  function phaseOps(phases, tempo) {
    const ops = [{ op: 'phases', phases }];
    if (tempo) ops.push({ op: 'tempo', value: tempo.join('-') });
    return ops;
  }

  function renderMove() {
    const box = $('pane-move');
    box.replaceChildren();
    if (!ed.outline) {
      box.append(el('p', { class: 'hint', text: 'Il blocco non si legge: correggilo nella scheda Testo.' }));
      return;
    }
    const o = ed.outline;
    const poses = o.poses;
    const tempo = tempoNumbers();
    const run = ed.report?.phases || [];
    const phases = o.phases.map((p) => ({ ...p }));
    const clean = (list) => list.map((p) => Object.fromEntries(Object.entries(p).filter(([, v]) => v !== null && v !== undefined && v !== '')));
    const poseSelect = (value, label, onPick) => {
      const s = el('select', { 'aria-label': label });
      for (const n of poses) s.append(option(n, n, n === value));
      s.addEventListener('change', () => onPick(s.value));
      return s;
    };
    const list = el('ol', { class: 'phases' });
    phases.forEach((p, i) => {
      const set = (patch) => {
        const next = phases.map((x, k) => (k === i ? { ...x, ...patch } : x));
        change({ op: 'phases', phases: clean(next) });
      };
      const what = p.hold
        ? el('span', { class: 'what' }, 'fermo in ', poseSelect(p.hold, `Fase ${i + 1}: posa`, (v) => set({ hold: v })))
        : el('span', { class: 'what' }, poseSelect(p.from, `Fase ${i + 1}: da`, (v) => set({ from: v })), ' → ', poseSelect(p.to, `Fase ${i + 1}: a`, (v) => set({ to: v })));
      const secs = el('input', { type: 'number', min: 0, step: 0.1, value: run[i]?.seconds ?? p.seconds ?? '', 'aria-label': `Fase ${i + 1}: secondi` });
      secs.addEventListener('change', () => {
        const v = Number(secs.value);
        if (!(v >= 0)) return;
        if (tempo && p.seconds == null && i < tempo.length) {
          const t = [...tempo];
          t[i] = String(v);
          change({ op: 'tempo', value: t.join('-') });
        } else {
          set({ seconds: v });
        }
      });
      const kind = el('select', { 'aria-label': `Fase ${i + 1}: tipo` });
      kind.append(option('', p.hold ? 'isometrica (da sé)' : 'dal movimento', !p.kind));
      for (const [k, v] of Object.entries(KINDS)) kind.append(option(k, v, p.kind === k));
      kind.addEventListener('change', () => set({ kind: kind.value || null }));
      const move = (d) => {
        const next = [...phases];
        [next[i], next[i + d]] = [next[i + d], next[i]];
        let t = tempo;
        if (t && t.length === phases.length) {
          t = [...t];
          [t[i], t[i + d]] = [t[i + d], t[i]];
        }
        change(...phaseOps(clean(next), t && t !== tempo ? t : null));
      };
      const drop = () => {
        const next = phases.filter((_, k) => k !== i);
        let t = null;
        if (tempo && tempo.length === phases.length) t = tempo.filter((_, k) => k !== i);
        change(...phaseOps(clean(next), t));
      };
      list.append(el('li', { class: `phase ${run[i]?.kind || ''}` },
        what,
        el('span', { class: 'secs' }, secs, ' s'),
        kind,
        el('span', { class: 'moves' },
          el('button', { type: 'button', class: 'small', text: '↑', 'aria-label': 'Su', disabled: i === 0, onclick: () => move(-1) }),
          el('button', { type: 'button', class: 'small', text: '↓', 'aria-label': 'Giù', disabled: i === phases.length - 1, onclick: () => move(1) }),
          el('button', { type: 'button', class: 'small', text: '✕', 'aria-label': 'Togli la fase', disabled: phases.length === 1, onclick: drop }))));
    });
    const add = (phase) => {
      const next = [...phases, phase];
      const t = tempo && tempo.length === phases.length ? [...tempo, '1'] : null;
      change(...phaseOps(clean(next), t));
    };
    const last = phases.length ? phases[phases.length - 1] : null;
    const lastPose = last ? last.to || last.hold : poses[0];
    const otherPose = poses.find((n) => n !== lastPose) || lastPose;
    box.append(
      el('h3', { text: 'Fasi' }),
      list,
      el('div', { class: 'row' },
        el('button', { type: 'button', text: '+ Movimento', disabled: !poses.length, onclick: () => add({ from: lastPose, to: otherPose }) }),
        el('button', { type: 'button', text: '+ Fermo', disabled: !poses.length, onclick: () => add({ hold: lastPose }) })),
    );
    // Tempo and reps.
    const tempoIn = el('input', { type: 'text', id: 'tempo', value: o.tempo || '', placeholder: '3-1-1-0', spellcheck: 'false' });
    tempoIn.addEventListener('change', () => change({ op: 'tempo', value: tempoIn.value.trim() || undefined }));
    const reps = el('input', { type: 'number', id: 'reps', min: 1, step: 1, value: o.reps });
    reps.addEventListener('change', () => change({ op: 'reps', value: Math.max(1, Math.round(Number(reps.value) || 1)) }));
    box.append(
      el('h3', { text: 'Tempo e ripetizioni' }),
      el('div', { class: 'row' },
        el('label', { for: 'tempo', text: 'Tempo', title: 'Secondi per fase, in ordine (X: esplosivo)' }), tempoIn,
        el('label', { for: 'reps', text: 'Ripetizioni' }), reps),
    );
    // Equipment.
    const gear = (o.equipment || []).map((e) => ({ ...e }));
    const putGear = (list) => change({ op: 'equipment', equipment: clean(list) });
    const glist = el('ul', { class: 'contacts gear' });
    gear.forEach((piece, i) => {
      const kind = GEAR[piece.kind];
      const set = (k, v) => putGear(gear.map((g, j) => (j === i ? { ...g, [k]: v } : g)));
      const kindSel = el('select', { 'aria-label': `Attrezzo ${i + 1}: tipo` });
      for (const [k, v] of Object.entries(GEAR)) kindSel.append(option(k, v.name, k === piece.kind));
      if (!kind) kindSel.append(option(piece.kind, piece.kind, true));
      kindSel.addEventListener('change', () => {
        const k = kindSel.value;
        putGear(gear.map((g, j) => (j === i ? { id: g.id, kind: k, ...(GEAR[k].start || {}) } : g)));
      });
      const idIn = el('input', { type: 'text', value: piece.id, 'aria-label': `Attrezzo ${i + 1}: nome`, spellcheck: 'false', size: 8 });
      idIn.addEventListener('change', () => {
        const id = idIn.value.trim();
        if (!id || id === piece.id) return;
        // The contacts on it follow the new name.
        change(
          { op: 'equipment', equipment: clean(gear.map((g, j) => (j === i ? { ...g, id } : g))) },
          { op: 'contacts', contacts: Object.fromEntries(o.contacts.map(([k, v]) => [k, v === piece.id ? id : v])) },
        );
      });
      const fields = (kind?.fields || []).map((f) => {
        const spec = GEAR_FIELDS[f];
        if (spec.options) {
          const opts = f === 'anchor' && piece.kind === 'suspension'
            ? { front: ANCHORS.front, behind: ANCHORS.behind, above: ANCHORS.above }
            : f === 'hold' && piece.kind === 'chair' ? CHAIR_HOLDS : spec.options;
          const sel = el('select', { 'aria-label': `${piece.id}: ${spec.label}`, title: spec.label });
          if (f !== 'anchor') sel.append(option('', `${spec.label}: predefinita`, piece[f] == null));
          for (const [k, v] of Object.entries(opts)) sel.append(option(k, v, piece[f] === k));
          sel.addEventListener('change', () => set(f, sel.value || undefined));
          return sel;
        }
        const input = el('input', {
          type: 'number', step: spec.step, min: 0, value: piece[f] ?? '', placeholder: 'predef.',
          'aria-label': `${piece.id}: ${spec.label}`, title: spec.title || spec.label, class: 'num',
        });
        input.addEventListener('change', () => {
          const v = input.value === '' ? undefined : Number(input.value);
          set(f, Number.isFinite(v) ? v : undefined);
        });
        return el('span', { class: 'unit' }, input, el('span', { 'aria-hidden': 'true', text: spec.label }));
      });
      glist.append(el('li', {}, kindSel, idIn, ...fields,
        el('button', { type: 'button', class: 'small', text: '✕', 'aria-label': `Togli ${piece.id}`, onclick: () => putGear(gear.filter((_, j) => j !== i)) })));
    });
    const addKind = el('select', { 'aria-label': 'Attrezzo da aggiungere' });
    for (const [k, v] of Object.entries(GEAR)) addKind.append(option(k, v.name, k === 'dumbbell'));
    const addGear = () => {
      const k = addKind.value;
      const base = GEAR[k].id;
      let id = base;
      for (let n = 2; gear.some((g) => g.id === id); n++) id = `${base}${n}`;
      putGear([...gear, { id, kind: k, ...(GEAR[k].start || {}) }]);
    };
    box.append(
      el('h3', { text: 'Attrezzi' }),
      el('p', { class: 'hint', text: 'Un attrezzo compare quando un appoggio è su di lui: «mano destra su manubrio». Campi vuoti: i valori predefiniti.' }),
      glist,
      el('div', { class: 'row' }, addKind, el('button', { type: 'button', text: '+ Attrezzo', onclick: addGear })),
    );
    // Contacts.
    const contacts = o.contacts.map(([k, v]) => [k, v]);
    const ids = (...kinds) => gear.filter((e) => kinds.includes(e.kind)).map((e) => e.id);
    const feetBands = gear.filter((e) => e.kind === 'band' && e.anchor !== 'feet' && e.anchor !== 'hands').map((e) => e.id);
    const surfacesFor = (site) => {
      const s = ['floor', 'mat', ...ids('mat', 'bench', 'box', 'chair')];
      if (site.startsWith('hand')) s.push(...ids('pullup_bar', 'suspension', 'dumbbell', 'kettlebell', 'band'), ...BODY_PLACES);
      if (site.startsWith('foot')) s.push(...ids('suspension'), ...feetBands);
      return [...new Set(s)];
    };
    const putContacts = (list) => change({ op: 'contacts', contacts: Object.fromEntries(list) });
    const clist = el('ul', { class: 'contacts' });
    contacts.forEach(([site, surface], i) => {
      const siteSel = el('select', { 'aria-label': `Appoggio ${i + 1}: parte` });
      for (const [k, v] of Object.entries(SITES)) {
        if (k === site || !contacts.some(([s]) => s === k)) siteSel.append(option(k, v, k === site));
      }
      const surfSel = el('select', { 'aria-label': `Appoggio ${i + 1}: su` });
      const surfaces = surfacesFor(site);
      if (!surfaces.includes(surface)) surfaces.push(surface);
      for (const s of surfaces) surfSel.append(option(s, surfaceName(s, gear), s === surface));
      siteSel.addEventListener('change', () => {
        const next = contacts.map((c, k) => (k === i ? [siteSel.value, surfacesFor(siteSel.value).includes(surface) ? surface : 'floor'] : c));
        putContacts(next);
      });
      surfSel.addEventListener('change', () => putContacts(contacts.map((c, k) => (k === i ? [site, surfSel.value] : c))));
      clist.append(el('li', {}, siteSel, ' su ', surfSel,
        el('button', { type: 'button', class: 'small', text: '✕', 'aria-label': 'Togli l\'appoggio', onclick: () => putContacts(contacts.filter((_, k) => k !== i)) })));
    });
    const free = Object.keys(SITES).find((k) => !contacts.some(([s]) => s === k));
    box.append(
      el('h3', { text: 'Appoggi' }),
      el('p', { class: 'hint', text: 'Le parti appoggiate restano dove le mette la prima posa: il resto del corpo si muove attorno.' }),
      clist,
      el('button', { type: 'button', text: '+ Appoggio', disabled: !free, onclick: () => putContacts([...contacts, [free, 'floor']]) }),
    );
  }

  // ---- Library ----

  function contactWords(c) {
    return Object.entries(c).map(([k, v]) => `${SITES[k] || k} su ${surfaceName(v)}`).join(', ') || 'nessun appoggio';
  }

  function sameContacts(a) {
    const mine = Object.fromEntries(ed.outline?.contacts || []);
    const ka = Object.keys(a).sort();
    const kb = Object.keys(mine).sort();
    return ka.length === kb.length && ka.every((k, i) => k === kb[i] && a[k] === mine[k]);
  }

  function endPreview() {
    if (!ed.libPreview) return;
    ed.libPreview = null;
    if (!viewer().preview(ctx.text())) ctx.load();
    viewer().fit();
    viewer().show_pose(ed.pose || '');
    renderLibrary();
  }

  function preview(p) {
    if (ed.libPreview === p.id) {
      endPreview();
      return;
    }
    const block = JSON.stringify({ poses: { anteprima: p.pose }, phases: [{ hold: 'anteprima', seconds: 1 }], contacts: p.contacts });
    if (!viewer().preview(block)) return;
    ed.libPreview = p.id;
    viewer().fit();
    viewer().show_pose('anteprima');
    renderLibrary();
  }

  function renderLibrary() {
    const box = $('pane-lib');
    if (!ed.lib) ed.lib = JSON.parse(state.mod.library_poses());
    box.replaceChildren(el('p', { class: 'hint', text: 'Pose pronte da cui partire: ognuna è fatta per i suoi appoggi.' }));
    if (!ed.outline) return;
    for (const p of ed.lib) {
      const same = sameContacts(p.contacts);
      const card = el('div', { class: `card${ed.libPreview === p.id ? ' previewing' : ''}` },
        el('div', { class: 'card-head' }, el('b', { text: p.it }), el('button', {
          type: 'button',
          class: 'small',
          'aria-pressed': ed.libPreview === p.id ? 'true' : 'false',
          text: ed.libPreview === p.id ? 'chiudi l\'anteprima' : 'anteprima',
          onclick: () => preview(p),
        })),
        el('p', { text: p.about_it }),
        el('p', { class: `contacts-note${same ? '' : ' differ'}`, text: `Appoggi: ${contactWords(p.contacts)}${same ? '' : ' (diversi da quelli dell\'esercizio)'}` }),
        el('div', { class: 'row' },
          el('button', {
            type: 'button',
            text: 'Aggiungi come posa',
            onclick: () => {
              const name = freshName(p.id);
              change({ op: 'add_pose', name, after: ed.pose || undefined, values: p.pose });
              select(name);
            },
          }),
          ed.pose && el('button', {
            type: 'button',
            text: `Metti in «${ed.pose}»`,
            onclick: () => {
              const values = { ...p.pose };
              if (ed.info?.effort !== null && ed.info?.effort !== undefined) {
                const ordered = { effort: ed.info.effort, ...values };
                change({ op: 'set_pose', name: ed.pose, values: ordered });
              } else {
                change({ op: 'set_pose', name: ed.pose, values });
              }
            },
          }),
          !same && el('button', { type: 'button', text: 'Usa i suoi appoggi', onclick: () => change({ op: 'contacts', contacts: p.contacts }) })));
      box.append(card);
    }
  }

  // ---- Tabs and keys ----

  function showTab(name) {
    ed.tab = name;
    for (const t of TABS) {
      $(`tab-${t}`).setAttribute('aria-selected', t === name ? 'true' : 'false');
      $(`pane-${t}`).hidden = t !== name;
    }
    ctx.tabShown?.(name);
  }
  for (const t of TABS) $(`tab-${t}`).addEventListener('click', () => showTab(t));
  $('status').addEventListener('click', () => showTab('text'));
  $('undo').addEventListener('click', undo);
  $('redo').addEventListener('click', redo);
  document.addEventListener('keydown', (e) => {
    const t = e.target;
    const typing = t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && ['text', 'number'].includes(t.type));
    if ((e.ctrlKey || e.metaKey) && !typing) {
      const k = e.key.toLowerCase();
      if (k === 'z' && !e.shiftKey) {
        e.preventDefault();
        undo();
      } else if ((k === 'z' && e.shiftKey) || k === 'y') {
        e.preventDefault();
        redo();
      }
    } else if (e.key === 'Escape' && !typing) {
      if (ed.libPreview) endPreview();
      else unselect();
    }
  });
  showTab('pose');

  return {
    loaded,
    select,
    unselect,
    /** A new text from outside (a note, an example): history starts over. */
    reset() {
      ed.undo = [];
      ed.redo = [];
      ed.pose = null;
      endPreview();
    },
    /** Per frame: the handles over the body, the playhead. */
    frame(t, rep) {
      placeHandles();
      const head = $('playhead');
      head.hidden = !rep || !!ed.libPreview;
      if (rep) head.style.left = `${(t / rep) * 100}%`;
      $('phase').textContent = ed.libPreview ? 'Anteprima dalla libreria' : ed.pose ? `Posa: ${ed.pose}` : viewer().phase_at(t);
    },
    get pose() {
      return ed.pose;
    },
    get previewing() {
      return !!ed.libPreview;
    },
    commit,
    change,
  };
}
