import { languages, t } from './i18n.js';
import { LIMIT, MIN_W, MIN_H, MAX, demoPlan, readPlan, fromLink, serialize, returnCode, fit, conflicts, preset } from './layout.js';

const $ = selector => document.querySelector(selector);
const all = selector => document.querySelectorAll(selector);
const board = $('#board'), list = $('#list'), sheet = $('#sheet');
const keys = ['x', 'y', 'width', 'height'];
let plan = demoPlan(), demo = true, display = 0, selected = 0, drag;
let original = structuredClone(plan);
const current = () => plan.screens[display];
const active = () => current().fences[selected];
const past = [], future = [];

function node(tag, className, text) {
  const el = document.createElement(tag);
  if (className) el.className = className;
  if (text !== undefined) el.textContent = text;
  return el;
}

function icon(name) {
  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  const use = document.createElementNS(svg.namespaceURI, 'use');
  use.setAttribute('href', `./assets/icons.svg#${name}`);
  svg.setAttribute('aria-hidden', 'true');
  svg.append(use);
  return svg;
}
all('[data-icon]').forEach(el => el.replaceWith(icon(el.dataset.icon)));

let toastTimer;
function notify(key) {
  clearTimeout(toastTimer);
  $('#toast').textContent = t(key);
  $('#toast').hidden = false;
  toastTimer = setTimeout(() => $('#toast').hidden = true, 4200);
}

// A gesture is one history entry. Only geometry is ever restored.
function snapshot() {
  return { display, selected, rects: current().fences.map(({ x, y, width, height }) => ({ x, y, width, height })) };
}

function commit(before) {
  if (before.rects.some((rect, i) => keys.some(k => rect[k] !== current().fences[i][k]))) {
    past.push(before);
    if (past.length > 60) past.shift();
    future.length = 0;
  }
  paint();
}

function restore(state) {
  display = state.display;
  selected = state.selected;
  state.rects.forEach((rect, i) => Object.assign(current().fences[i], rect));
  render();
}

function travel(from, to) {
  if (drag || !from.length) return;
  const state = from.pop();
  display = state.display;
  selected = state.selected;
  to.push(snapshot());
  restore(state);
}
$('#undo').onclick = () => travel(past, future);
$('#redo').onclick = () => travel(future, past);
document.addEventListener('keydown', e => {
  if (sheet.open || e.target.matches('input, select') || drag) return;
  if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'z') {
    e.preventDefault();
    if (e.shiftKey) travel(future, past);
    else travel(past, future);
  }
});

function change(values) {
  if (!active() || drag) return;
  const before = snapshot();
  fit(current(), active(), values);
  commit(before);
}
for (const key of keys) {
  const input = $('#' + key);
  input.onchange = () => {
    if (Number.isFinite(input.valueAsNumber)) change({ [key]: input.valueAsNumber });
    else paint();
  };
  input.onkeydown = e => { if (e.key === 'Enter') input.blur(); };
}

for (const [i, key] of ['left', 'center', 'right', 'top', 'middle', 'bottom'].entries()) {
  const button = node('button');
  button.dataset.label = key;
  button.style.setProperty('--position', ['start', 'center', 'end'][i % 3]);
  button.append(node('span'));
  button.onclick = () => {
    const axis = i < 3 ? 'width' : 'height';
    change({ [i < 3 ? 'x' : 'y']: (current()[axis] - active()[axis]) * (i % 3) / 2 });
  };
  $('.alignment').append(button);
}

function startDrag(event, index) {
  if (drag || !event.isPrimary || event.button !== 0) return;
  selected = index;
  paint();
  if (active().locked) return;
  const target = event.currentTarget;
  target.setPointerCapture(event.pointerId);
  drag = { id: event.pointerId, before: snapshot(), resizing: event.target.classList.contains('handle'),
    x: event.clientX, y: event.clientY, rect: board.getBoundingClientRect() };
}

board.onpointermove = e => {
  if (drag?.id !== e.pointerId) return;
  const dx = (e.clientX - drag.x) * current().width / drag.rect.width;
  const dy = (e.clientY - drag.y) * current().height / drag.rect.height;
  const f = drag.before.rects[selected];
  const values = drag.resizing ? { width: f.width + dx, height: f.height + dy } : { x: f.x + dx, y: f.y + dy };
  fit(current(), active(), values, $('#snap').checked && !e.altKey);
  paint();
};
board.onpointerup = board.onpointercancel = board.onlostpointercapture = e => {
  if (drag?.id !== e.pointerId) return;
  const before = drag.before;
  drag = null;
  if (e.type === 'pointerup') commit(before);
  else restore(before);
};

function nudge(e, index) {
  const step = e.shiftKey ? 16 : 1;
  const { x, y } = current().fences[index];
  const values = { ArrowLeft: { x: x - step }, ArrowRight: { x: x + step }, ArrowUp: { y: y - step }, ArrowDown: { y: y + step } }[e.key];
  if (!values || drag) return;
  e.preventDefault();
  selected = index;
  change(values);
}

// The wire format includes counts, never the user's shortcuts. Use local illustrations.
const symbols = [
  ['briefcase', 'document-text', 'mail', 'calendar', 'folder', 'pie-chart', 'chatbubble', 'book', 'cloud'],
  ['color-palette', 'pencil', 'layers', 'camera', 'images', 'cube', 'sparkles'],
  ['play', 'musical-notes', 'film', 'headset', 'videocam'],
  ['settings', 'terminal', 'build', 'calculator', 'time', 'compass', 'code-slash'],
];

function render() {
  const s = current();
  $('#screen').replaceChildren(...plan.screens.map((_, i) => new Option(`${t('display')} ${i + 1}`, i)));
  $('#screen').selectedIndex = display;
  $('#screenName').textContent = $('#screen').selectedOptions[0].text;
  $('#size').textContent = `${s.width} × ${s.height} DIP`;
  $('#source').textContent = t(demo ? 'demo' : 'imported');
  $('#total').textContent = s.fences.length;
  $('#empty').hidden = !!s.fences.length;
  $('#inspector').hidden = !active();
  $('#presets').disabled = !s.fences.some(f => !f.locked);
  board.style.setProperty('--ratio', s.width / s.height);
  board.replaceChildren();
  list.replaceChildren();
  s.fences.forEach((f, i) => {
    const group = symbols[i % symbols.length];
    const title = f.title || f.id;
    const label = `${title} · ${t('items')}: ${f.count}${f.locked ? ' · ' + t('locked') : ''}`;
    const tile = node('button', 'tile');
    const caption = node('span', 'caption');
    caption.append(node('bdi', '', title));
    if (f.locked) caption.append(icon('lock-closed'));
    const apps = node('span', 'apps');
    for (let j = 0; j < Math.min(f.count, 24); j++) {
      const app = node('span');
      app.append(icon(group[1 + j % (group.length - 1)]));
      apps.append(app);
    }
    tile.append(caption, apps);
    if (!f.locked) tile.append(node('span', 'handle'));
    else tile.classList.add('fixed');
    tile.onpointerdown = e => startDrag(e, i);
    const row = node('button', 'row');
    const badge = node('span', 'badge');
    badge.append(icon(group[0]));
    row.append(badge, node('bdi', '', title), node('span', 'count', f.count));
    if (f.locked) row.append(icon('lock-closed'));
    const mark = icon('alert-circle');
    mark.classList.add('warning');
    row.append(mark);
    for (const el of [tile, row]) {
      el.setAttribute('aria-label', label);
      el.onclick = () => { if (!drag) { selected = i; paint(); } };
      el.onkeydown = e => nudge(e, i);
    }
    board.append(tile);
    list.append(row);
  });
  paint();
}

function paint() {
  const s = current(), hits = conflicts(s);
  $('#undo').disabled = !past.length;
  $('#redo').disabled = !future.length;
  const check = $('#check');
  if (check.dataset.count !== String(hits.size)) {
    check.dataset.count = hits.size;
    check.classList.toggle('error', !!hits.size);
    check.replaceChildren(icon(hits.size ? 'alert-circle' : 'checkmark-circle'), hits.size ? `${t('conflict')}: ${hits.size}` : t('clean'));
  }
  s.fences.forEach((f, i) => {
    const tile = board.children[i];
    for (const el of [tile, list.children[i]]) {
      el.setAttribute('aria-pressed', i === selected);
      el.classList.toggle('overlap', hits.has(i));
    }
    Object.assign(tile.style, { left: f.x / s.width * 100 + '%', top: f.y / s.height * 100 + '%',
      width: f.width / s.width * 100 + '%', height: f.height / s.height * 100 + '%' });
  });
  const f = active();
  if (!f) return;
  $('fieldset').disabled = f.locked;
  $('#locked').hidden = !f.locked;
  const maximums = [s.width - f.width, s.height - f.height, Math.min(MAX, s.width - f.x), Math.min(MAX, s.height - f.y)];
  keys.forEach((k, i) => Object.assign($('#' + k), { min: [0, 0, MIN_W, MIN_H][i], max: maximums[i], value: f[k] }));
}

$('#screen').onchange = e => {
  if (drag) return;
  display = Number(e.target.value);
  selected = 0;
  render();
};

function translate(lang) {
  document.documentElement.lang = lang;
  $('#language').value = lang;
  all('[data-t]').forEach(el => el.textContent = t(el.dataset.t));
  all('[data-label]').forEach(el => {
    el.title = t(el.dataset.label);
    el.setAttribute('aria-label', el.title);
  });
  delete $('#check').dataset.count;
  render();
}
const storageKey = 'yuudesk-pocket-language';
$('#language').onchange = e => {
  translate(e.target.value);
  try { localStorage.setItem(storageKey, e.target.value); } catch { /* private browsing */ }
};
let language;
try { language = localStorage.getItem(storageKey); } catch { /* use system preference */ }
translate(languages.includes(language) ? language : navigator.language.startsWith('vi') ? 'vi' : navigator.language.startsWith('zh') ? 'zh-CN' : 'en');

function show(id, key) {
  if (drag) return;
  all('dialog section').forEach(el => el.hidden = el.id !== id);
  $('#sheetTitle').textContent = t(key);
  sheet.showModal();
}
$('#close').onclick = () => sheet.close();
$('#help').onclick = () => show('guide', 'help');
$('#demo').onclick = () => load(demoPlan(), true);
$('#presets').onclick = () => show('arrange', 'presets');
all('[data-preset]').forEach(button => button.onclick = () => {
  const before = snapshot();
  sheet.close();
  if (preset(current(), button.dataset.preset)) commit(before);
  else notify('noRoom');
});

function load(next, sample = false) {
  if (past.length && !confirm(t('replace'))) return;
  sheet.close();
  demo = sample;
  plan = next;
  original = structuredClone(next);
  display = selected = 0;
  drag = null;
  past.length = future.length = 0;
  render();
}
$('#open').onclick = () => $('#file').click();
$('#file').onchange = async e => {
  const file = e.target.files[0];
  e.target.value = '';
  if (!file) return;
  if (file.size > LIMIT) return notify('invalid');
  try { load(readPlan(await file.arrayBuffer())); } catch { notify('invalid'); }
};

let incomingRevision = 0;
async function receive(code) {
  if (code === null) return;
  const revision = ++incomingRevision;
  $('#toast').textContent = '';
  try {
    const next = await fromLink(code);
    if (revision === incomingRevision) load(next);
  } catch (error) {
    if (revision === incomingRevision) notify(error.message === 'unsupported' ? 'unsupported' : 'invalid');
  }
}
window.addEventListener('hashchange', () => receive(takeLayout()));
receive(incomingLayout);
incomingLayout = null;

$('#export').onclick = () => {
  if (drag) return;
  // Match Windows: pre-existing overlaps between untouched fences are allowed.
  let count = 0;
  for (const [screenIndex, screen] of plan.screens.entries()) {
    const hits = conflicts(screen);
    count += hits.size;
    for (const index of hits) {
      const base = original.screens[screenIndex].fences[index];
      if (keys.some(k => screen.fences[index][k] !== base[k])) {
        display = screenIndex;
        selected = index;
        render();
        notify('resolve');
        return;
      }
    }
  }
  let bytes;
  try { bytes = serialize(plan); } catch { return notify('invalid'); }
  const file = new File([bytes], 'yuudesk.layout.json', { type: 'application/json' });
  $('#sendInfo').textContent = t(demo ? 'demoInfo' : 'sendInfo');
  $('#warning').textContent = count ? `${t('conflict')}: ${count}` : '';
  const result = $('#result');
  result.textContent = '';
  const copy = $('#copy');
  copy.hidden = !globalThis.CompressionStream || !navigator.clipboard?.writeText;
  // Prepare before the click so writeText runs inside the user activation on iOS.
  if (!copy.hidden) {
    copy.disabled = true;
    returnCode(bytes).then(code => {
      if (!sheet.open || $('#send').hidden || pending !== bytes) return;
      copy.onclick = async () => {
        try { await navigator.clipboard.writeText(code); result.textContent = t('copied'); }
        catch { result.textContent = t('failed'); }
      };
      copy.disabled = false;
    }).catch(() => copy.hidden = true);
  }
  $('#share').hidden = !navigator.canShare?.({ files: [file] });
  $('#share').onclick = async () => {
    try { await navigator.share({ files: [file] }); }
    catch (error) { if (error.name !== 'AbortError') result.textContent = t('failed'); }
  };
  $('#download').onclick = () => {
    const link = node('a');
    link.download = file.name;
    link.href = URL.createObjectURL(file);
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 60000);
  };
  show('send', 'export');
  pending = bytes;
};

let pending;
sheet.onclose = () => {
  pending = null;
  $('#copy').onclick = $('#share').onclick = $('#download').onclick = null;
};

if ('serviceWorker' in navigator) navigator.serviceWorker.register('./sw.js').catch(() => {});
