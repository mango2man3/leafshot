// A character export zip (OBJ + MTL + pictures, R6 or R15) read into the 15 segments of an R15 body.
// Ported from the owner's earlier project (character-mesh.js, r15-rig.js).

const MAX_ZIP = 32 * 1024 * 1024, MAX_FILE = 48 * 1024 * 1024, MAX_TRIANGLES = 300000;
const decoder = new TextDecoder();
const base = (s) => s.replace(/\\/g, '/').split('/').pop().toLowerCase();

async function inflate(bytes, length) {
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream('deflate-raw'));
  const reader = stream.getReader(), out = new Uint8Array(length);
  let at = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    if (at + value.length > length) { reader.cancel(); throw new Error('zip entry larger than it says'); }
    out.set(value, at);
    at += value.length;
  }
  if (at !== length) throw new Error('truncated zip entry');
  return out;
}

export async function unzip(buffer, keep = /\.(obj|mtl|png|jpe?g|webp)$/i) {
  if (buffer.byteLength > MAX_ZIP) throw new Error('character zip is over 32 MB');
  const d = new DataView(buffer), a = new Uint8Array(buffer);
  let end = -1;
  for (let p = a.length - 22; p >= Math.max(0, a.length - 65557); p--) if (d.getUint32(p, true) === 0x06054b50) { end = p; break; }
  if (end < 0) throw new Error('not a zip file');
  const count = d.getUint16(end + 10, true);
  if (count > 128) throw new Error('too many files in the character zip');
  let p = d.getUint32(end + 16, true), total = 0;
  const files = new Map();
  for (let i = 0; i < count; i++) {
    if (d.getUint32(p, true) !== 0x02014b50) throw new Error('damaged zip');
    const method = d.getUint16(p + 10, true), size = d.getUint32(p + 20, true), length = d.getUint32(p + 24, true);
    const n = d.getUint16(p + 28, true), extra = d.getUint16(p + 30, true), comment = d.getUint16(p + 32, true), at = d.getUint32(p + 42, true);
    const name = decoder.decode(a.subarray(p + 46, p + 46 + n));
    p += 46 + n + extra + comment;
    if (!keep.test(name)) continue;
    total += length;
    if (length > MAX_FILE || total > 2 * MAX_FILE) throw new Error('the unpacked character is too big');
    const start = at + 30 + d.getUint16(at + 26, true) + d.getUint16(at + 28, true);
    const bytes = a.slice(start, start + size);
    if (method !== 0 && method !== 8) throw new Error('unsupported zip compression');
    files.set(base(name), method === 8 ? await inflate(bytes, length) : bytes);
  }
  return files;
}

function parseMtl(text, materials) {
  let m = null;
  for (const line of text.split(/\r?\n/)) {
    const s = line.trim().split(/\s+/), key = s.shift();
    if (key === 'newmtl') materials.set(s.join(' '), m = { color: [1, 1, 1], texture: null });
    else if (m && key === 'Kd') m.color = s.slice(0, 3).map(Number);
    else if (m && key === 'map_Kd') m.texture = base(s.join(' ').replace(/^"|"$/g, ''));
  }
}

// Triangles by object name and material: v = x y z nx ny nz per corner, u = u v per corner.
function parseObj(text) {
  const positions = [], normals = [], uvs = [], groups = [];
  let group = null, material = '', name = 'body', triangles = 0;
  const index = (s, length) => { const n = Number(s); return n < 0 ? length + n : n - 1; };
  for (const line of text.split(/\r?\n/)) {
    const s = line.trim().split(/\s+/), key = s.shift();
    if (key === 'v') positions.push(s.slice(0, 3).map(Number));
    else if (key === 'vn') normals.push(s.slice(0, 3).map(Number));
    else if (key === 'vt') uvs.push(s.slice(0, 2).map(Number));
    else if (key === 'g' || key === 'o') { name = s.join(' '); group = null; }
    else if (key === 'usemtl') { material = s.join(' '); group = null; }
    else if (key === 'f') {
      if (!group) groups.push(group = { name, material, v: [], u: [] });
      const points = s.map((corner) => {
        const q = corner.split('/');
        return { p: positions[index(q[0], positions.length)], u: uvs[index(q[1], uvs.length)], n: normals[index(q[2], normals.length)] };
      });
      for (let i = 1; i < points.length - 1; i++) {
        if (++triangles > MAX_TRIANGLES) throw new Error('the character has too many triangles');
        const t = [points[0], points[i], points[i + 1]];
        if (t.some((q) => !q.p || q.p.some((x) => !Number.isFinite(x)))) throw new Error('the character model has a bad vertex');
        const e = t[1].p.map((v, k) => v - t[0].p[k]), f = t[2].p.map((v, k) => v - t[0].p[k]);
        const cross = [e[1] * f[2] - e[2] * f[1], e[2] * f[0] - e[0] * f[2], e[0] * f[1] - e[1] * f[0]];
        const l = Math.hypot(...cross) || 1;
        for (const q of t) {
          group.v.push(...q.p, ...(q.n ?? cross.map((x) => x / l)));
          group.u.push(q.u?.[0] ?? 0, 1 - (q.u?.[1] ?? 0));
        }
      }
    }
  }
  return groups.filter((g) => g.v.length);
}

function bounds(chunks) {
  const min = [Infinity, Infinity, Infinity], max = [-Infinity, -Infinity, -Infinity];
  for (const g of chunks) {
    for (let i = 0; i < g.v.length; i += 6) for (let k = 0; k < 3; k++) {
      min[k] = Math.min(min[k], g.v[i + k]);
      max[k] = Math.max(max[k], g.v[i + k]);
    }
  }
  return box(min, max);
}
const box = (min, max) => ({ min, max, center: min.map((v, k) => (v + max[k]) / 2) });

const SIDES = ['Left', 'Right'];
const R15 = ['Head', 'UpperTorso', 'LowerTorso', ...SIDES.flatMap((s) => ['UpperArm', 'LowerArm', 'Hand', 'UpperLeg', 'LowerLeg', 'Foot'].map((p) => s + p))];
const CLASSIC = ['Head', 'Torso', 'LeftArm', 'RightArm', 'LeftLeg', 'RightLeg'];
const plain = (name) => name.split(/[.:|]/).pop().toLowerCase().replace(/[^a-z0-9]/g, '');

// Names every body object with its segment. Returns whether it is an R15 body, or throws.
function identify(entities) {
  const named = (list) => entities.filter((e) => {
    e.segment = list.find((s) => s.toLowerCase() === plain(e.name)) ?? null;
    return e.segment;
  });
  let body = named(R15);
  if (body.length >= 14) return { body, r15: true };
  body = named(CLASSIC);
  if (body.length === 6) return { body, r15: false };
  body = entities.filter((e) => /^Player[ _-]?\d+$/i.test(e.name));
  const byX = (a, b) => a.center[0] - b.center[0], byY = (a, b) => a.center[1] - b.center[1];
  if (body.length === 6) {
    const sorted = body.slice().sort(byY), legs = sorted.slice(0, 2).sort(byX), upper = sorted.slice(2);
    const cx = (legs[0].center[0] + legs[1].center[0]) / 2;
    const middle = upper.slice().sort((a, b) => Math.abs(a.center[0] - cx) - Math.abs(b.center[0] - cx)).slice(0, 2).sort(byY);
    const arms = upper.filter((e) => !middle.includes(e)).sort(byX);
    [middle[0], middle[1], arms[0], arms[1], legs[0], legs[1]].forEach((e, i) => { e.segment = ['Torso', 'Head', 'LeftArm', 'RightArm', 'LeftLeg', 'RightLeg'][i]; });
    return { body, r15: false };
  }
  if (body.length === 14 || body.length === 15) {
    const got = identifyPlayer15(body);
    if (got) return { body, r15: true };
  }
  const loose = identifyLoose(entities);
  if (loose) return loose;
  throw new Error('could not tell the body parts of this character apart');
}

// Fifteen numbered pieces (Player1..Player15): the head is the topmost piece, the torso the wide pieces that
// straddle the centre line, and each side's other six pieces are arms above legs by height. This fits slim and
// abstract exports whose limbs hug the middle and whose handles interleave with the body in height.
function identifyPlayer15(body) {
  const byY = (a, b) => a.center[1] - b.center[1];
  const head = body.slice().sort((a, b) => byY(a, b) || (a.chunks.reduce((n, g) => n + g.v.length, 0) - b.chunks.reduce((n, g) => n + g.v.length, 0))).pop();
  const cx = head.center[0];
  const rest = body.filter((e) => e !== head);
  let torso = rest.filter((e) => e.min[0] <= cx && e.max[0] >= cx);
  if (torso.length) {
    const widest = Math.max(...torso.map((e) => e.max[0] - e.min[0]));
    torso = torso.filter((e) => (e.max[0] - e.min[0]) >= widest * 0.5);
  }
  if (torso.length > 2) torso = torso.slice().sort(byY).reverse().slice(0, 2);
  if (torso.length !== 1 && torso.length !== 2) return null;
  const limbs = rest.filter((e) => !torso.includes(e));
  const sides = {
    Left: limbs.filter((e) => e.center[0] < cx).sort(byY).reverse(),
    Right: limbs.filter((e) => e.center[0] >= cx).sort(byY).reverse(),
  };
  if (sides.Left.length !== 6 || sides.Right.length !== 6) return null;
  head.segment = 'Head';
  torso.slice().sort(byY).reverse().forEach((e, i) => { e.segment = i ? 'LowerTorso' : 'UpperTorso'; });
  for (const side of SIDES) sides[side].forEach((e, i) => {
    e.segment = side + ['UpperArm', 'LowerArm', 'Hand', 'UpperLeg', 'LowerLeg', 'Foot'][i];
  });
  return true;
}

// A looser pass for a body the strict rules above do not fit (extra or missing pieces, a hat or accessory kept as its
// own object): the head is the top piece, the torso the biggest piece in the middle, and each side's other pieces are
// split into arms (the upper ones) and legs by height. Every R15 segment is filled, or the answer is null.
function identifyLoose(entities) {
  const byY = (a, b) => a.center[1] - b.center[1];
  const volume = (e) => (e.max[0] - e.min[0]) * (e.max[1] - e.min[1]) * (e.max[2] - e.min[2]);
  if (entities.length < 14) return null;
  const head = entities.slice().sort(byY).pop();
  const cx = head.center[0], width = head.max[0] - head.min[0];
  const rest = entities.filter((e) => e !== head);
  const middle = rest.filter((e) => Math.abs(e.center[0] - cx) < width * 0.8 && e.center[1] < head.center[1]).sort((a, b) => volume(b) - volume(a));
  if (!middle.length) return null;
  const torso = [middle[0]];
  if (middle[1] && volume(middle[1]) > volume(middle[0]) * 0.25) torso.push(middle[1]);
  head.segment = 'Head';
  torso.sort(byY).reverse().forEach((e, i) => { e.segment = i ? 'LowerTorso' : 'UpperTorso'; });
  const limbs = rest.filter((e) => !torso.includes(e));
  for (const side of SIDES) {
    const list = limbs.filter((e) => (e.center[0] < cx ? 'Left' : 'Right') === side).sort(byY).reverse();
    if (list.length < 6) return null;
    const arms = Math.max(3, Math.min(list.length - 3, Math.round(list.length / 2)));
    list.forEach((e, i) => {
      const upper = i < arms;
      const names = upper ? ['UpperArm', 'LowerArm', 'Hand'] : ['UpperLeg', 'LowerLeg', 'Foot'];
      e.segment = side + names[Math.min(upper ? i : i - arms, 2)];
    });
  }
  return { body: entities, r15: true };
}

// The height range of a box, from fraction a to b of the way up.
const slice = (b, a, c) => {
  const h = b.max[1] - b.min[1];
  return box([b.min[0], b.min[1] + h * a, b.min[2]], [b.max[0], b.min[1] + h * c, b.max[2]]);
};

// height: how tall the head and legs are to be, in studs; floor: where the feet stand.
// Returns { r15, nodes: {segment: {min,max,center}}, textures, accessories: how many,
//   meshes: [{segment, item, positions, normals, uvs, color, texture}] }, all placed in the rig root's space.
export async function readCharacter(buffer, { height = 5, floor = -3 } = {}) {
  const files = await unzip(buffer);
  const obj = [...files.keys()].filter((n) => n.endsWith('.obj')).sort((a, b) => files.get(b).length - files.get(a).length)[0];
  if (!obj) throw new Error('there is no character model in this zip');
  const materials = new Map();
  for (const [name, bytes] of files) if (name.endsWith('.mtl')) parseMtl(decoder.decode(bytes), materials);
  const byName = new Map();
  for (const g of parseObj(decoder.decode(files.get(obj)))) {
    if (!byName.has(g.name)) byName.set(g.name, []);
    byName.get(g.name).push(g);
  }
  const entities = [...byName].map(([name, chunks]) => ({ name, chunks, ...bounds(chunks) }));
  const { body, r15 } = identify(entities);

  // One scale and one origin for everything, so the export's proportions are kept.
  const of = (test) => body.filter((e) => test(e.segment)).flatMap((e) => e.chunks);
  const head = bounds(of((s) => s === 'Head')), torso = bounds(of((s) => s.includes('Torso')));
  const legs = bounds(of((s) => /Leg|Foot/.test(s)));
  const tall = head.max[1] - legs.min[1], scale = height / Math.max(0.1, tall);
  const origin = [torso.center[0], legs.min[1] - floor / scale, torso.center[2]];
  for (const e of entities) {
    for (const g of e.chunks) for (let i = 0; i < g.v.length; i += 6) for (let k = 0; k < 3; k++) g.v[i + k] = (g.v[i + k] - origin[k]) * scale;
    Object.assign(e, bounds(e.chunks));
  }

  const nodes = {};
  const part = (segment) => { const own = of((s) => s === segment); return own.length ? bounds(own) : null; };
  if (r15) {
    for (const segment of R15) nodes[segment] = part(segment);
    const hips = (nodes.LeftUpperLeg.max[1] + nodes.RightUpperLeg.max[1]) / 2;
    nodes.LowerTorso ??= box([-0.5, hips, -0.4], [0.5, hips + 0.4, 0.4]);
    if (R15.some((s) => !nodes[s])) throw new Error('the character is missing a body part');
  } else {
    // R6: each limb is one block; its elbow and wrist places are marked off along it.
    nodes.Head = part('Head');
    const t = part('Torso');
    nodes.LowerTorso = slice(t, 0, 0.2);
    nodes.UpperTorso = slice(t, 0.2, 1);
    for (const side of SIDES) {
      const arm = part(side + 'Arm'), leg = part(side + 'Leg');
      if (!arm || !leg) throw new Error('the character is missing a body part');
      [[arm, ['Hand', 'LowerArm', 'UpperArm']], [leg, ['Foot', 'LowerLeg', 'UpperLeg']]].forEach(([whole, names]) => {
        [[0, 0.15], [0.15, 0.55], [0.55, 1]].forEach(([a, b], i) => { nodes[side + names[i]] = slice(whole, a, b); });
      });
    }
  }
  const home = { Torso: 'UpperTorso', LeftArm: 'LeftUpperArm', RightArm: 'RightUpperArm', LeftLeg: 'LeftUpperLeg', RightLeg: 'RightUpperLeg' };

  const meshes = [];
  // item: which accessory a mesh belongs to, or null for the body itself.
  const emit = (segment, g, v, u, item = null) => {
    const material = materials.get(g.material);
    const n = v.length / 6, positions = new Float32Array(n * 3), normals = new Float32Array(n * 3);
    for (let i = 0; i < n; i++) for (let k = 0; k < 3; k++) { positions[i * 3 + k] = v[i * 6 + k]; normals[i * 3 + k] = v[i * 6 + 3 + k]; }
    const texture = material?.texture && files.has(material.texture) ? material.texture : null;
    meshes.push({ segment, item, positions, normals, uvs: new Float32Array(u), color: material?.color ?? [0.7, 0.7, 0.7], texture });
  };
  for (const e of body) for (const g of e.chunks) emit(home[e.segment] ?? e.segment, g, g.v, g.u);

  // Hats, hair and layered clothing carry no joints: each goes with the body part it covers, and a
  // long garment is cut up so that its sleeves and legs move with the limbs.
  // (On an R6 body the elbows and knees are held straight, so the lower pieces move with the upper.)
  const targets = Object.entries(nodes).filter(([s]) => s !== 'Head');
  // What is worn on an arm goes with the part of it at that height: a glove with the hand.
  const onArm = (side, y) => ['UpperArm', 'LowerArm', 'Hand'].map((p) => side + p)
    .reduce((best, s) => (Math.abs(nodes[s].center[1] - y) < Math.abs(nodes[best].center[1] - y) ? s : best));
  const nearest = (p) => targets.reduce((best, [segment, b]) => {
    let d = 0;
    for (let k = 0; k < 3; k++) d += Math.max(b.min[k] - p[k], 0, p[k] - b.max[k]) ** 2 + 0.002 * (p[k] - b.center[k]) ** 2;
    return !best || d < best.d ? { segment, d } : best;
  }, null).segment;
  let accessories = 0;
  const torsoBox = bounds(of((s) => s.includes('Torso'))), headBox = bounds(of((s) => s === 'Head'));
  for (const e of entities) {
    if (body.includes(e) || /humanoidrootpart/i.test(e.name)) continue;
    const item = accessories++;
    const sideways = Math.abs(e.center[0] - torsoBox.center[0]) > (torsoBox.max[0] - torsoBox.min[0]) * 0.45 && e.center[1] < headBox.center[1] - 0.3;
    // (Tall headgear is not one: a garment is centred below the neck.)
    const garment = !sideways && e.max[1] - e.min[1] > height * 0.3 && e.center[1] < headBox.min[1] && Math.abs(e.center[2] - torsoBox.center[2]) < (torsoBox.max[2] - torsoBox.min[2]) / 2 + 0.2;
    const whole = garment ? null
      : sideways ? onArm(e.center[0] < 0 ? 'Left' : 'Right', e.center[1])
        : e.max[1] >= headBox.min[1] - 0.2 ? 'Head' : 'UpperTorso';
    for (const g of e.chunks) {
      const pieces = new Map();
      for (let i = 0; i < g.v.length; i += 18) {
        const segment = whole ?? nearest([0, 1, 2].map((k) => (g.v[i + k] + g.v[i + 6 + k] + g.v[i + 12 + k]) / 3));
        if (!pieces.has(segment)) pieces.set(segment, { v: [], u: [] });
        const piece = pieces.get(segment);
        for (let k = 0; k < 18; k++) piece.v.push(g.v[i + k]);
        for (let k = 0; k < 6; k++) piece.u.push(g.u[i / 3 + k]);
      }
      for (const [segment, piece] of pieces) emit(segment, g, piece.v, piece.u, item);
    }
  }
  const textures = new Map([...files].filter(([n]) => /\.(png|jpe?g|webp)$/.test(n)));
  return { r15, nodes, meshes, textures, accessories };
}
