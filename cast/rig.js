import * as THREE from 'three';

// Fetch a JSON asset produced by tools/export_all.py.
// Parsed once: every player who joins builds a character from the same rig and animation files, and
// reading them again each time stalled the game for a moment.
const fetched = new Map();
export function fetchJson(path) {
  if (!fetched.has(path)) {
    fetched.set(path, fetch(path).then((res) => {
      if (!res.ok) throw new Error(path + ': HTTP ' + res.status);
      return res.json();
    }).catch((err) => { fetched.delete(path); throw err; }));
  }
  return fetched.get(path);
}

// Roblox CFrame {pos, rot} (rot is a row-major 3x3) to a Matrix4.
export function cfMatrix(cf) {
  const r = cf.rot, p = cf.pos;
  return new THREE.Matrix4().set(
    r[0], r[1], r[2], p[0],
    r[3], r[4], r[5], p[1],
    r[6], r[7], r[8], p[2],
    0, 0, 0, 1);
}

// Build a BufferGeometry from an exported mesh, scaled per axis by s.
// Normals transform by the inverse scale (then renormalised).
export function meshGeometry(m, s) {
  const n = m.positions.length / 3;
  const pos = new Float32Array(m.positions.length);
  const nor = new Float32Array(m.normals.length);
  for (let i = 0; i < n; i++) {
    for (let k = 0; k < 3; k++) {
      pos[i * 3 + k] = m.positions[i * 3 + k] * s[k];
      nor[i * 3 + k] = m.normals[i * 3 + k] / s[k];
    }
    const x = nor[i * 3], y = nor[i * 3 + 1], z = nor[i * 3 + 2];
    const l = Math.hypot(x, y, z) || 1;
    nor[i * 3] = x / l; nor[i * 3 + 1] = y / l; nor[i * 3 + 2] = z / l;
  }
  const geo = new THREE.BufferGeometry();
  geo.setAttribute('position', new THREE.BufferAttribute(pos, 3));
  geo.setAttribute('normal', new THREE.BufferAttribute(nor, 3));
  if (m.uvs && m.uvs.length) geo.setAttribute('uv', new THREE.BufferAttribute(new Float32Array(m.uvs), 2));
  geo.setIndex(new THREE.BufferAttribute(new Uint32Array(m.indices), 1));
  geo.computeBoundingSphere();
  return geo;
}

function partMaterial(part, lowGpu) {
  const c = part.color || [163, 162, 165];
  const color = new THREE.Color().setRGB(c[0] / 255, c[1] / 255, c[2] / 255, THREE.SRGBColorSpace);
  return lowGpu ? new THREE.MeshBasicMaterial({ color }) : new THREE.MeshStandardMaterial({ color, roughness: 0.75 });
}

const IDENTITY = new THREE.Matrix4();
const ID_Q = new THREE.Quaternion();
const ONE = new THREE.Vector3(1, 1, 1);

// A pose entry {p: Vector3, q: Quaternion, w: weight} to a local transform.
// Weight blends the pose against rest (identity), as Roblox Pose.Weight does.
export function poseMatrix(e) {
  const w = e.w;
  const pos = e.p.clone().multiplyScalar(w);
  const q = ID_Q.clone().slerp(e.q, w);
  return new THREE.Matrix4().compose(pos, q, ONE);
}

// Build the R15 body from tools/export_all.py output. Motor6D rule:
// child = parent * C0 * Pose * inverse(C1). The root (HumanoidRootPart) is the group origin.
export function buildRig(data, lowGpu) {
  const objs = {};
  const root = new THREE.Group();
  root.name = 'HumanoidRootPart';
  objs.HumanoidRootPart = root;
  const loader = new THREE.TextureLoader();
  for (const [name, part] of Object.entries(data.parts)) {
    if (name === 'HumanoidRootPart') continue;
    const obj = new THREE.Object3D();
    obj.name = name;
    obj.matrixAutoUpdate = false;
    if (part.mesh) {
      const mat = partMaterial(part, lowGpu);
      const s = part.size.map((v, i) => v / part.initialSize[i]);
      const mesh = new THREE.Mesh(meshGeometry(part.mesh, s), mat);
      mesh.castShadow = !lowGpu;
      mesh.receiveShadow = !lowGpu;
      obj.add(mesh);
    }
    objs[name] = obj;
  }
  const joints = [];
  for (const j of data.joints) {
    const parent = objs[j.part0], child = objs[j.part1];
    if (!parent || !child) continue;
    // The head mesh is seated with the dynamic-head rig's Neck C1 (see PORT.md).
    let c1 = j.c1;
    if (j.part1 === 'Head' && data.parts.Head && data.parts.Head.neckC1) c1 = data.parts.Head.neckC1;
    const joint = { name: j.name, part: j.part1, parent: j.part0, child, c0: cfMatrix(j.c0), invC1: cfMatrix(c1).invert() };
    parent.add(child);
    joints.push(joint);
  }
  const rig = {
    root, objs, joints,
    // table: Map partName -> {p, q, w}. Missing parts stay at rest.
    applyPose(table) {
      for (const j of joints) {
        const e = this.stiff?.has(j.part) ? null : table.get(j.part);
        const T = e && e.w > 0 ? poseMatrix(e) : IDENTITY;
        j.child.matrix.copy(j.c0).multiply(T).multiply(j.invC1);
      }
      root.updateMatrixWorld(true);
    },
  };
  rig.applyPose(new Map());
  return rig;
}
