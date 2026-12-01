(() => {
const $ = id => document.getElementById(id);
const esc = s => String(s ?? '').replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const clone = o => JSON.parse(JSON.stringify(o));
const plural = (n, one, many) => `${n} ${n === 1 ? one : many}`;

const GROUPS = [
  {id:'int', name:'Intensidad', color:'#ffb000'},
  {id:'pos', name:'Posición', color:'#5ccbff'},
  {id:'col', name:'Color', color:'#ff7ac8'},
  {id:'gobo', name:'Gobo', color:'#1fd6ae'},
  {id:'beam', name:'Haz', color:'#b388ff'},
  {id:'foc', name:'Foco', color:'#9bd36b'},
  {id:'ctl', name:'Control', color:'#9a9a9a'},
];
// id, group, Spanish label, English default name, palette label
const ATTRS = [
  ['dimmer','int','Dimmer','Dimmer','Dimmer'], ['shutter','int','Shutter / Strobe','Shutter','Shutter'],
  ['pan','pos','Pan','Pan','Pan'], ['tilt','pos','Tilt','Tilt','Tilt'], ['pan-tilt-speed','pos','Velocidad P/T','Pan/Tilt Speed','Vel. P/T'],
  ['red','col','Rojo','Red','R'], ['green','col','Verde','Green','G'], ['blue','col','Azul','Blue','B'], ['white','col','Blanco','White','W'],
  ['warm-white','col','Blanco cálido','Warm White','WW'], ['cool-white','col','Blanco frío','Cool White','CW'], ['amber','col','Ámbar','Amber','Ámbar'],
  ['uv','col','UV','UV','UV'], ['lime','col','Lima','Lime','Lima'], ['cyan','col','Cian','Cyan','C'], ['magenta','col','Magenta','Magenta','M'],
  ['yellow','col','Amarillo','Yellow','Y'], ['cto','col','CTO','CTO','CTO'], ['color-wheel','col','Rueda de color','Color Wheel','Rueda'],
  ['color-macro','col','Macros de color','Color Macro','Macros'], ['hue','col','Tono','Hue','Tono'], ['saturation','col','Saturación','Saturation','Sat.'],
  ['gobo-wheel','gobo','Rueda de gobos','Gobo Wheel','Rueda'], ['gobo-rotation','gobo','Rotación de gobo','Gobo Rotation','Rotación'],
  ['prism','beam','Prisma','Prism','Prisma'], ['prism-rotation','beam','Rotación de prisma','Prism Rotation','Rot. prisma'],
  ['iris','beam','Iris','Iris','Iris'], ['frost','beam','Frost','Frost','Frost'],
  ['focus','foc','Foco','Focus','Foco'], ['zoom','foc','Zoom','Zoom','Zoom'],
  ['effect','ctl','Efectos','Effects','Efectos'], ['effect-speed','ctl','Velocidad de efectos','Effect Speed','Vel. efectos'],
  ['lamp','ctl','Lámpara','Lamp','Lámpara'], ['reset','ctl','Reset','Reset','Reset'], ['control','ctl','Control','Control','Control'],
  ['generic','ctl','Genérico','Channel','Genérico'],
];
const ATTR = Object.fromEntries(ATTRS.map(([id, g, es, en, short]) => [id, {id, group: g, es, en, short}]));
const INDEXED = new Set(['color-wheel','gobo-wheel','gobo-rotation','prism','prism-rotation']);
const KINDS = [['slot','Slot'],['spin','Giro / rotación'],['index','Posición'],['strobe','Strobe'],['open','Abierto'],['closed','Cerrado'],['proportional','Proporcional'],['other','Función']];
const FKINDS = [['moving-head','Cabeza móvil'],['scanner','Scanner'],['led','LED'],['strobe','Strobo'],['laser','Láser'],['effect','Efecto'],['dimmer','Convencional'],['other','Otro']];
const FORMATS = [['grandma2','grandMA2'],['avolites','Avolites Titan'],['freestyler','FreeStyler DMX'],['dot2','dot2'],['ljbuddy','LJ Buddy']];
const STEPS = [['data','Datos'],['channels','Canales'],['ranges','Rangos'],['cells','Celdas'],['export','Exportar']];

const groupOf = attr => GROUPS.find(g => g.id === (ATTR[attr] || ATTR.generic).group);
const colorOf = attr => groupOf(attr).color;
const esLabel = c => (ATTR[c.attribute] || ATTR.generic).es + (INDEXED.has(c.attribute) ? ` ${c.index || 1}` : '');
const enLabel = (attr, index) => (ATTR[attr] || ATTR.generic).en + (INDEXED.has(attr) ? ` ${index || 1}` : '');

// ---------- ranges templates ----------
const R = (from, to, name, kind, color) => ({from, to, name, kind, ...(color ? {color} : {})});
const WHEEL8 = [['Open','#ffffff'],['Red','#ff2a2a'],['Orange','#ff7f00'],['Yellow','#ffff00'],['Green','#00c000'],['Blue','#2060ff'],['Magenta','#ff00ff'],['UV','#5a00ff']];
const TEMPLATES = {
  'color-wheel': [
    ['Rueda de 8 colores + giro', () => [...WHEEL8.map(([n, c], i) => R(i * 14, i * 14 + 13, n, 'slot', c)), R(112, 255, 'Rainbow', 'spin')]],
    ['Rueda con medios colores', () => { const out = []; let v = 0; WHEEL8.forEach(([n, c], i) => { out.push(R(v, v + 7, n, 'slot', c)); v += 8; if (i < 7) { out.push(R(v, v + 7, `${n}/${WHEEL8[i + 1][0]}`, 'slot', c)); v += 8; } }); out.push(R(v, 255, 'Rainbow', 'spin')); return out; }],
    ['Solo 8 slots', () => WHEEL8.map(([n, c], i) => R(i * 32, i * 32 + 31, n, 'slot', c))],
  ],
  'shutter': [
    ['Cerrado / Strobe / Abierto', () => [R(0, 9, 'Closed', 'closed'), R(10, 19, 'Open', 'open'), R(20, 239, 'Strobe slow-fast', 'strobe'), R(240, 255, 'Open', 'open')]],
    ['Solo strobe', () => [R(0, 9, 'Closed', 'closed'), R(10, 255, 'Strobe slow-fast', 'strobe')]],
  ],
  'gobo-wheel': [
    ['Abierto + 7 gobos + shake', () => [R(0, 9, 'Open', 'slot'), ...Array.from({length: 7}, (_, i) => R(10 + i * 10, 19 + i * 10, `Gobo ${i + 1}`, 'slot')), R(80, 127, 'Gobo shake', 'spin'), R(128, 255, 'Wheel spin', 'spin')]],
  ],
  'gobo-rotation': [
    ['Índice + giro en los dos sentidos', () => [R(0, 127, 'Index', 'index'), R(128, 189, 'Rotation CW', 'spin'), R(190, 193, 'Stop', 'other'), R(194, 255, 'Rotation CCW', 'spin')]],
  ],
  'prism': [['Sin prisma / prisma', () => [R(0, 127, 'Open', 'slot'), R(128, 255, 'Prism', 'slot')]]],
  'prism-rotation': [['Índice + giro', () => [R(0, 127, 'Index', 'index'), R(128, 189, 'Rotation CW', 'spin'), R(190, 193, 'Stop', 'other'), R(194, 255, 'Rotation CCW', 'spin')]]],
  'effect': [['Sin efecto + 8 programas', () => [R(0, 15, 'No effect', 'other'), ...Array.from({length: 8}, (_, i) => R(16 + i * 30, 45 + i * 30, `Program ${i + 1}`, 'other')).map((r, i, a) => i === a.length - 1 ? {...r, to: 255} : r)]]],
  'lamp': [['Lámpara y reset', () => [R(0, 99, 'No function', 'other'), R(100, 149, 'Lamp on', 'other'), R(150, 199, 'Lamp off', 'other'), R(200, 255, 'Reset', 'other')]]],
  'reset': [['Sin función / reset', () => [R(0, 199, 'No function', 'other'), R(200, 255, 'Reset', 'other')]]],
  'control': [['Lámpara y reset', () => [R(0, 99, 'No function', 'other'), R(100, 149, 'Lamp on', 'other'), R(150, 199, 'Lamp off', 'other'), R(200, 255, 'Reset', 'other')]]],
};
TEMPLATES['color-macro'] = [['8 colores fijos + cambio', () => [R(0, 15, 'Off', 'other'), ...WHEEL8.map(([n, c], i) => R(16 + i * 16, 31 + i * 16, n, 'slot', c)), R(144, 255, 'Color change', 'spin')]]];

// ---------- fixture templates ----------
function ch(attr, opts = {}) {
  return {name: opts.name || enLabel(attr, opts.index || 1), attribute: attr, index: INDEXED.has(attr) ? (opts.index || 1) : 0, cell: opts.cell || 0,
    offsets: [0, ...(opts.fine ? [0] : [])], default: opts.def || 0, ranges: opts.tpl ? TEMPLATES[attr][0][1]() : []};
}
function mode(name, chans) { const m = {name, channels: chans}; pack(m); return m; }
function cellsOf(n, attrs) { const out = []; for (let k = 1; k <= n; k++) for (const a of attrs) out.push(ch(a, {cell: k, name: `${ATTR[a].en} ${k}`})); return out; }
const FIXTURE_TEMPLATES = [
  {id:'par-rgb', name:'PAR RGB', desc:'3 canales · rojo, verde, azul', kind:'led', modes: () => [mode('3 ch', [ch('red'), ch('green'), ch('blue')])]},
  {id:'par-rgbw', name:'PAR RGBW + dimmer', desc:'6 canales · dimmer, strobe, RGBW', kind:'led', modes: () => [mode('6 ch', [ch('dimmer'), ch('shutter', {tpl: 1}), ch('red'), ch('green'), ch('blue'), ch('white')])]},
  {id:'spot', name:'Cabeza móvil spot', desc:'14 canales · pan/tilt 16 bit, rueda de color, gobos, prisma, foco', kind:'moving-head', modes: () => [
    mode('Extendido', [ch('pan', {fine: 1, def: 128}), ch('tilt', {fine: 1, def: 128}), ch('pan-tilt-speed'), ch('dimmer'), ch('shutter', {tpl: 1}), ch('color-wheel', {tpl: 1}), ch('gobo-wheel', {tpl: 1}), ch('gobo-rotation', {tpl: 1}), ch('prism', {tpl: 1}), ch('focus', {def: 128}), ch('effect', {tpl: 1}), ch('reset', {tpl: 1})]),
    mode('Básico', [ch('pan', {def: 128}), ch('tilt', {def: 128}), ch('dimmer'), ch('shutter', {tpl: 1}), ch('color-wheel', {tpl: 1}), ch('gobo-wheel', {tpl: 1}), ch('prism', {tpl: 1}), ch('focus', {def: 128}), ch('effect', {tpl: 1})]),
  ]},
  {id:'wash', name:'Wash RGBW con zoom', desc:'13 canales · pan/tilt, RGBW, CTO, zoom', kind:'moving-head', modes: () => [mode('13 ch', [ch('pan', {fine: 1, def: 128}), ch('tilt', {fine: 1, def: 128}), ch('pan-tilt-speed'), ch('dimmer'), ch('shutter', {tpl: 1}), ch('red'), ch('green'), ch('blue'), ch('white'), ch('cto'), ch('zoom')])]},
  {id:'bar', name:'Barra LED de píxeles', desc:'Dimmer, strobe y 8 celdas RGB · después elegís cuántas', kind:'led', modes: () => [mode('26 ch', [ch('dimmer'), ch('shutter', {tpl: 1}), ...cellsOf(8, ['red', 'green', 'blue'])])]},
  {id:'strobe', name:'Strobo', desc:'2 canales · intensidad, velocidad', kind:'strobe', modes: () => [mode('2 ch', [ch('dimmer'), ch('shutter', {tpl: 1, name: 'Strobe'})])]},
  {id:'laser', name:'Láser / efecto', desc:'Programas automáticos, velocidad y color', kind:'laser', modes: () => [mode('4 ch', [ch('effect', {tpl: 1}), ch('effect-speed'), ch('generic', {name: 'Pattern'}), ch('color-macro', {tpl: 1})])]},
  {id:'blank', name:'En blanco', desc:'Empezás sin canales', kind:'other', modes: () => [mode('Modo 1', [])]},
];

// ---------- layout helpers ----------
const sorted = m => [...m.channels].sort((a, b) => a.offsets[0] - b.offsets[0]);
const footprint = m => Math.max(0, ...m.channels.flatMap(c => c.offsets));
function pack(m, order) {
  let o = 1;
  for (const c of order || m.channels) c.offsets = c.offsets.map(() => o++);
}
function compact(m) {
  const used = [...new Set(m.channels.flatMap(c => c.offsets))].sort((a, b) => a - b);
  const map = new Map(used.map((v, i) => [v, i + 1]));
  for (const c of m.channels) c.offsets = c.offsets.map(v => map.get(v));
}
function nextIndex(m, attr, cell, except) {
  if (!INDEXED.has(attr)) return 0;
  const taken = new Set(m.channels.filter(c => c !== except && c.attribute === attr && (c.cell || 0) === cell).map(c => c.index || 1));
  let i = 1; while (taken.has(i)) i++; return i;
}
const baseName = c => c.cell ? c.name.replace(new RegExp(` ${c.cell}$`), '') : c.name;
function cellRuns(m) {
  const by = new Map();
  for (const c of m.channels) if (c.cell) { if (!by.has(c.cell)) by.set(c.cell, []); by.get(c.cell).push(c); }
  return [...by.entries()].sort((a, b) => a[0] - b[0]).map(([cell, chs]) => ({cell, chs: chs.sort((a, b) => a.offsets[0] - b.offsets[0])}));
}

// ---------- state ----------
const DRAFT_KEY = 'lj-buddy-fixture-creator-draft';
const S = {fx: null, mode: 0, step: 'start', sel: null, range: null, tpl: 'spot', targets: new Set(['grandma2', 'avolites', 'freestyler', 'ljbuddy']), checks: null, msg: '', source: ''};
const M = () => S.fx.modes[S.mode];
const selChannel = () => S.fx && M().channels.find(c => c.offsets[0] === S.sel);

let saveTimer;
function changed(full = true) {
  S.checks = null;
  if (S.fx) for (const m of S.fx.modes) if (/^\d+ ch$/.test(m.name)) m.name = `${footprint(m)} ch`;
  clearTimeout(saveTimer);
  saveTimer = setTimeout(() => { try { localStorage.setItem(DRAFT_KEY, JSON.stringify({fx: S.fx, at: Date.now()})); } catch {} }, 400);
  if (full) render();
  else renderSide();
}
function loadDraft() { try { return JSON.parse(localStorage.getItem(DRAFT_KEY)); } catch { return null; } }

function newFixture(tpl) {
  const t = FIXTURE_TEMPLATES.find(x => x.id === tpl);
  S.fx = {manufacturer: '', name: t.id === 'blank' ? 'Nuevo fixture' : t.name, shortName: '', comment: '', kind: t.kind, beamAngle: 0, weightKg: 0, panDegrees: t.kind === 'moving-head' ? 540 : 0, tiltDegrees: t.kind === 'moving-head' ? 270 : 0, modes: t.modes()};
  S.mode = 0; S.sel = null; S.range = null; S.step = 'data'; S.source = '';
  changed();
}
function openFixture(fx, source) {
  S.fx = clone(fx);
  for (const m of S.fx.modes) for (const c of m.channels) { c.ranges = c.ranges || []; c.cell = c.cell || 0; c.index = c.index || 0; c.default = c.default || 0; }
  S.mode = 0; S.sel = null; S.range = null; S.step = 'channels'; S.source = source || '';
  show(true);
  changed();
}
window.openInCreator = openFixture;

// ---------- validation ----------
function maAttr(c) {
  const map = {dimmer:'DIM', shutter:'SHUTTER', pan:'PAN', tilt:'TILT', red:'COLORRGB1', green:'COLORRGB2', blue:'COLORRGB3', amber:'COLORRGB4', white:'COLORRGB5', 'warm-white':'COLORRGB6', 'cool-white':'COLORRGB7', uv:'COLORRGB15', lime:'COLORRGB19', cyan:'CYAN', magenta:'MAGENTA', yellow:'YELLOW', cto:'CTO', zoom:'ZOOM', focus:'FOCUS', iris:'IRIS', frost:'FROST', 'pan-tilt-speed':'POSITIONMSPEED', 'color-macro':'COLORMIXER', effect:'EFFECTMACROS', 'effect-speed':'EFFECTMACRORATE', lamp:'LAMPCONTROL', reset:'FIXTUREGLOBALRESET', hue:'HUE', saturation:'SATURATION'};
  if (INDEXED.has(c.attribute)) return `${c.attribute}${c.index || 1}`;
  return map[c.attribute] || null;
}
function problems(m) {
  const out = [];
  const fp = footprint(m);
  const count = new Map();
  m.channels.forEach(c => c.offsets.forEach(o => count.set(o, (count.get(o) || 0) + 1)));
  const dup = [...count.entries()].filter(([, n]) => n > 1).map(([o]) => o);
  const gaps = []; for (let o = 1; o <= fp; o++) if (!count.has(o)) gaps.push(o);
  if (!m.channels.length) out.push(['bad', 'El modo no tiene canales']);
  if (dup.length) out.push(['bad', `Canales DMX usados dos veces: ${dup.join(', ')}`]);
  if (gaps.length) out.push(['warn', `Canales sin función: ${gaps.join(', ')}`]);
  const byCell = new Map();
  for (const c of m.channels) { const k = maAttr(c); if (!k) continue; const key = (c.cell || 0) + '/' + k; byCell.set(key, (byCell.get(key) || 0) + 1); }
  const rep = [...byCell.entries()].filter(([k, n]) => n > (/\/(DIM|SHUTTER)$/.test(k) ? 2 : 1));
  if (rep.length) out.push(['warn', `grandMA2 no admite atributos repetidos en un módulo (${rep.map(([k]) => k.split('/')[1]).join(', ')}): quedarán como genéricos`]);
  for (const c of m.channels) {
    const rs = c.ranges || [];
    for (let i = 1; i < rs.length; i++) if (rs[i].from <= rs[i - 1].to) { out.push(['bad', `Rangos superpuestos en DMX ${c.offsets[0]} (${esLabel(c)})`]); break; }
  }
  return {list: out, dup, gaps};
}
function fixtureProblems() {
  const out = [];
  if (!S.fx.name.trim()) out.push(['bad', 'Falta el nombre del fixture']);
  S.fx.modes.forEach((m, i) => problems(m).list.forEach(([lvl, t]) => out.push([lvl, S.fx.modes.length > 1 ? `${m.name}: ${t}` : t])));
  return out;
}

// ---------- rendering ----------
const view = () => $('creatorView');

function render() {
  if (!S.fx || S.step === 'start') return renderStart();
  const steps = STEPS.map(([id, name], i) => {
    const cur = STEPS.findIndex(s => s[0] === S.step);
    return `<button class="cr-step${id === S.step ? ' on' : i < cur ? ' done' : ''}" data-step="${id}"><i>${i < cur ? '✓' : i + 1}</i>${name}</button>`;
  }).join('');
  view().innerHTML = `<div class="cr-layout"><nav class="cr-steps"><div class="cr-fxname"><b id="crSideName"></b><span id="crSideMf"></span></div>${steps}
    <button class="cr-step" data-step="start" style="margin-top:8px"><i>+</i>Nuevo / abrir</button>
    <div class="cr-foot" id="crFoot"></div></nav><div class="cr-main" id="crMain"></div></div>`;
  view().querySelectorAll('[data-step]').forEach(b => b.onclick = () => { S.step = b.dataset.step; if (S.step === 'start') renderStart(); else render(); });
  renderSide();
  ({data: renderData, channels: renderChannels, ranges: renderRanges, cells: renderCells, export: renderExport})[S.step]();
}

function renderSide() {
  if (!$('crSideName')) return;
  $('crSideName').textContent = S.fx.name || 'Sin nombre';
  $('crSideMf').textContent = [S.fx.manufacturer, (FKINDS.find(k => k[0] === S.fx.kind) || [])[1]].filter(Boolean).join(' · ');
  const p = fixtureProblems();
  const bad = p.filter(x => x[0] === 'bad').length, warn = p.length - bad;
  $('crFoot').innerHTML = `${bad ? `<span class="cr-bad">● ${plural(bad, 'error', 'errores')}</span>` : warn ? `<span class="cr-warn">● ${plural(warn, 'aviso', 'avisos')}</span>` : '<span class="cr-ok">● Sin errores</span>'}<br>
    ${plural(S.fx.modes.length, 'modo', 'modos')} · ${S.fx.modes.map(footprint).join(' y ')} canales`;
}

function title(h, p, next) {
  const i = STEPS.findIndex(s => s[0] === S.step);
  const prev = i > 0 ? `<button class="ghost" data-go="${STEPS[i - 1][0]}">← ${STEPS[i - 1][1]}</button>` : '';
  const nxt = i < STEPS.length - 1 ? `<button class="primary" data-go="${STEPS[i + 1][0]}">${STEPS[i + 1][1]} →</button>` : '';
  return `<div class="cr-title"><div><h2>${h}</h2><p>${p}</p></div><span class="grow"></span>${next || ''}${prev}${nxt}</div>`;
}
function wireGo(root) { root.querySelectorAll('[data-go]').forEach(b => b.onclick = () => { S.step = b.dataset.go; render(); window.scrollTo(0, 0); }); }

function modeTabs() {
  return `<div class="cr-modes">${S.fx.modes.map((m, i) => `<span class="cr-modetab${i === S.mode ? ' on' : ''}" data-m="${i}" title="Doble clic para renombrar">${esc(m.name)}<span>${footprint(m)} ch</span>${S.fx.modes.length > 1 ? `<button class="x" data-del="${i}" title="Borrar modo">✕</button>` : ''}</span>`).join('')}
    <button class="small ghost" id="crAddMode">+ Modo</button><button class="small ghost" id="crDupMode">Duplicar</button></div>`;
}
function wireModes(root, rerender) {
  root.querySelectorAll('.cr-modetab').forEach(t => {
    t.onclick = e => { if (e.target.closest('.x') || e.target.tagName === 'INPUT') return; S.mode = +t.dataset.m; S.sel = null; S.range = null; rerender(); };
    t.ondblclick = () => {
      const m = S.fx.modes[+t.dataset.m];
      t.innerHTML = `<input value="${esc(m.name)}">`;
      const inp = t.querySelector('input'); inp.focus(); inp.select();
      const done = () => { m.name = inp.value.trim() || m.name; changed(); };
      inp.onblur = done; inp.onkeydown = e => { if (e.key === 'Enter') inp.blur(); if (e.key === 'Escape') { inp.value = m.name; inp.blur(); } };
    };
  });
  root.querySelectorAll('[data-del]').forEach(b => b.onclick = () => {
    const i = +b.dataset.del;
    if (!confirm(`¿Borrar el modo "${S.fx.modes[i].name}"?`)) return;
    S.fx.modes.splice(i, 1); S.mode = Math.min(S.mode, S.fx.modes.length - 1); changed();
  });
  $('crAddMode').onclick = () => { S.fx.modes.push({name: `Modo ${S.fx.modes.length + 1}`, channels: []}); S.mode = S.fx.modes.length - 1; changed(); };
  $('crDupMode').onclick = () => { const m = clone(M()); m.name += ' (copia)'; S.fx.modes.splice(S.mode + 1, 0, m); S.mode++; changed(); };
}

function dmxMap(m, opts = {}) {
  const fp = footprint(m), {dup} = problems(m);
  const owner = new Map();
  for (const c of m.channels) c.offsets.forEach((o, i) => { if (!owner.has(o)) owner.set(o, {c, fine: i > 0}); });
  let html = '';
  for (let o = 1; o <= fp; o++) {
    const s = owner.get(o);
    if (!s) { html += `<span class="cr-cb free" title="DMX ${o}: sin función">${o}</span>`; continue; }
    const tip = `DMX ${o}: ${esLabel(s.c)}${s.fine ? ' (fino)' : ''}${s.c.cell ? ` · celda ${s.c.cell}` : ''}`;
    html += `<button class="cr-cb${s.fine ? ' fine' : ''}${s.c.cell ? ' cell' : ''}${s.c.offsets[0] === S.sel ? ' sel' : ''}${dup.includes(o) ? ' dup' : ''}" style="background:${colorOf(s.c.attribute)}" title="${esc(tip)}" data-goch="${s.c.offsets[0]}">${o}</button>`;
  }
  if (opts.add) html += `<button class="cr-cb add" id="crMapAdd" title="Agregar canal genérico">+</button>`;
  return `<div class="cr-map">${html}</div>`;
}

// ---------- start ----------
function renderStart() {
  S.step = 'start';
  const draft = loadDraft();
  const mini = t => t.modes()[0].channels.flatMap(c => c.offsets.map((_, i) => `<span style="background:${colorOf(c.attribute)};${i ? 'opacity:.5' : ''}"></span>`)).slice(0, 30).join('') || '<span style="background:#333"></span>';
  view().innerHTML = `<div class="cr-main center">
    <div class="cr-title"><div><h2>Nuevo fixture</h2><p>Elegí una plantilla parecida a tu equipo y después la ajustás. También podés abrir uno existente para editarlo.</p></div></div>
    ${draft && draft.fx ? `<section><div class="cr-draft"><div style="flex:1"><div class="cr-label">Borrador guardado</div><b>${esc(draft.fx.manufacturer)} ${esc(draft.fx.name)}</b> <span class="cr-hint">· ${new Date(draft.at).toLocaleString()}</span></div><button class="primary" id="crContinue">Continuar</button></div></section>` : ''}
    <section><div class="cr-label">Plantillas</div><div class="cr-tpls">${FIXTURE_TEMPLATES.map(t => `<button class="cr-tpl${t.id === S.tpl ? ' sel' : ''}" data-tpl="${t.id}"><b>${esc(t.name)}</b><span class="d">${esc(t.desc)}</span><div class="cr-mini">${mini(t)}</div></button>`).join('')}</div></section>
    <section><div class="cr-label">O editar uno existente</div><div class="cr-drop" id="crDrop"><b>Arrastrá un fixture acá o hacé clic para elegirlo</b><br>.pff, .fxt, .xml, .xmlp, .d4 o .json · se abre con todos sus modos</div><div class="cr-msg" id="crOpenMsg"></div></section>
    <div class="cr-row" style="justify-content:flex-end"><button class="primary" id="crUseTpl">Usar “${esc(FIXTURE_TEMPLATES.find(t => t.id === S.tpl).name)}” →</button></div></div>`;
  view().querySelectorAll('[data-tpl]').forEach(b => { b.onclick = () => { S.tpl = b.dataset.tpl; renderStart(); }; b.ondblclick = () => newFixture(b.dataset.tpl); });
  $('crUseTpl').onclick = () => newFixture(S.tpl);
  if ($('crContinue')) $('crContinue').onclick = () => openFixture(draft.fx, '');
  const drop = $('crDrop');
  drop.onclick = () => $('crFile').click();
  ['dragenter', 'dragover'].forEach(t => drop.addEventListener(t, e => { e.preventDefault(); drop.classList.add('over'); }));
  ['dragleave', 'drop'].forEach(t => drop.addEventListener(t, e => { e.preventDefault(); drop.classList.remove('over'); }));
  drop.addEventListener('drop', e => e.dataTransfer.files.length && openFiles([...e.dataTransfer.files]));
}

async function openFiles(files) {
  const body = new FormData();
  for (const f of files) body.append('files', f, f.name);
  const msg = t => { if ($('crOpenMsg')) $('crOpenMsg').innerHTML = t; else if (t) alert(t.replace(/<[^>]+>/g, '')); };
  msg('<span class="cr-hint">Leyendo…</span>');
  try {
    const r = await fetch('/api/inspect', {method: 'POST', body});
    if (!r.ok) throw new Error(await r.text());
    const res = await r.json();
    const fx = (res.fixtures || [])[0];
    if (!fx) { msg(`<span class="cr-bad">${esc(((res.items || [])[0] || {}).error || 'No se encontró ningún fixture en el archivo.')}</span>`); return; }
    openFixture(fx.fixture, fx.sources.join(', '));
    if (res.fixtures.length > 1) alert(`El archivo tiene ${res.fixtures.length} fixtures: se abrió “${fx.fixture.name}”.`);
  } catch (err) { msg(`<span class="cr-bad">${esc(err.message)}</span>`); }
}

// ---------- data ----------
function renderData() {
  const f = S.fx;
  const num = (k, label, unit) => `<label>${label}<input type="number" min="0" step="any" data-k="${k}" value="${f[k] || ''}" placeholder="${unit}"></label>`;
  $('crMain').innerHTML = title('Datos del fixture', 'Lo básico para identificarlo en cada programa.') + `
    <section><div class="cr-form">
      <label>Fabricante<input data-k="manufacturer" value="${esc(f.manufacturer)}" placeholder="Ej: Acme Lighting"></label>
      <label>Nombre<input data-k="name" value="${esc(f.name)}" placeholder="Ej: Spot 150 LED"></label>
      <label>Nombre corto<input data-k="shortName" value="${esc(f.shortName || '')}" maxlength="16" placeholder="Opcional, hasta 16 letras"></label>
      <label>Tipo<select data-k="kind">${FKINDS.map(([id, n]) => `<option value="${id}"${id === f.kind ? ' selected' : ''}>${n}</option>`).join('')}</select></label>
      ${num('beamAngle', 'Ángulo de haz (°)', 'Ej: 15')}${num('weightKg', 'Peso (kg)', 'Ej: 12.5')}${num('panDegrees', 'Recorrido de pan (°)', 'Ej: 540')}${num('tiltDegrees', 'Recorrido de tilt (°)', 'Ej: 270')}
      <label class="wide">Notas<textarea data-k="comment" placeholder="Modo del equipo, versión de firmware, autor…">${esc(f.comment || '')}</textarea></label>
    </div></section>${S.source ? `<div class="cr-hint">Abierto desde: ${esc(S.source)}</div>` : ''}`;
  $('crMain').querySelectorAll('[data-k]').forEach(inp => inp.oninput = () => {
    const k = inp.dataset.k;
    f[k] = inp.type === 'number' ? (parseFloat(inp.value) || 0) : inp.value;
    changed(false);
  });
  wireGo($('crMain'));
}

// ---------- channels ----------
function attrSelect(c) {
  return `<select data-attr>${GROUPS.map(g => `<optgroup label="${g.name}">${ATTRS.filter(a => a[1] === g.id).map(a => `<option value="${a[0]}"${a[0] === c.attribute ? ' selected' : ''}>${a[2]}</option>`).join('')}</optgroup>`).join('')}</select>`;
}
function channelRow(c) {
  const fine = c.offsets.length > 1;
  return `<div class="cr-ch${c.offsets[0] === S.sel ? ' sel' : ''}" style="--gc:${colorOf(c.attribute)}" draggable="true" data-ch="${c.offsets[0]}">
    <span class="cr-grip" title="Arrastrar para mover">⋮⋮</span><span class="cr-addr">DMX ${c.offsets[0]}</span>
    <span class="cr-attr"><span class="dot"></span>${attrSelect(c)}${INDEXED.has(c.attribute) ? `<span class="cr-rb">${c.index || 1}</span>` : ''}</span>
    <input class="name" data-name value="${esc(c.name)}" title="Nombre en los archivos exportados">
    <label class="cr-tog" data-fine title="Agrega un byte fino en el canal siguiente"><span class="cr-sw${fine ? ' on' : ''}"></span>16 bit</label>
    <span class="cr-def" title="Valor al encender"><input type="range" min="0" max="255" value="${c.default || 0}" data-def><b>${c.default || 0}</b></span>
    <span class="cr-acts"><button class="cr-ib" data-ranges>Rangos${(c.ranges || []).length ? ` · ${c.ranges.length}` : ''}</button><button class="cr-ib ghost" data-remove title="Quitar canal">✕</button></span></div>`;
}
function renderChannels() {
  const m = M();
  const p = problems(m);
  const rows = [];
  const owner = new Map();
  for (const c of m.channels) c.offsets.forEach((o, i) => { if (!owner.has(o)) owner.set(o, {c, i}); });
  const fp = footprint(m);
  const runs = cellRuns(m);
  const cellStart = runs.length ? Math.min(...runs.flatMap(r => r.chs.map(c => c.offsets[0]))) : Infinity;
  let cellsShown = false;
  for (let o = 1; o <= fp; o++) {
    const s = owner.get(o);
    if (!s) { rows.push(`<div class="cr-ch gap"><span class="cr-addr">DMX ${o}</span><span class="cr-hint">Sin función</span><button class="cr-ib ghost" data-gap="${o}">Quitar hueco</button></div>`); continue; }
    if (s.c.cell) {
      if (!cellsShown && o >= cellStart) {
        cellsShown = true;
        const first = runs[0].chs;
        rows.push(`<div class="cr-ch cells"><span class="cr-addr">DMX ${cellStart}</span><span><b>${plural(runs.length, 'celda', 'celdas')}</b> <span class="cr-hint">· ${first.map(c => esLabel(c)).join(', ')} en cada una</span></span><button class="cr-ib" data-go="cells">Editar celdas</button></div>`);
      }
      continue;
    }
    if (s.i === 0) rows.push(channelRow(s.c));
    else rows.push(`<div class="cr-ch sub" style="--gc:${colorOf(s.c.attribute)}"><span class="cr-addr">DMX ${o}</span><span class="cr-hint">${esc(esLabel(s.c))} · byte fino</span></div>`);
  }
  const palette = GROUPS.map(g => `<div class="cr-pg" style="--gc:${g.color}"><h4>${g.name}</h4><div class="items">${ATTRS.filter(a => a[1] === g.id && !['warm-white','cool-white','hue','saturation','control'].includes(a[0])).map(a => `<button class="cr-chip" data-add="${a[0]}">${a[4]}</button>`).join('')}${g.id === 'col' ? '<button class="cr-chip" data-add="rgb">RGB</button><button class="cr-chip" data-add="cmy">CMY</button>' : ''}</div></div>`).join('');
  const checks = p.list.length ? p.list.map(([lvl, t]) => `<div class="cr-check"><span class="cr-${lvl}">${lvl === 'bad' ? '✕' : '!'}</span><span>${esc(t)}</span></div>`).join('')
    : `<div class="cr-check"><span class="cr-ok">✓</span><span>${plural(fp, 'canal', 'canales')} sin huecos ni superpuestos</span></div><div class="cr-check"><span class="cr-ok">✓</span><span>Sin conflictos con los formatos</span></div>`;
  $('crMain').innerHTML = title('Canales', 'Agregá atributos desde la paleta y ordenalos arrastrando. El mapa DMX se actualiza solo.') + `
    <section><div class="cr-row" style="justify-content:space-between;margin-bottom:12px">${modeTabs()}<span class="cr-hint">Clic en un casillero para ir al canal</span></div>${dmxMap(m, {add: true})}</section>
    <div class="cr-editor"><div class="cr-chs" id="crChs">${rows.join('') || '<section class="cr-hint">Este modo no tiene canales. Agregá atributos desde la paleta de la derecha.</section>'}</div>
    <div class="cr-side"><section><div class="cr-label">Agregar atributo</div>${palette}</section><section><div class="cr-label">Revisión</div>${checks}</section></div></div>`;
  const root = $('crMain');
  wireGo(root); wireModes(root, render);
  root.querySelectorAll('[data-goch]').forEach(b => b.onclick = () => { S.sel = +b.dataset.goch; const c = selChannel(); if (c && c.cell) { S.step = 'cells'; render(); return; } render(); flash(S.sel); });
  if ($('crMapAdd')) $('crMapAdd').onclick = () => addChannels(['generic']);
  root.querySelectorAll('[data-add]').forEach(b => b.onclick = () => addChannels(b.dataset.add === 'rgb' ? ['red', 'green', 'blue'] : b.dataset.add === 'cmy' ? ['cyan', 'magenta', 'yellow'] : [b.dataset.add]));
  root.querySelectorAll('[data-gap]').forEach(b => b.onclick = () => { compact(m); changed(); });
  root.querySelectorAll('.cr-ch[data-ch]').forEach(row => wireRow(row, m));
}
function flash(off) {
  const el = document.querySelector(`.cr-ch[data-ch="${off}"]`);
  if (!el) return;
  el.scrollIntoView({behavior: 'smooth', block: 'center'});
  el.classList.add('flash'); setTimeout(() => el.classList.remove('flash'), 900);
}
function addChannels(attrs) {
  const m = M();
  let fp = footprint(m);
  for (const a of attrs) {
    const c = {name: '', attribute: a, index: 0, cell: 0, offsets: [++fp], default: ['pan', 'tilt', 'focus'].includes(a) ? 128 : 0, ranges: []};
    c.index = nextIndex(m, a, 0);
    c.name = enLabel(a, c.index);
    if (a === 'pan' || a === 'tilt') c.offsets.push(++fp);
    m.channels.push(c);
    S.sel = c.offsets[0];
  }
  changed();
  flash(S.sel);
}
function wireRow(row, m) {
  const c = m.channels.find(x => x.offsets[0] === +row.dataset.ch);
  row.onclick = e => { if (e.target.closest('button,select,input,label')) return; S.sel = c.offsets[0]; render(); };
  row.querySelector('[data-attr]').onchange = e => {
    const auto = c.name === enLabel(c.attribute, c.index) || !c.name;
    c.attribute = e.target.value;
    c.index = nextIndex(m, c.attribute, c.cell || 0, c);
    if (auto) c.name = enLabel(c.attribute, c.index);
    S.sel = c.offsets[0];
    changed();
  };
  row.querySelector('[data-name]').oninput = e => { c.name = e.target.value; changed(false); };
  const def = row.querySelector('[data-def]');
  def.oninput = () => { c.default = +def.value; def.nextElementSibling.textContent = def.value; changed(false); };
  row.querySelectorAll('[data-fine]').forEach(t => t.onclick = e => {
    e.preventDefault();
    if (c.offsets.length > 1) { c.offsets = [c.offsets[0]]; compact(m); }
    else { const at = c.offsets[0]; for (const x of m.channels) x.offsets = x.offsets.map(o => o > at ? o + 1 : o); c.offsets.push(at + 1); }
    S.sel = c.offsets[0];
    changed();
  });
  row.querySelector('[data-ranges]').onclick = () => { S.sel = c.offsets[0]; S.range = null; S.step = 'ranges'; render(); window.scrollTo(0, 0); };
  row.querySelector('[data-remove]').onclick = () => { m.channels.splice(m.channels.indexOf(c), 1); compact(m); S.sel = null; changed(); };
  row.addEventListener('dragstart', e => { e.dataTransfer.setData('text/plain', String(c.offsets[0])); row.classList.add('drag'); });
  row.addEventListener('dragend', () => row.classList.remove('drag'));
  row.addEventListener('dragover', e => { e.preventDefault(); row.classList.add('over'); });
  row.addEventListener('dragleave', () => row.classList.remove('over'));
  row.addEventListener('drop', e => {
    e.preventDefault(); row.classList.remove('over');
    const from = m.channels.find(x => x.offsets[0] === +e.dataTransfer.getData('text/plain'));
    if (!from || from === c) return;
    const order = sorted(m).filter(x => x !== from);
    order.splice(order.indexOf(c), 0, from);
    pack(m, order);
    S.sel = from.offsets[0];
    changed();
  });
}

// ---------- ranges ----------
function rangeChannels(m) { return sorted(m).filter(c => !c.cell || c.cell === cellRuns(m)[0]?.cell); }
function siblings(m, c) {
  if (!c.cell) return [c];
  const pos = cellRuns(m).find(r => r.cell === c.cell).chs.indexOf(c);
  return cellRuns(m).map(r => r.chs[pos]).filter(x => x && x.attribute === c.attribute);
}
function segStyle(c, r) {
  if (r.kind === 'spin') return 'background:repeating-linear-gradient(90deg,#ff5a5a,#ffd25a 14%,#5aff8c 28%,#5ab4ff 42%,#c85aff 56%,#ff5a5a 70%)';
  if (r.kind === 'strobe') return 'background:repeating-linear-gradient(90deg,#ffe9a8 0 6px,#8a6d1f 6px 12px)';
  if (r.kind === 'closed') return 'background:#2a2a2a';
  if (r.color) return `background:${r.color}`;
  return `background:color-mix(in srgb,${colorOf(c.attribute)} ${r.kind === 'open' ? 90 : 60}%,#111)`;
}
const isDark = hex => { const m = /^#(..)(..)(..)$/.exec(hex || ''); if (!m) return false; const [r, g, b] = m.slice(1).map(x => parseInt(x, 16)); return r * .3 + g * .59 + b * .11 < 90; };
function bar(c) {
  const rs = c.ranges;
  let html = rs.map((r, i) => `<div class="cr-seg${i === S.range ? ' sel' : ''}${r.kind === 'closed' || isDark(r.color) ? ' dark' : ''}" data-seg="${i}" style="left:${r.from / 256 * 100}%;width:${(r.to - r.from + 1) / 256 * 100}%;${segStyle(c, r)}" title="${r.from}–${r.to} ${esc(r.name)}">${esc(r.name)}</div>`).join('');
  for (let i = 0; i < rs.length - 1; i++) if (rs[i].to + 1 === rs[i + 1].from) html += `<span class="cr-handle" data-h="${i}" style="left:${rs[i + 1].from / 256 * 100}%"></span>`;
  return html;
}
function exportPreview(c) {
  const n = c.ranges.length, slots = c.ranges.filter(r => r.kind === 'slot' || r.kind === 'open').length;
  const ma = (() => { const k = maAttr(c); return k ? k.replace('color-wheel', 'COLOR').replace('gobo-wheel', 'GOBO').replace('gobo-rotation', 'GOBO_POS').replace(/^prism-rotation(\d)/, 'EFFECTINDEXROTATE').replace(/^prism(\d)/, 'EFFECTWHEEL') : 'DUMMY'; })();
  const d4 = {dimmer:'Dimmer', shutter:'Shutter', pan:'Pan', tilt:'Tilt', 'color-wheel':`Colour${c.index || 1}`, 'gobo-wheel':`Gobo${c.index || 1}`, 'gobo-rotation':`Gobo${c.index || 1}Rot`, prism:`Prism_${c.index || 1}`}[c.attribute] || (ATTR[c.attribute] || ATTR.generic).en.replace(/ /g, '_');
  const fs = c.attribute === 'color-wheel' && (c.index || 1) <= 2 ? `Color${c.index || 1} · ${slots} imágenes de color generadas`
    : c.attribute === 'gobo-wheel' && (c.index || 1) <= 2 ? `Gobo${c.index || 1} · ${slots} imágenes de gobo genéricas`
    : c.attribute === 'shutter' ? 'Shutter · cerrado, abierto y strobe' : `${c.name || 'canal'} · ${c.ranges.filter(r => r.kind === 'other').length} macros`;
  return `<b>grandMA2</b> ${ma} · ${plural(n, 'ChannelSet', 'ChannelSets')}${slots && INDEXED.has(c.attribute) ? ' + Wheel' : ''}<br><b>Avolites</b> ${esc(d4)} · ${plural(n, 'función', 'funciones')}<br><b>FreeStyler</b> ${esc(fs)}<br><b>LJ Buddy</b> ${c.attribute} · ${plural(n, 'rango', 'rangos')}`;
}
function renderRanges() {
  const m = M();
  const list = rangeChannels(m);
  if (!list.length) { $('crMain').innerHTML = title('Rangos', 'Primero agregá canales en el paso anterior.'); wireGo($('crMain')); return; }
  let c = selChannel();
  if (!c || !list.includes(c)) { c = list.find(x => x.ranges.length || TEMPLATES[x.attribute]) || list[0]; S.sel = c.offsets[0]; }
  const tpls = TEMPLATES[c.attribute] || [];
  const showColor = ['color-wheel', 'color-macro'].includes(c.attribute) || c.ranges.some(r => r.color);
  const picker = `<select id="crPick">${list.map(x => `<option value="${x.offsets[0]}"${x === c ? ' selected' : ''}>DMX ${x.offsets[0]} · ${esc(esLabel(x))}${x.cell ? ' (todas las celdas)' : ''}${x.ranges.length ? ` · ${x.ranges.length}` : ''}</option>`).join('')}</select>`;
  $('crMain').innerHTML = title(`Rangos · ${esc(esLabel(c))}`, `DMX ${c.offsets[0]} · arrastrá los cortes de la barra o escribí los valores${showColor ? '. Cada slot puede tener su color' : ''}.`, picker) + `
    <section><div class="cr-row" style="justify-content:space-between;margin-bottom:10px">${modeTabs()}</div>
      <div class="cr-row" style="justify-content:space-between;margin:14px 0 10px"><div class="cr-label" style="margin:0">Barra 0–255</div>
      <div class="cr-quick">Dividir en <input type="number" id="crN" min="1" max="64" value="${Math.max(2, c.ranges.filter(r => r.kind === 'slot').length || 8)}"><button class="small" id="crSplit">slots iguales</button><button class="small" id="crSpin">+ Giro al final</button><button class="small ghost" id="crClear">Borrar todo</button></div></div>
      <div class="cr-big" id="crBar">${bar(c)}</div>
      <div class="cr-scale">${[0, 32, 64, 96, 128, 160, 192, 224, 255].map(v => `<span>${v}</span>`).join('')}</div>
      <div class="cr-rtable" id="crRows"></div>
      <div class="cr-hint" style="padding:8px 2px"><a style="color:var(--sky);cursor:pointer" id="crAddRange">+ Agregar rango</a>${c.ranges.length ? '' : ' · Un canal sin rangos se exporta como control continuo de 0 a 255.'}</div></section>
    <div class="cr-two"><section><div class="cr-label">Atajos para este tipo de canal</div>
      <div class="cr-quick" style="margin-bottom:10px">${tpls.map((t, i) => `<button data-tplr="${i}">${esc(t[0])}</button>`).join('') || '<span class="cr-hint">No hay atajos para este atributo; armá los rangos a mano o con “Dividir”.</span>'}</div>
      <div class="cr-hint">Los atajos reemplazan los rangos actuales.${c.cell ? ' En canales de celdas, los cambios se aplican a todas las celdas.' : ''}</div></section>
      <section><div class="cr-label">Así se va a exportar</div><div class="cr-preview" id="crPrev">${exportPreview(c)}</div></section></div>`;
  const root = $('crMain');
  wireGo(root); wireModes(root, render);
  $('crPick').onchange = e => { S.sel = +e.target.value; S.range = null; render(); };
  const commit = () => { const sib = siblings(m, c); for (const x of sib) if (x !== c) x.ranges = clone(c.ranges); changed(false); };
  const refreshBar = () => { $('crBar').innerHTML = bar(c); $('crPrev').innerHTML = exportPreview(c); wireBar(); };
  const setRanges = rs => { c.ranges = rs; S.range = null; commit(); render(); };
  const sortFix = () => { c.ranges.sort((a, b) => a.from - b.from); };
  function rows() {
    $('crRows').innerHTML = c.ranges.map((r, i) => `<div class="cr-rr${i === S.range ? ' sel' : ''}" data-r="${i}">
      <span class="num"><input type="number" min="0" max="255" value="${r.from}" data-f>–<input type="number" min="0" max="255" value="${r.to}" data-t></span>
      <input class="n" value="${esc(r.name)}" data-n placeholder="Nombre">
      <select data-k>${KINDS.map(([k, n]) => `<option value="${k}"${k === r.kind ? ' selected' : ''}>${n}</option>`).join('')}</select>
      <span class="cr-color">${showColor ? `<input type="color" value="${r.color || '#888888'}" data-c>${r.color ? `<span>${r.color}</span>` : '<span>sin color</span>'}` : ''}</span>
      <button class="cr-ib ghost" data-x title="Quitar rango">✕</button></div>`).join('');
    $('crRows').querySelectorAll('.cr-rr').forEach(row => {
      const i = +row.dataset.r, r = c.ranges[i];
      row.onclick = e => { if (e.target.closest('input,select,button')) return; S.range = i; rows(); refreshBar(); };
      row.querySelector('[data-f]').onchange = e => { r.from = clampV(+e.target.value); if (r.from > r.to) r.to = r.from; sortFix(); commit(); rows(); refreshBar(); };
      row.querySelector('[data-t]').onchange = e => { r.to = clampV(+e.target.value); if (r.to < r.from) r.from = r.to; sortFix(); commit(); rows(); refreshBar(); };
      row.querySelector('[data-n]').oninput = e => { r.name = e.target.value; commit(); refreshBar(); };
      row.querySelector('[data-k]').onchange = e => { r.kind = e.target.value; commit(); refreshBar(); };
      const col = row.querySelector('[data-c]');
      if (col) col.oninput = e => { r.color = e.target.value; e.target.nextElementSibling.textContent = r.color; commit(); refreshBar(); };
      row.querySelector('[data-x]').onclick = () => { c.ranges.splice(i, 1); S.range = null; commit(); render(); };
    });
  }
  function wireBar() {
    $('crBar').querySelectorAll('[data-seg]').forEach(s => s.onclick = () => { S.range = +s.dataset.seg; rows(); refreshBar(); });
    $('crBar').querySelectorAll('[data-h]').forEach(h => h.onpointerdown = e => {
      e.preventDefault();
      const i = +h.dataset.h, rect = $('crBar').getBoundingClientRect();
      const move = ev => {
        const v = Math.round((ev.clientX - rect.left) / rect.width * 256);
        const a = c.ranges[i], b = c.ranges[i + 1];
        const nv = Math.max(a.from + 1, Math.min(b.to, v));
        a.to = nv - 1; b.from = nv;
        refreshBar();
      };
      const up = () => { window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); commit(); rows(); };
      window.addEventListener('pointermove', move); window.addEventListener('pointerup', up);
    });
  }
  rows(); wireBar();
  $('crSplit').onclick = () => {
    const n = Math.max(1, Math.min(64, +$('crN').value || 1));
    const keep = c.ranges.filter(r => r.kind === 'spin' && r.to === 255)[0];
    const end = keep ? keep.from : 256;
    const w = end / n;
    const out = Array.from({length: n}, (_, i) => {
      const from = Math.round(i * w), to = Math.round((i + 1) * w) - 1;
      const old = c.ranges.filter(r => r.kind === 'slot')[i];
      return R(from, to, old ? old.name : (c.attribute === 'gobo-wheel' ? (i ? `Gobo ${i}` : 'Open') : `Slot ${i + 1}`), 'slot', old && old.color);
    });
    setRanges(keep ? [...out, keep] : out);
  };
  $('crSpin').onclick = () => {
    const rs = c.ranges.filter(r => r.from < 192).map(r => ({...r, to: Math.min(r.to, 191)}));
    setRanges([...rs, R(192, 255, 'Rotation', 'spin')]);
  };
  $('crClear').onclick = () => { if (!c.ranges.length || confirm('¿Borrar todos los rangos de este canal?')) setRanges([]); };
  $('crAddRange').onclick = () => {
    const used = new Array(256).fill(false); c.ranges.forEach(r => { for (let v = r.from; v <= r.to; v++) used[v] = true; });
    let best = null, start = -1;
    for (let v = 0; v <= 256; v++) {
      if (v < 256 && !used[v]) { if (start < 0) start = v; continue; }
      if (start >= 0 && (!best || v - start > best[1] - best[0] + 1)) best = [start, v - 1];
      start = -1;
    }
    if (!best) { alert('Los rangos ya cubren 0–255. Achicá alguno o usá “Dividir”.'); return; }
    c.ranges.push(R(best[0], best[1], 'Nuevo rango', INDEXED.has(c.attribute) ? 'slot' : 'other'));
    sortFix(); S.range = c.ranges.findIndex(r => r.from === best[0]); commit(); render();
  };
  root.querySelectorAll('[data-tplr]').forEach(b => b.onclick = () => {
    if (c.ranges.length && !confirm('Esto reemplaza los rangos actuales. ¿Seguir?')) return;
    setRanges(tpls[+b.dataset.tplr][1]());
  });
}
const clampV = v => Math.max(0, Math.min(255, Math.round(v) || 0));

// ---------- cells ----------
function renderCells() {
  const m = M();
  const runs = cellRuns(m);
  const main = sorted(m).filter(c => !c.cell);
  const template = runs.length ? runs[0].chs : [];
  const n = runs.length;
  const chips = [...main.map(c => [c, false]), ...template.map(c => [c, true])];
  const pxColors = ['#ff3b3b', '#ff9b3b', '#ffe53b', '#5bff5b', '#3bdcff', '#3b6bff', '#9b3bff', '#ff3bc8'];
  $('crMain').innerHTML = title('Celdas / píxeles', 'Para barras y equipos con varias zonas: elegí qué canales forman una celda y cuántas veces se repite.') + `
    <section><div class="cr-row" style="justify-content:space-between">${modeTabs()}</div></section>
    <section><div class="cr-label">1 · Canales de una celda</div>
      <div class="cr-block">${chips.map(([c, inCell], i) => `<button class="cr-bchip${inCell ? ' in' : ''}" data-chip="${i}"><i style="background:${colorOf(c.attribute)}"></i>${esc(baseName(c))}${inCell ? ' ✓' : ''}</button>`).join('') || '<span class="cr-hint">Este modo no tiene canales.</span>'}</div>
      <div class="cr-hint" style="margin-top:8px">Los que no marcás quedan en el módulo principal (afectan a todo el equipo). Al cambiar las celdas el modo se ordena: primero los canales generales y después las celdas.</div></section>
    <section><div class="cr-row" style="gap:28px"><div><div class="cr-label">2 · Cantidad de celdas</div>
      <div class="cr-stepper"><button id="crMinus">−</button><input id="crCount" type="number" min="0" max="128" value="${n}"><button id="crPlus">+</button></div></div>
      <div class="cr-hint" style="max-width:420px">0 celdas = equipo sin píxeles. Cada celda repite los canales marcados, uno detrás del otro.</div></div></section>
    <section><div class="cr-label">Resultado · ${plural(footprint(m), 'canal', 'canales')}</div>${dmxMap(m)}
      ${n ? `<div class="cr-pixels" style="margin-top:14px">${runs.map((r, i) => { const offs = r.chs.flatMap(c => c.offsets); return `<div class="cr-px" style="background:${pxColors[i % 8]}">${r.cell}<br>${Math.min(...offs)}–${Math.max(...offs)}</div>`; }).join('')}</div>
      <div class="cr-hint" style="margin-top:8px">Vista previa con el canal de inicio y fin de cada celda.</div>` : '<div class="cr-hint" style="margin-top:10px">Sin celdas.</div>'}</section>`;
  const root = $('crMain');
  wireGo(root); wireModes(root, render);
  const rebuild = (tplChans, count) => {
    const mainNow = sorted(m).filter(c => !c.cell && !tplChans.includes(c));
    const released = template.filter(c => !tplChans.includes(c)).map(c => ({...clone(c), cell: 0, name: baseName(c)}));
    const out = [...mainNow, ...released];
    const base = tplChans.map(c => ({...clone(c), cell: 0, name: baseName(c)}));
    for (let k = 1; k <= count; k++) for (const t of base) {
      const c = clone(t);
      c.cell = k; c.name = `${t.name} ${k}`;
      out.push(c);
    }
    if (!count) out.push(...base);
    m.channels = out;
    for (const c of m.channels) if (INDEXED.has(c.attribute)) c.index = nextIndex(m, c.attribute, c.cell, c);
    pack(m, out);
    changed();
  };
  root.querySelectorAll('[data-chip]').forEach(b => b.onclick = () => {
    const [c, inCell] = chips[+b.dataset.chip];
    const tpl = inCell ? template.filter(x => x !== c) : [...template, c];
    rebuild(tpl, tpl.length ? Math.max(n, 1) : 0);
  });
  const setCount = v => rebuild(template.length ? template : [], Math.max(0, Math.min(128, v)));
  $('crMinus').onclick = () => setCount(n - 1);
  $('crPlus').onclick = () => setCount(Math.max(n, template.length ? n : 0) + 1);
  $('crCount').onchange = e => setCount(+e.target.value || 0);
  root.querySelectorAll('[data-goch]').forEach(b => b.onclick = () => { S.sel = +b.dataset.goch; S.step = 'ranges'; render(); });
}

// ---------- export ----------
let checking = false;
async function check() {
  if (checking) return;
  checking = true;
  const targets = FORMATS.map(f => f[0]);
  try {
    const r = await fetch('/api/check', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({fixture: S.fx, targets})});
    if (!r.ok) throw new Error(await r.text());
    S.checks = Object.fromEntries((await r.json()).results.map(x => [x.format, x]));
  } catch (err) { S.checks = {error: err.message}; }
  checking = false;
  if (S.step === 'export') renderExport();
}
async function exportTo(targets, label) {
  S.msg = `<span class="cr-hint">Generando ${label}…</span>`; renderExport();
  try {
    const r = await fetch('/api/export', {method: 'POST', headers: {'Content-Type': 'application/json'}, body: JSON.stringify({fixture: S.fx, targets})});
    if (!r.ok) throw new Error(await r.text());
    const res = await r.json();
    if (!res.download) throw new Error('No se generó ningún archivo.');
    location.href = `/api/download/${res.download}`;
    S.msg = `<span class="cr-ok">✓ Listo: ${plural(res.files, 'archivo', 'archivos')} en tu carpeta de Descargas.</span>`;
  } catch (err) { S.msg = `<span class="cr-bad">${esc(err.message)}</span>`; }
  if (S.step === 'export') renderExport();
}
function renderExport() {
  if (!$('crMain')) return;
  if (!S.checks) check();
  const p = fixtureProblems(), bad = p.filter(x => x[0] === 'bad');
  const cards = FORMATS.map(([id, name]) => {
    const r = S.checks && S.checks[id];
    const warns = r ? r.warnings : [];
    const status = !S.checks ? '<span class="cr-status cr-hint">Revisando…</span>' : S.checks.error ? '<span class="cr-status cr-bad">Error</span>'
      : warns.length ? `<span class="cr-status cr-warn">${plural(warns.length, 'aviso', 'avisos')}</span>` : '<span class="cr-status cr-ok">Completo</span>';
    const files = id === 'dot2' ? 'mismo .xml que grandMA2' : r ? r.files.join('<br>') : '';
    return `<button class="cr-fmt${S.targets.has(id) ? ' on' : ''}" data-fmt="${id}"><div class="top"><span class="cr-box">${S.targets.has(id) ? '✓' : ''}</span><b>${name}</b>${status}</div>
      <div class="file">${files}</div>${warns.length ? `<ul>${warns.map(w => `<li>${esc(w)}</li>`).join('')}</ul>` : ''}</button>`;
  }).join('');
  const n = S.targets.size;
  const nFiles = S.checks && !S.checks.error ? [...S.targets].reduce((s, t) => s + ((S.checks[t] || {}).files || []).length, 0) : 0;
  $('crMain').innerHTML = title('Exportar', 'Elegí uno o varios programas. Antes de exportar ves qué va a quedar distinto en cada uno.') + `
    ${bad.length ? `<section>${bad.map(([, t]) => `<div class="cr-check"><span class="cr-bad">✕</span><span>${esc(t)}</span></div>`).join('')}<div class="cr-hint" style="margin-top:6px">Corregí estos errores antes de exportar.</div></section>` : ''}
    <section><div class="cr-formats">${cards}</div></section>
    <section><div class="cr-row" style="justify-content:space-between"><div><div class="cr-label">Destino</div><span class="cr-hint">Se guarda ${nFiles > 1 ? `un .zip con ${nFiles} archivos` : 'el archivo'} en</span> <b style="font-size:13px">Descargas</b></div>
      <div class="cr-row"><button class="ghost" id="crDraft">Guardar borrador (.json)</button><button class="primary" id="crExport"${!n || bad.length ? ' disabled' : ''}>Exportar ${plural(n, 'formato', 'formatos')}</button></div></div>
      <div class="cr-msg">${S.msg || ''}</div></section>`;
  const root = $('crMain');
  wireGo(root);
  root.querySelectorAll('[data-fmt]').forEach(b => b.onclick = () => { const id = b.dataset.fmt; S.targets.has(id) ? S.targets.delete(id) : S.targets.add(id); S.msg = ''; renderExport(); });
  $('crExport').onclick = () => exportTo([...S.targets], 'archivos');
  $('crDraft').onclick = () => exportTo(['ljbuddy'], 'el borrador');
}

// ---------- shell ----------
function show(creating) {
  document.body.classList.toggle('creating', creating);
  $('creatorView').hidden = !creating;
  $('convertView').hidden = creating;
  $('navCreate').classList.toggle('on', creating);
  $('navConvert').classList.toggle('on', !creating);
  if (creating && !$('crMain') && !view().innerHTML) S.fx ? render() : renderStart();
}
const fileInput = document.createElement('input');
fileInput.type = 'file'; fileInput.id = 'crFile'; fileInput.hidden = true; fileInput.accept = '.pff,.fxt,.xml,.xmlp,.d4,.json';
fileInput.onchange = () => { if (fileInput.files.length) openFiles([...fileInput.files]); fileInput.value = ''; };
document.body.appendChild(fileInput);
$('navConvert').onclick = () => show(false);
$('navCreate').onclick = () => show(true);
$('crOpen').onclick = () => fileInput.click();
$('crSave').onclick = () => { if (!S.fx) return; S.step = 'export'; render(); exportTo(['ljbuddy'], 'el borrador'); };
})();
