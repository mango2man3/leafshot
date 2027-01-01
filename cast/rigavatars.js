function localJson(k){return Promise.resolve(data[k])}
// Rigged Roblox avatars, following Best Roblox's pipeline:
// zip -> charzip.readCharacter -> R15 rig (rig.js) -> sampled animation clips (anim.js) -> rig.applyPose.
// Exported avatar meshes are attached to the R15 bones at rest; lower joints of R6 bodies stay stiff,
// so R6 animation clips and R15 animation clips both drive the same 15-bone rig.
import * as THREE from 'three';
import { readCharacter } from 'cast/charzip.js';
import { buildRig, fetchJson } from 'cast/rig.js';
import { compileClip, mixPoses, sample } from 'cast/anim.js';

const BEST = '';
const CLIP_NAMES = ['idle', 'walk', 'jump', 'fall', 'sit', 'toolnone', 'toolslash'];
const RIG_P = localJson(BEST + 'r15.json');
const CLIPSETS = {};
function getClips(kind) {
  if (!CLIPSETS[kind]) {
    CLIPSETS[kind] = Promise.all(CLIP_NAMES.map((n) => localJson(`${BEST}anim/${kind}/${n}.json`).then(compileClip)))
      .then((arr) => Object.fromEntries(CLIP_NAMES.map((n, i) => [n, arr[i]])));
  }
  return CLIPSETS[kind];
}

const STIFF = ['UpperTorso', 'LeftLowerArm', 'LeftHand', 'RightLowerArm', 'RightHand', 'LeftLowerLeg', 'LeftFoot', 'RightLowerLeg', 'RightFoot'];
const S = 1; // mesh height is 5.19 studs; spec.scale fits it to the story height
const FLOOR = -2.35;

function blobType(bytes) {
  if (bytes[0] === 0xff && bytes[1] === 0xd8) return 'image/jpeg';
  if (bytes[8] === 0x57 && bytes[9] === 0x45 && bytes[10] === 0x42 && bytes[11] === 0x50) return 'image/webp';
  return 'image/png';
}

export async function loadRigAvatar(spec, name, project) {
  const [rigData, buffer] = await Promise.all([
    RIG_P,
    fetch(project + spec.zip).then((r) => { if (!r.ok) throw new Error(`missing avatar zip "${spec.zip}"`); return r.arrayBuffer(); }),
  ]);
  const char = await readCharacter(buffer, { height: 5.19, floor: FLOOR });
  const kind = char.r15 ? 'r15' : 'r6';
  const clips = await getClips(kind);
  const rig = buildRig(rigData, false);
  // Remove the rig's own plain block meshes: this avatar's exported meshes replace them.
  for (const obj of Object.values(rig.objs)) for (const ch of [...obj.children]) if (ch.isMesh) obj.remove(ch);
  rig.applyPose(new Map());
  const back = rig.root.matrixWorld.clone().invert();
  const rest = {};
  for (const [n, obj] of Object.entries(rig.objs)) rest[n] = back.clone().multiply(obj.matrixWorld);

  const loader = new THREE.TextureLoader();
  const pics = new Map();
  const used = [...new Set(char.meshes.map((m) => m.texture).filter(Boolean))];
  await Promise.all(used.map(async (tn) => {
    const bytes = char.textures.get(tn); if (!bytes) return;
    const url = URL.createObjectURL(new Blob([bytes], { type: blobType(bytes) }));
    try {
      const tex = await loader.loadAsync(url);
      tex.flipY = false; tex.colorSpace = THREE.SRGBColorSpace; tex.anisotropy = 4;
      pics.set(tn, tex);
    } catch (e) { console.warn(`avatar texture failed (${name}/${tn}): ${e.message}`); }
    finally { URL.revokeObjectURL(url); }
  }));

  let added = 0;
  for (const m of char.meshes) {
    const seg = m.segment;
    if (!rig.objs[seg] || !m.positions?.length) continue;
    const geo = new THREE.BufferGeometry();
    geo.setAttribute('position', new THREE.Float32BufferAttribute(m.positions.slice(), 3));
    if (m.normals?.length) geo.setAttribute('normal', new THREE.Float32BufferAttribute(m.normals.slice(), 3));
    else geo.computeVertexNormals();
    if (m.uvs?.length) geo.setAttribute('uv', new THREE.Float32BufferAttribute(m.uvs.slice(), 2));
    geo.applyMatrix4(rest[seg].clone().invert());
    geo.computeBoundingSphere();
    const map = m.texture ? pics.get(m.texture) || null : null;
    const color = map ? new THREE.Color(0xffffff) : new THREE.Color().setRGB(...(m.color || [0.7, 0.7, 0.7]), THREE.SRGBColorSpace);
    const mat = new THREE.MeshStandardMaterial({ color, map, roughness: .82, metalness: 0, side: THREE.DoubleSide, alphaTest: map ? .08 : 0 });
    const mesh = new THREE.Mesh(geo, mat);
    mesh.castShadow = true; mesh.receiveShadow = true;
    rig.objs[seg].add(mesh);
    added++;
  }
  if (!char.r15) rig.stiff = new Set(STIFF);

  // Best Roblox exports face -Z; blocky-shorts actors face +Z at yaw 0. The rig root sits at the feet.
  const root = new THREE.Group(); root.name = name;
  rig.root.rotation.y = Math.PI;
  rig.root.position.y = -FLOOR; // lift feet from -2.35 to y = 0
  root.add(rig.root);
  const shadow = new THREE.Mesh(new THREE.CircleGeometry(1, 32), new THREE.MeshBasicMaterial({ color: '#000', transparent: true, opacity: .26, depthWrite: false }));
  shadow.rotation.x = -Math.PI / 2; shadow.position.y = 0.025; shadow.scale.set(1.25, .95, 1); root.add(shadow);

  const handSlot = (hand) => {
    // Just in front of and below the hand block (Roblox local front is -Z).
    const slot = new THREE.Object3D(); slot.position.set(0, -0.55, -0.52); hand.add(slot); hand.userData.hand = slot; return hand;
  };
  const c = {
    name, spec, isAvatar: true, isRig: true, r15: char.r15, rig, clips, root, shadow,
    scaleMul: spec.scale ?? 0.9, baseH: spec.height || 4.8, baseW: (spec.height || 4.8) * .7,
    neck: rig.objs.Head,
    armL: handSlot(rig.objs.LeftHand),
    armR: handSlot(rig.objs.RightHand),
  };
  if (!added) console.warn(`avatar "${name}" has no mesh pieces`);
  return c;
}

// ---- pose helpers -----------------------------------------------------------------------------------
const _e = new THREE.Euler(), _q = new THREE.Quaternion(), _p = new THREE.Vector3();
function quat(rx = 0, ry = 0, rz = 0) { _e.set(rx, ry, rz, 'XYZ'); return _q.setFromEuler(_e).clone(); }
function setPose(table, part, rx, ry, rz, w, dx = 0, dy = 0, dz = 0) {
  if (w <= 0 || !part) return;
  const q = quat(rx, ry, rz), p = _p.set(dx, dy, dz).clone();
  if (w >= 1) { table.set(part, { p, q, w: 1 }); return; }
  const b = table.get(part) || { p: new THREE.Vector3(), q: new THREE.Quaternion(), w: 1 };
  table.set(part, { p: b.p.clone().lerp(p, w), q: b.q.clone().slerp(q, w), w: 1 });
}

const ROOT = 'LowerTorso', SPINE = 'UpperTorso', HEAD = 'Head';
const LUA = 'LeftUpperArm', RUA = 'RightUpperArm', LLA = 'LeftLowerArm', RLA = 'RightLowerArm';
const LH = 'LeftHand', RH = 'RightHand';
const LUL = 'LeftUpperLeg', RUL = 'RightUpperLeg', LLL = 'LeftLowerLeg', RLL = 'RightLowerLeg';

// Overlay one action on the sampled base clip. Joint signs: +X swings a hanging limb forward (towards the
// camera), +Z raises the right arm out / -Z raises the left arm out, negative X bends the spine forward.
function rigAction(table, name, lt, u, p, ctx, w) {
  const c = ctx.c, r6 = !c.r15; // R6 bodies have rigid elbows/knees, so those actions use the shoulder alone
  const put = (part, rx = 0, ry = 0, rz = 0, dx = 0, dy = 0, dz = 0) => setPose(table, part, rx, ry, rz, w, dx, dy, dz);
  switch (name) {
    case 'wave': {
      const s = Math.sin(lt * 12);
      if (p.arm === 'L') {
        put(LUA, 0.12, 0, -2.25 - (r6 ? 0.22 * s : 0)); if (!r6) { put(LLA, 0, 0, -0.55 - 0.35 * s); put(LH, 0, 0, -0.1 * s); }
        put(HEAD, 0, 0, -0.06); put(SPINE, 0, 0, -0.03);
      } else {
        put(RUA, 0.12, 0, 2.25 + (r6 ? 0.22 * s : 0)); if (!r6) { put(RLA, 0, 0, 0.55 + 0.35 * s); put(RH, 0, 0, 0.1 * s); }
        put(HEAD, 0, 0, 0.06); put(SPINE, 0, 0, 0.03);
      }
      break;
    }
    case 'cheer': {
      const s = Math.sin(lt * 9), b = Math.abs(s);
      put(LUA, 2.55 + 0.15 * b, 0, -0.35 - 0.12 * b); put(RUA, 2.55 + 0.15 * b, 0, 0.35 + 0.12 * b);
      put(LLA, 0, 0, -0.15); put(RLA, 0, 0, 0.15);
      put(SPINE, 0.08, 0.05 * s, 0); put(HEAD, 0.12, 0, 0.04 * s);
      put(ROOT, 0, 0, 0, 0, 0.22 * b, 0);
      break;
    }
    case 'point': {
      const left = p.arm === 'L', side = p.dir === 'left' ? -1 : p.dir === 'right' ? 1 : 0;
      const rx = p.dir === 'up' ? 2.6 : 1.5;
      put(left ? LUA : RUA, rx, 0, left ? -0.08 : 0.08);
      put(left ? LLA : RLA, 0.05, 0, 0);
      put(SPINE, 0, -0.18 * side + (left ? 0.06 : -0.06), 0);
      put(HEAD, 0, -0.14 * side + (left ? 0.05 : -0.05), 0);
      break;
    }
    case 'dance': {
      const beat = Math.sin(lt * 8), sway = Math.sin(lt * 4), big = Math.abs(beat);
      put(LUA, 1.35 + 0.85 * beat, 0, -0.75 - 0.2 * big); put(RUA, 1.35 - 0.85 * beat, 0, 0.75 + 0.2 * big);
      put(LLA, 0.85 + 0.35 * beat, 0, -0.25); put(RLA, 0.85 - 0.35 * beat, 0, 0.25);
      put(ROOT, 0.06 * beat, 0.28 * sway, 0.05 * sway, 0.06 * sway, 0.12 * big, 0);
      put(SPINE, 0.03, 0.22 * Math.sin(lt * 4 + 0.6), 0);
      put(HEAD, 0.04 * beat, -0.18 * sway, 0.06 * sway);
      put(LUL, 0.32 * Math.max(0, beat), 0, -0.05); put(RUL, 0.32 * Math.max(0, -beat), 0, 0.05);
      if (c.r15) { put(LLL, -0.55 * Math.max(0, beat)); put(RLL, -0.55 * Math.max(0, -beat)); }
      break;
    }
    case 'eat': {
      const k = 0.5 + 0.5 * Math.sin(lt * 7);
      if (r6) {
        put(RUA, 2.10 + 0.12 * k, 0, -0.92); put(RH, 0.15 * k, 0, 0);
        put(HEAD, -0.06 - 0.03 * k, 0.06, 0);
      } else {
        put(RUA, 0.95 + 0.12 * k, 0, -0.28); put(RLA, 1.75 + 0.35 * k, 0, 0); put(RH, 0.15 * k, 0, 0);
        put(HEAD, -0.08 - 0.04 * k, 0.05, 0);
      }
      put(LUA, 0.1, 0, -0.08);
      put(ROOT, 0, 0, 0, 0, 0.02 * Math.abs(Math.sin(lt * 7)), 0);
      break;
    }
    case 'think': {
      const s = Math.sin(lt * 3);
      if (r6) {
        put(RUA, 2.15, 0, -0.9); put(RH, 0.1, 0, 0);
        put(LUA, 0.45, 0, 0.1);
      } else {
        put(RUA, 0.8, 0, -0.32); put(RLA, 1.95, 0, 0); put(RH, 0.1, 0, 0);
        put(LUA, 0.45, 0, -0.05); put(LLA, 1.25, 0, 0.35);
      }
      put(HEAD, 0.08, 0.22, 0.1); put(SPINE, 0, 0.05, 0.02);
      put(ROOT, 0, 0, 0, 0, 0.015 * s, 0);
      break;
    }
    case 'scared': {
      const j = Math.sin(lt * 60), s = Math.sin(lt * 12);
      put(LUA, 1.85 - 0.08 * j, 0, -0.55); put(RUA, 1.85 + 0.08 * j, 0, 0.55);
      put(LLA, 1.15 + 0.1 * j, 0, -0.2); put(RLA, 1.15 - 0.1 * j, 0, 0.2);
      put(SPINE, 0.15, 0, 0.04 * j); put(HEAD, -0.04, 0.05 * Math.sin(lt * 55), 0.03 * j);
      put(ROOT, 0, 0, 0, 0.04 * j, 0.04 * Math.abs(s), 0);
      put(LUL, 0.22, 0, -0.06); put(RUL, 0.16, 0, 0.06);
      if (c.r15) { put(LLL, -0.45, 0, 0); put(RLL, -0.45, 0, 0); }
      break;
    }
    case 'flex': {
      const s = Math.sin(lt * 10), b = 0.5 + 0.5 * s;
      if (r6) {
        put(LUA, 0.25, 0, -2.05 - 0.08 * s); put(RUA, 0.25, 0, 2.05 + 0.08 * s);
        put(LLA, 0, 0, 0); put(RLA, 0, 0, 0);
      } else {
        put(LUA, 0.12, 0, -1.42); put(RUA, 0.12, 0, 1.42);
        put(LLA, 0, 0, -1.38 - 0.08 * s); put(RLA, 0, 0, 1.38 + 0.08 * s);
      }
      put(SPINE, 0.05, 0, 0); put(HEAD, 0.06 + (r6 ? 0.08 : 0), 0, 0);
      put(ROOT, 0, 0, 0, 0, 0.05 * b, 0);
      break;
    }
    case 'nod': {
      const n = Math.sin(lt * 9);
      put(HEAD, -0.28 * n, 0, 0); put(SPINE, -0.04 * n, 0, 0);
      break;
    }
    case 'stretch': {
      const k = Math.sin(Math.PI * clamp01(u * 1.05));
      put(LUA, 2.75 * k, 0, -0.32 * k); put(RUA, 2.75 * k, 0, 0.32 * k);
      put(LLA, 0, 0, -0.08 * k); put(RLA, 0, 0, 0.08 * k);
      put(SPINE, 0.12 * k, 0, 0); put(HEAD, 0.16 * k, 0, 0);
      put(ROOT, 0, 0, 0, 0, 0.12 * k, 0);
      break;
    }
    case 'headshake': {
      const s = Math.sin(lt * 10);
      put(HEAD, 0, 0.42 * s, 0.03 * s); put(SPINE, 0, 0.07 * s, 0);
      break;
    }
    case 'shrug': {
      const k = Math.sin(Math.PI * clamp01(u * 1.15));
      put(LUA, 0.28 * k, 0, -0.55 * k - (r6 ? 0.2 * k : 0)); put(RUA, 0.28 * k, 0, 0.55 * k + (r6 ? 0.2 * k : 0));
      if (!r6) { put(LLA, 1.15 * k, 0, -0.35 * k); put(RLA, 1.15 * k, 0, 0.35 * k); }
      put(HEAD, 0, 0, 0.16 * k); put(ROOT, 0, 0, 0, 0, 0.04 * k, 0);
      break;
    }
    case 'present': {
      put(RUA, 1.05, 0, -0.55); if (!r6) put(RLA, 0.65, 0, 0);
      put(LUA, 0.85, 0, 0.28); if (!r6) put(LLA, 0.4, 0, 0.2);
      put(HEAD, -0.06, -0.04, 0); put(SPINE, -0.03, 0, 0);
      break;
    }
    case 'show': {
      put(LUA, 1.42, 0, -0.22); put(RUA, 1.42, 0, 0.22);
      put(LLA, 0.48, 0, -0.12); put(RLA, 0.48, 0, 0.12);
      put(HEAD, -0.12, 0, 0); put(SPINE, -0.05, 0, 0);
      break;
    }
    case 'jump': {
      const k = Math.sin(Math.PI * u), h = Math.max(0, k);
      put(LUA, 2.35 * h, 0, -0.35 * h); put(RUA, 2.35 * h, 0, 0.35 * h);
      put(LLA, 0.1 * h, 0, 0); put(RLA, 0.1 * h, 0, 0);
      put(LUL, 0.45 * h, 0, -0.05 * h); put(RUL, 0.3 * h, 0, 0.05 * h);
      if (c.r15) { put(LLL, -0.65 * h, 0, 0); put(RLL, -0.55 * h, 0, 0); }
      put(ROOT, 0, 0, 0, 0, 1.35 * k, 0); put(HEAD, 0.08 * h, 0, 0);
      break;
    }
    case 'talk': {
      const s = Math.sin(lt * 5.3);
      put(RUA, 0.55 + 0.18 * s, 0, 0.18); put(RLA, 0.9 + 0.15 * s, 0, 0.1);
      put(HEAD, 0.03 * Math.sin(lt * 7), 0.08 * Math.sin(lt * 3), 0);
      break;
    }
    default: {
      // gentle generic gesture for any other engine action
      const s = Math.sin(lt * 5);
      put(RUA, 0.45 + 0.25 * s, 0, 0.22); put(RLA, 0.8 + 0.2 * s, 0, 0.1);
      put(HEAD, 0.04 * s, 0, 0);
      break;
    }
  }
}
const clamp01 = (x) => Math.max(0, Math.min(1, x));
const clamp = clamp01;

// Per-frame rig animation, driven by the engine's actor plan (movement, base, actions).
export function animateRigAvatar(c, A, t, { moving, vis }) {
  const { rig, clips } = c, ph = A.ph || 0;
  let bs = A.bases?.[0] || { b: 'idle' };
  if (A.bases) for (const b of A.bases) if (t >= b.t) bs = b;

  const idleT = (t + ph) * 0.85;
  let table;
  if (bs.b === 'sit') table = sample(clips.sit, t + ph);
  else table = sample(clips.idle, idleT);
  if (bs.b === 'float') setPose(table, ROOT, 0, 0, 0, 1, 0, 0.3 + 0.2 * Math.sin(t * 2 + ph), 0);

  if (moving) {
    const k = clamp(Math.min((t - moving.t0) / 0.14, (moving.t1 - t) / 0.14)) || 1;
    const rate = moving.kind === 'run' ? 1.75 : moving.kind === 'sneak' ? 0.55 : moving.kind === 'slide' ? 1.5 : 1.08;
    const walkT = (t - moving.t0) * rate + ph * 2.0;
    table = mixPoses(table, sample(clips.walk, walkT), k);
    if (moving.kind === 'run') setPose(table, SPINE, -0.16, 0, 0, k);
    if (moving.kind === 'sneak') setPose(table, SPINE, -0.32, 0, 0, k);
  }

  for (const a of A.acts || []) {
    const lt = t - a.t0; if (lt < 0) continue;
    const fade = Math.max(0.01, a.fade ?? 0.12);
    const held = a.hold && lt > a.dur;
    if (!held && lt > a.dur + fade) continue;
    let w;
    if (a.hold) w = clamp(lt / fade);
    else w = Math.min(clamp(lt / fade), clamp((a.dur - lt) / fade));
    if (w <= 0) continue;
    const u = clamp(lt / Math.max(0.01, a.dur));
    rigAction(table, a.n, lt, u, a.p || {}, { t, dur: a.dur, ph, c }, w);
  }

  // Carry a held prop in front of the body while no action is playing.
  const acting = (A.acts || []).some((a) => t >= a.t0 && (a.hold || t <= a.t0 + a.dur + (a.fade ?? 0.12)));
  if (A.held && A.holdPose !== false && !acting) {
    setPose(table, RUA, 1.05, 0, -0.55, 0.9);
    setPose(table, RLA, 0.65, 0, 0, 0.9);
  }

  rig.applyPose(table);

  if (c.shadow) {
    const lift = Math.max(0, table.get(ROOT)?.p?.y || 0);
    c.shadow.material.opacity = vis ? 0.26 * Math.max(0.2, 1 - lift * 0.28) : 0;
    const sc = 1 + lift * 0.08;
    c.shadow.scale.set(1.25 * sc, 0.95 * sc, 1);
  }
}

export {RIG_P,getClips};