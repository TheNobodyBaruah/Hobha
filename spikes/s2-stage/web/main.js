// Spike S2: measures frame times for four scenes, one after the other.
import * as THREE from 'three';
import { OutlineEffect } from 'three/addons/effects/OutlineEffect.js';
import { mergeGeometries } from 'three/addons/utils/BufferGeometryUtils.js';

const WIDTH = 1920;
const HEIGHT = 1080;
const WARM_UP_MS = 3000;
const MEASURE_MS = 8000;
const { invoke } = window.__TAURI__.core;
const problems = [];

addEventListener('error', (e) => problems.push(`error: ${e.message}`));
addEventListener('unhandledrejection', (e) => problems.push(`error: ${e.reason}`));
addEventListener('blur', () => problems.push('the window lost focus'));
document.addEventListener('visibilitychange', () => problems.push(`page became ${document.visibilityState}`));

const canvas = document.querySelector('canvas');
const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, powerPreference: 'high-performance' });
renderer.setPixelRatio(1); // a fixed 1920 x 1080 picture, whatever the display scaling is
renderer.setSize(WIDTH, HEIGHT, false);
renderer.shadowMap.enabled = true;
renderer.info.autoReset = false; // the outline is a second pass; count both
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

function simpleScene() {
  const scene = new THREE.Scene();
  room(scene, false);
  const shapes = [new THREE.SphereGeometry(0.42, 32, 24), new THREE.BoxGeometry(0.65, 0.65, 0.65), new THREE.ConeGeometry(0.42, 0.9, 32), new THREE.TorusGeometry(0.32, 0.14, 16, 32)];
  const movers = seats().map(([x, z], i) => {
    const mesh = new THREE.Mesh(shapes[i % shapes.length], toon({ color: COLOURS[i] }));
    mesh.position.set(x, 1, z);
    mesh.castShadow = true;
    scene.add(mesh);
    return mesh;
  });
  return { scene, update: (t) => movers.forEach((m, i) => { m.position.y = 1 + 0.15 * Math.sin(t * 3 + i); m.rotation.y = t + i; }) };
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

const camera = new THREE.PerspectiveCamera(42, WIDTH / HEIGHT, 0.1, 60);
const nextFrame = () => new Promise(requestAnimationFrame);

async function measure(name, { scene, update }, outlines) {
  const times = [];
  const work = [];
  const start = await nextFrame();
  let previous = start;
  let info;
  for (;;) {
    const now = await nextFrame();
    const t = (now - start) / 1000;
    const before = performance.now();
    update(t);
    camera.position.set(Math.sin(t * 0.3) * 2, 4.6, 8.4);
    camera.lookAt(0, 0.9, 0);
    renderer.info.reset();
    (outlines ? effect : renderer).render(scene, camera);
    if (now - start >= WARM_UP_MS) {
      if (times.length || previous - start >= WARM_UP_MS) times.push(now - previous);
      work.push(performance.now() - before);
      info = { triangles: renderer.info.render.triangles, drawCalls: renderer.info.render.calls };
    }
    previous = now;
    if (now - start >= WARM_UP_MS + MEASURE_MS) break;
  }
  await invoke('save', { name: `${name}.txt`, text: canvas.toDataURL('image/png') });
  const at = (values, share) => +[...values].sort((a, b) => a - b)[Math.min(values.length - 1, Math.floor(values.length * share))].toFixed(2);
  const total = times.reduce((a, b) => a + b, 0);
  if (!document.hasFocus()) problems.push(`no focus at the end of ${name}`);
  return {
    name, ...info, frames: times.length, fps: +((1000 * times.length) / total).toFixed(1),
    frameMs: { median: at(times, 0.5), p95: at(times, 0.95), p99: at(times, 0.99), slowest: at(times, 1) },
    over20ms: times.filter((v) => v > 20).length, over34ms: times.filter((v) => v > 34).length,
    javascriptMs: { median: at(work, 0.5), p95: at(work, 0.95) },
  };
}

async function main() {
  const gl = renderer.getContext();
  const named = gl.getExtension('WEBGL_debug_renderer_info');
  const result = {
    gpu: named ? gl.getParameter(named.UNMASKED_RENDERER_WEBGL) : 'unknown',
    webgl: gl.getParameter(gl.VERSION),
    browser: navigator.userAgent,
    canvas: [gl.drawingBufferWidth, gl.drawingBufferHeight],
    screen: [screen.width, screen.height, devicePixelRatio],
    scenes: [],
    problems,
  };
  const simple = simpleScene();
  const budget = budgetScene();
  for (const [name, scene, outlines] of [['simple-plain', simple, false], ['simple-outline', simple, true], ['budget-plain', budget, false], ['budget-outline', budget, true]]) {
    result.scenes.push(await measure(name, scene, outlines));
  }
  await invoke('save', { name: 'result.json', text: JSON.stringify(result, null, 1) });
}

main()
  .catch((error) => invoke('save', { name: 'error.txt', text: `${error.stack ?? error}\n${problems.join('\n')}` }))
  .finally(() => invoke('finish'));
