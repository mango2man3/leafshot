import * as THREE from 'three';
import { cfMatrix } from 'cast/rig.js';

// Keyframe clip sampling and blending for the R15 body. Data comes from tools/export_all.py.
// Easing: exported keyframes are Linear (EasingStyle 0) throughout the clips used here.
const BLEND_TIME = 0.15;
const IDENT = { p: new THREE.Vector3(), q: new THREE.Quaternion(), w: 1 };

function poseOf(p) {
  const pos = new THREE.Vector3(), q = new THREE.Quaternion(), s = new THREE.Vector3();
  cfMatrix(p.cframe).decompose(pos, q, s);
  return { p: pos, q, w: p.weight };
}

const compiled = new WeakMap(); // a clip is only read after it is made, so one copy serves every character
export function compileClip(d) {
  if (compiled.has(d)) return compiled.get(d);
  const clip = compileOnce(d);
  compiled.set(d, clip);
  return clip;
}

function compileOnce(d) {
  const keys = d.keyframes
    .map((k) => ({ t: k.t, poses: new Map(k.poses.map((p) => [p.name, poseOf(p)])) }))
    .sort((a, b) => a.t - b.t);
  fillGaps(keys, d.length, d.loop);
  return { length: d.length, loop: d.loop, keys };
}

// A keyframe need not pose every joint (animation packs' mostly do not): a joint left out, or posed with
// no weight, is on its way from its last pose to its next one, not back at rest.
function fillGaps(keys, length, loop) {
  const posed = new Map(); // joint -> the keyframes that pose it
  keys.forEach((k, i) => {
    for (const [name, pose] of k.poses) {
      if (!(pose.w > 0)) continue;
      if (!posed.has(name)) posed.set(name, []);
      posed.get(name).push(i);
    }
  });
  for (const [name, at] of posed) {
    if (at.length === keys.length) continue;
    const given = at.map((i) => [keys[i].t, keys[i].poses.get(name)]);
    // Round the end of a loop; held still beyond the ends otherwise.
    const [first, last] = [given[0], given[given.length - 1]];
    given.unshift(loop ? [last[0] - length, last[1]] : [-Infinity, first[1]]);
    given.push(loop ? [first[0] + length, first[1]] : [Infinity, last[1]]);
    let next = 1;
    keys.forEach((k, i) => {
      while (next < given.length - 1 && given[next][0] < k.t) next++;
      if (at.includes(i)) return;
      const [t0, a] = given[next - 1], [t1, b] = given[next];
      const share = Number.isFinite(t0) && Number.isFinite(t1) ? Math.min(1, Math.max(0, (k.t - t0) / (t1 - t0 || 1))) : Number.isFinite(t0) ? 0 : 1;
      k.poses.set(name, lerpPose(a, b, share));
    });
  }
}

function lerpPose(a, b, t) {
  return { p: a.p.clone().lerp(b.p, t), q: a.q.clone().slerp(b.q, t), w: a.w + (b.w - a.w) * t };
}

export function mixPoses(a, b, t) {
  const out = new Map();
  const names = new Set([...a.keys(), ...b.keys()]);
  for (const n of names) out.set(n, lerpPose(a.get(n) || IDENT, b.get(n) || IDENT, t));
  return out;
}

export function sample(clip, time) {
  const L = clip.length, keys = clip.keys;
  let t = clip.loop ? ((time % L) + L) % L : Math.min(Math.max(time, 0), L);
  let i = 0;
  while (i < keys.length - 1 && keys[i + 1].t <= t) i++;
  const a = keys[i];
  let bT, bPoses;
  if (i + 1 < keys.length) { bT = keys[i + 1].t; bPoses = keys[i + 1].poses; }
  else if (clip.loop) { bT = L; bPoses = keys[0].poses; }
  else return a.poses;
  const span = bT - a.t;
  if (span <= 0) return a.poses;
  return mixPoses(a.poses, bPoses, Math.min(1, Math.max(0, (t - a.t) / span)));
}

// Override poses replace the base for the names they animate, weighted by Pose.Weight.
function overlay(base, over) {
  const out = new Map(base);
  for (const [n, p] of over) {
    if (p.w <= 0) continue;
    out.set(n, p.w >= 1 ? p : lerpPose(base.get(n) || IDENT, p, p.w));
  }
  return out;
}

const smooth = (t) => t * t * (3 - 2 * t);

export class Animator {
  constructor(rig, clips) {
    this.rig = rig; this.clips = clips;
    this.baseName = null; this.rate = 1; this.t = 0;
    this.base = new Map(); this.prev = null; this.fade = 1;
    this.overName = null; this.overT = 0;
  }
  setBase(name, rate = 1) {
    if (name !== this.baseName) {
      this.prev = this.base; this.fade = 0; this.baseName = name; this.t = 0;
    }
    this.rate = rate;
  }
  setOverride(name, restart = false) {
    if (name !== this.overName || restart) { this.overName = name; this.overT = 0; }
  }
  update(dt) {
    if (this.baseName) {
      this.t += dt * this.rate;
      this.base = sample(this.clips[this.baseName], this.t);
    }
    if (this.fade < 1) this.fade = Math.min(1, this.fade + dt / BLEND_TIME);
    let table = this.base;
    if (this.fade < 1 && this.prev) table = mixPoses(this.prev, this.base, smooth(this.fade));
    if (this.overName) {
      this.overT += dt;
      table = overlay(table, sample(this.clips[this.overName], this.overT));
    }
    // Script-played AnimationTracks go over the character's own, in playing order.
    for (const over of this.extra ?? []) table = overlay(table, over);
    this.rig.applyPose(table);
  }
}
