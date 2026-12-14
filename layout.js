export const LIMIT = 1024 * 1024;
export const MIN_W = 64, MIN_H = 36, MAX = 8192;
const encoder = new TextEncoder();
const decoder = new TextDecoder('utf-8', { fatal: true });
const integer = (n, min, max = Number.MAX_SAFE_INTEGER) => Number.isSafeInteger(n) && n >= min && n <= max;

function requireValid(test) {
  if (!test) throw new Error('invalid');
}

function unique(items) {
  const ids = new Set();
  for (const { id } of items) {
    requireValid(typeof id === 'string' && id.length && !ids.has(id));
    ids.add(id);
  }
}

export function readPlan(bytes) {
  requireValid(bytes.byteLength <= LIMIT);
  const plan = JSON.parse(decoder.decode(bytes));
  requireValid(plan.format === 'yuudesk.layout/1' && typeof plan.revision === 'string' &&
    Array.isArray(plan.screens) && plan.screens.length && Object.keys(plan).length === 3);
  unique(plan.screens);
  for (const s of plan.screens) {
    requireValid(integer(s.width, 1, 2147483647) && integer(s.height, 1, 2147483647) &&
      Array.isArray(s.fences) && Object.keys(s).length === 4);
    unique(s.fences);
    for (const f of s.fences) {
      requireValid(Object.keys(f).length === 8 && typeof f.title === 'string' && typeof f.locked === 'boolean' &&
        integer(f.count, 0) && integer(f.width, MIN_W, MAX) && integer(f.height, MIN_H, MAX) &&
        integer(f.x, 0, s.width - f.width) && integer(f.y, 0, s.height - f.height));
    }
  }
  return plan;
}

export async function fromLink(code) {
  if (!globalThis.DecompressionStream) throw new Error('unsupported');
  requireValid(code.length <= 2 * LIMIT && /^[A-Za-z0-9_-]+$/.test(code));
  const binary = atob(code.replaceAll('-', '+').replaceAll('_', '/'));
  const compressed = Uint8Array.from(binary, c => c.charCodeAt(0));
  const reader = new Blob([compressed]).stream().pipeThrough(new DecompressionStream('gzip')).getReader();
  const output = new Uint8Array(LIMIT);
  let size = 0;
  while (true) {
    const { value, done } = await reader.read();
    if (done) return readPlan(output.subarray(0, size));
    if (size + value.length > LIMIT) {
      await reader.cancel();
      throw new Error('invalid');
    }
    output.set(value, size);
    size += value.length;
  }
}

export function serialize(plan) {
  const bytes = encoder.encode(JSON.stringify(plan));
  requireValid(bytes.length <= LIMIT);
  return bytes;
}

export async function returnCode(bytes) {
  const stream = new Blob([bytes]).stream().pipeThrough(new CompressionStream('gzip'));
  const data = new Uint8Array(await new Response(stream).arrayBuffer());
  let text = '';
  for (let i = 0; i < data.length; i += 8192) text += String.fromCharCode(...data.subarray(i, i + 8192));
  return 'YD1:' + btoa(text).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
}

const bound = (value, min, max) => Math.min(max, Math.max(min, Math.round(value)));
export function fit(screen, f, changes, snap = false) {
  if (f.locked) return;
  const grid = n => snap ? Math.round(n / 16) * 16 : n;
  if ('width' in changes) f.width = bound(grid(changes.width), MIN_W, Math.min(MAX, screen.width - f.x));
  if ('height' in changes) f.height = bound(grid(changes.height), MIN_H, Math.min(MAX, screen.height - f.y));
  if ('x' in changes) f.x = bound(grid(changes.x), 0, screen.width - f.width);
  if ('y' in changes) f.y = bound(grid(changes.y), 0, screen.height - f.height);
}

export function intersects(a, b) {
  return a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height;
}

export function conflicts({ fences }) {
  const result = new Set();
  for (let i = 0; i < fences.length; i++) {
    for (let j = i + 1; j < fences.length; j++) {
      if (intersects(fences[i], fences[j])) result.add(i).add(j);
    }
  }
  return result;
}

// Try several cell shapes, reserving every cell touched by a locked fence.
// Commit only a complete arrangement. Favor roomier tiles over a strict aspect ratio.
export function preset(screen, mode) {
  const fixed = screen.fences.filter(f => f.locked);
  const free = screen.fences.filter(f => !f.locked);
  const target = { grid: 1.4, columns: 0.58, rows: 3.6 }[mode];
  if (!free.length) return false;
  let best, score = -Infinity;
  for (const scale of [1, 1.25, 1.6, 2, 3, 4, 6]) {
    const cells = Math.ceil(free.length * scale);
    const optimum = Math.sqrt(cells * screen.width / screen.height / target);
    for (const cols of new Set([1, cells, Math.floor(optimum), Math.ceil(optimum), Math.ceil(Math.sqrt(cells))])) {
      if (cols < 1 || cols > cells) continue;
      const rows = Math.ceil(cells / cols);
      const cw = screen.width / cols, ch = screen.height / rows;
      const gap = Math.min(24, Math.floor(Math.min(cw - MIN_W, ch - MIN_H) / 2));
      if (gap < 0) continue;
      const width = Math.min(MAX, Math.floor(cw) - gap * 2), height = Math.min(MAX, Math.floor(ch) - gap * 2);
      const orientation = mode === 'rows' && rows <= cols || mode === 'columns' && cols <= rows ? 0.2 : 1;
      const quality = orientation * width * height / (1 + Math.abs(Math.log(width / height / target)));
      if (quality <= score) continue;
      const slots = [];
      for (let i = 0; i < cols * rows && slots.length < free.length; i++) {
        const tile = { x: Math.floor(i % cols * cw) + gap, y: Math.floor(Math.floor(i / cols) * ch) + gap, width, height };
        if (!fixed.some(f => intersects(f, tile))) slots.push(tile);
      }
      if (slots.length === free.length) {
        score = quality;
        best = slots;
      }
    }
  }
  if (!best) return false;
  free.forEach((f, i) => Object.assign(f, best[i]));
  return true;
}

export function demoPlan() {
  function fence(id, title, count, x, y, width, height, locked = false) {
    return { id, title, count, x, y, width, height, locked };
  }
  return { format: 'yuudesk.layout/1', revision: 'pocket-demo', screens: [
    { id: 's0', width: 1920, height: 1080, fences: [
      fence('f0', 'Work', 8, 80, 80, 512, 400),
      fence('f1', 'Creative', 6, 656, 80, 416, 400),
      fence('f2', 'Media', 4, 80, 544, 512, 288),
      fence('f3', 'Tools', 6, 1424, 592, 416, 400, true),
    ] },
    { id: 's1', width: 1440, height: 900, fences: [
      fence('f4', 'Reading', 4, 64, 64, 480, 288),
      fence('f5', 'Projects', 5, 64, 416, 480, 400),
    ] },
  ] };
}
