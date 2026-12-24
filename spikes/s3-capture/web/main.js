// Spike S3: the S2 stage, plus a readable clock, as something to record.
import * as THREE from 'three';
import { OutlineEffect } from 'three/addons/effects/OutlineEffect.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const { invoke } = window.__TAURI__.core;
const renderer = new THREE.WebGLRenderer({ canvas: document.querySelector('#stage'), antialias: true });
renderer.shadowMap.enabled = true;
const effect = new OutlineEffect(renderer, { defaultThickness: 0.004, defaultColor: [0.12, 0.08, 0.1] });

const steps = new THREE.DataTexture(new Uint8Array([90, 170, 255]), 3, 1, THREE.RedFormat);
steps.minFilter = steps.magFilter = THREE.NearestFilter;
steps.needsUpdate = true;
const toon = (options) => new THREE.MeshToonMaterial({ gradientMap: steps, ...options });

const COLOURS = [0xe8503a, 0x3b8eea, 0x56b85c, 0xf5c731, 0xc8824b, 0x7ad7f0, 0x8b63d2, 0xf28bb2, 0x8fa3b8, 0x434a9e, 0xe0c0a0];

function drawnTexture(draw) {
  const picture = document.createElement('canvas');
  picture.width = picture.height = 512;
  draw(picture.getContext('2d'));
  const texture = new THREE.CanvasTexture(picture);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

// Four faces in a 2 x 2 grid. Showing another part of the texture changes the expression.
function faceTexture() {
  return drawnTexture((g) => {
    for (let i = 0; i < 4; i++) {
      const x = (i % 2) * 256;
      const y = Math.floor(i / 2) * 256;
      g.fillStyle = '#201418';
      for (const eye of [70, 186]) {
        g.beginPath();
        g.ellipse(x + eye, y + 90, 24, i === 1 ? 5 : 34, 0, 0, 7);
        g.fill();
      }
      g.beginPath();
      g.ellipse(x + 128, y + 180, 34, [6, 6, 16, 30][i], 0, 0, 7);
      g.fill();
    }
  });
}

function room(scene, detailed) {
  scene.background = new THREE.Color(0xf3e3cf);
  scene.add(new THREE.HemisphereLight(0xffffff, 0xc9a98c, 1.4));
  const sun = new THREE.DirectionalLight(0xffffff, 2);
  sun.position.set(4, 9, 6);
  sun.castShadow = true;
  sun.shadow.mapSize.set(1024, 1024);
  Object.assign(sun.shadow.camera, { left: -7, right: 7, top: 7, bottom: -7 });
  scene.add(sun);
  const spot = new THREE.PointLight(0xffd9a0, 12, 5); // the soft light on the speaker
  spot.position.set(0, 3, 0);
  scene.add(spot);

  const add = (geometry, colour, x, y, z) => {
    const mesh = new THREE.Mesh(geometry, toon({ color: colour }));
    mesh.position.set(x, y, z);
    mesh.receiveShadow = mesh.castShadow = true;
    scene.add(mesh);
    return mesh;
  };
  add(new THREE.PlaneGeometry(16, 12), 0xd9b48f, 0, 0, 0).rotation.x = -Math.PI / 2;
  add(new THREE.PlaneGeometry(16, 6), 0xf0d0b0, 0, 3, -5);
  const round = detailed ? 128 : 32;
  add(new THREE.CylinderGeometry(1, 1, 0.12, round, detailed ? 40 : 1), 0x9a6238, 0, 0.75, 0).scale.set(3.2, 1, 1.5);
  add(new THREE.CylinderGeometry(0.4, 0.7, 0.7, round, detailed ? 40 : 1), 0x7d4d2a, 0, 0.35, 0);
  for (const [x, z] of seats()) {
    add(new THREE.CylinderGeometry(0.32, 0.26, 0.45, round, detailed ? 20 : 1), 0xb5784a, x, 0.225, z);
  }
  return spot;
}

// The user's seat, then ten agents, from the formula in PRD STG-03.
function seats() {
  const gap = 0.8;
  const places = [[-4.2, 0]];
  for (let i = 0; i < 10; i++) {
    const angle = Math.PI + gap / 2 + ((2 * Math.PI - gap) * (i + 0.5)) / 10;
    places.push([4.2 * Math.cos(angle), 2.4 * Math.sin(angle)]);
  }
  return places;
}

// One skinned mesh: [bone, parent, bone position, size, position in the bone, width and height segments]
const PARTS = [
  ['body', null, [0, 0.45, 0], [0.38, 0.42, 0.34], [0, 0.35, 0], 56, 40],
  ['head', 'body', [0, 0.7, 0], [0.42, 0.38, 0.38], [0, 0.35, 0], 64, 44],
  ['armL', 'body', [0.32, 0.5, 0], [0.1, 0.24, 0.1], [0.06, -0.14, 0.05], 28, 20],
  ['armR', 'body', [-0.32, 0.5, 0], [0.1, 0.24, 0.1], [-0.06, -0.14, 0.05], 28, 20],
  ['legL', 'body', [0.17, 0.08, 0.2], [0.13, 0.12, 0.24], [0, 0, 0.12], 28, 20],
  ['legR', 'body', [-0.17, 0.08, 0.2], [0.13, 0.12, 0.24], [0, 0, 0.12], 28, 20],
  ['earL', 'head', [0.25, 0.62, 0], [0.09, 0.25, 0.07], [0.03, 0.15, 0], 24, 16],
  ['earR', 'head', [-0.25, 0.62, 0], [0.09, 0.25, 0.07], [-0.03, 0.15, 0], 24, 16],
  ['tail', 'body', [0, 0.15, -0.3], [0.1, 0.1, 0.28], [0, 0.05, -0.2], 24, 16],
];

function character(colour, index) {
  const bones = {};
  const list = [];
  const pieces = PARTS.map(([name, parent, at, size, offset, across, down], i) => {
    const bone = (bones[name] = new THREE.Bone());
    bone.position.set(...at);
    if (parent) bones[parent].add(bone);
    list.push(bone);
    bone.updateWorldMatrix(true, false);
    const piece = new THREE.SphereGeometry(1, across, down);
    piece.scale(...size).translate(...offset).applyMatrix4(bone.matrixWorld);
    // Blend a little with the parent bone, as a real character does at its joints.
    const other = parent ? PARTS.findIndex((p) => p[0] === parent) : i;
    const count = piece.attributes.position.count;
    piece.setAttribute('skinIndex', new THREE.Uint16BufferAttribute(Array.from({ length: count }, () => [i, other, 0, 0]).flat(), 4));
    piece.setAttribute('skinWeight', new THREE.Float32BufferAttribute(Array.from({ length: count }, () => [0.85, 0.15, 0, 0]).flat(), 4));
    return piece;
  });
  const css = '#' + new THREE.Color(colour).getHexString();
  const map = drawnTexture((g) => {
    g.fillStyle = css;
    g.fillRect(0, 0, 512, 512);
    g.fillStyle = '#fff1dc';
    g.beginPath();
    g.ellipse(128, 300, 70, 110, 0, 0, 7);
    g.fill();
  });
  const mesh = new THREE.SkinnedMesh(mergeGeometries(pieces), toon({ map }));
  mesh.add(bones.body);
  mesh.bind(new THREE.Skeleton(list));
  mesh.castShadow = true;
  mesh.frustumCulled = false; // always draw all of them, so every frame has the same work

  const faces = faceTexture();
  faces.repeat.set(0.5, 0.5);
  const face = new THREE.Mesh(new THREE.PlaneGeometry(0.5, 0.42), new THREE.MeshBasicMaterial({ map: faces, transparent: true }));
  face.material.userData.outlineParameters = { visible: false };
  face.position.set(0, 0.36, 0.4);
  bones.head.add(face);

  const update = (t) => {
    const p = t * 2 + index;
    bones.body.rotation.z = 0.06 * Math.sin(p);
    bones.head.rotation.set(0.1 * Math.sin(p * 1.3), 0.4 * Math.sin(p * 0.5), 0);
    bones.armL.rotation.z = 0.5 + 0.4 * Math.sin(p * 2);
    bones.armR.rotation.z = -0.5 - 0.4 * Math.sin(p * 2);
    bones.legL.rotation.x = 0.2 * Math.sin(p);
    bones.legR.rotation.x = -0.2 * Math.sin(p);
    bones.earL.rotation.z = -0.2 + 0.2 * Math.sin(p * 3);
    bones.earR.rotation.z = 0.2 - 0.2 * Math.sin(p * 3);
    bones.tail.rotation.y = 0.5 * Math.sin(p * 2);
    const expression = Math.floor(t * 6 + index) % 4;
    faces.offset.set((expression % 2) * 0.5, expression < 2 ? 0.5 : 0);
  };
  return { mesh, update };
}

function budgetScene() {
  const scene = new THREE.Scene();
  const spot = room(scene, true);
  const cast = seats().map(([x, z], i) => {
    const one = character(COLOURS[i], i);
    one.mesh.position.set(x, 0, z);
    one.mesh.lookAt(0, 0, 0);
    scene.add(one.mesh);
    return one;
  });
  return {
    scene,
    update: (t) => {
      cast.forEach((one) => one.update(t));
      const speaker = cast[Math.floor(t / 2) % cast.length].mesh.position;
      spot.position.set(speaker.x, 2.6, speaker.z);
    },
  };
}

const camera = new THREE.PerspectiveCamera(42, 16 / 9, 0.1, 60);
const fit = () => {
  renderer.setPixelRatio(devicePixelRatio);
  renderer.setSize(innerWidth, innerHeight, false);
  camera.aspect = innerWidth / innerHeight;
  camera.updateProjectionMatrix();
};
addEventListener('resize', fit);
fit();

// Blocks: white, black, 20 bits of the clock in milliseconds, one parity bit, white.
const code = document.querySelector('#code').getContext('2d');
function drawClock(ms) {
  const bits = [1, 0];
  let parity = 0;
  for (let i = 19; i >= 0; i--) {
    const bit = Math.floor(ms / 2 ** i) % 2;
    parity ^= bit;
    bits.push(bit);
  }
  bits.push(parity, 1);
  bits.forEach((bit, i) => {
    code.fillStyle = bit ? '#fff' : '#000';
    code.fillRect(i, 0, 1, 1);
  });
}

const { scene, update } = budgetScene();
const flash = document.querySelector('#flash');
window.still = false; // set from Rust: a page where nothing moves
window.frameTimes = [];
let previous = 0;
function frame(now) {
  requestAnimationFrame(frame);
  if (previous) window.frameTimes.push(+(now - previous).toFixed(1));
  previous = now;
  if (window.still) return;
  update(now / 1000);
  camera.position.set(Math.sin(now * 0.0003) * 2, 4.6, 8.4);
  camera.lookAt(0, 0.9, 0);
  if (!window.light) effect.render(scene, camera); // GitHub's machines have no GPU
  const clock = Date.now();
  drawClock(clock);
  flash.style.visibility = clock % 1000 < 100 ? 'visible' : 'hidden';
}
requestAnimationFrame(frame);
window.report = () => invoke('save', { name: 'page.json', text: JSON.stringify(window.frameTimes) });
