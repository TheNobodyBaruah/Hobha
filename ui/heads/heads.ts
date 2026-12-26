// Draws the heads of the finished creatures for the chat, with the same code as the 3D stage, so that both look
// alike (PRD section 7.8). `make.mjs` opens this in a browser and saves the pictures.

import {
  Bone,
  Box3,
  DirectionalLight,
  HemisphereLight,
  Mesh,
  OrthographicCamera,
  Scene,
  SkinnedMesh,
  Vector3,
  WebGLRenderer,
} from 'three'
import { OutlineEffect } from 'three/addons/effects/OutlineEffect.js'
import type { Who } from '../src/stage/cast'
import { Creature } from '../src/stage/creature'
import { FINISHED, loadModels, modelOf } from '../src/stage/model'

const PIXELS = 192

/** Leaves only what belongs to the head: everything that follows its bone, or a bone that hangs on it. */
function headOnly(mesh: SkinnedMesh): void {
  const ofHead = mesh.skeleton.bones.map((bone) => {
    let one: Bone | null = bone
    while (one && one.name !== 'head') one = one.parent instanceof Bone ? one.parent : null
    return one !== null
  })
  const geometry = mesh.geometry.clone()
  const [corners, bones] = [geometry.index!, geometry.getAttribute('skinIndex')]
  const kept: number[] = []
  for (let i = 0; i < corners.count; i += 3) {
    if (ofHead[bones.getX(corners.getX(i))]) kept.push(corners.getX(i), corners.getX(i + 1), corners.getX(i + 2))
  }
  geometry.setIndex(kept)
  mesh.geometry = geometry
}

/** Only what is drawn. A geometry also has the corners that were left out. */
function size(creature: Creature): Box3 {
  const box = new Box3()
  creature.group.traverse((one) => {
    if (!(one instanceof Mesh)) return
    const corners = one.geometry.index!
    for (let i = 0; i < corners.count; i++) {
      box.expandByPoint(one.getVertexPosition(corners.getX(i), new Vector3()).applyMatrix4(one.matrixWorld))
    }
  })
  return box
}

await loadModels()
const renderer = new WebGLRenderer({ alpha: true, antialias: true, preserveDrawingBuffer: true })
renderer.setSize(PIXELS, PIXELS)
const lines = new OutlineEffect(renderer, { defaultThickness: 0.012, defaultColor: [0.09, 0.06, 0.05] })
for (const who of Object.keys(FINISHED) as Who[]) {
  const model = modelOf(who)
  if (!model) throw new Error(`no model of ${who}`)
  const creature = new Creature(who, { x: 0, z: -1 }, 0)
  creature.group.position.set(0, 0, 0)
  creature.group.rotation.set(0, 0.18, 0)
  creature.group.traverse((one) => one instanceof SkinnedMesh && headOnly(one))
  creature.group.updateMatrixWorld(true)

  const box = size(creature)
  const middle = box.getCenter(new Vector3())
  const { x, y } = box.getSize(new Vector3())
  const half = Math.max(x, y) * 0.53 // a little space for the line around it
  const camera = new OrthographicCamera(-half, half, half, -half, 0.1, 20)
  camera.position.set(middle.x, middle.y, 10)

  const scene = new Scene()
  const sun = new DirectionalLight(0xffffff, 1.9)
  sun.position.set(3, 6, 5)
  scene.add(creature.group, new HemisphereLight(0xffffff, 0xc9a98c, 1.6), sun)
  renderer.setClearColor(0x000000, 0)
  renderer.clear() // nothing of the one before
  lines.render(scene, camera)
  const picture = document.createElement('img')
  picture.id = who
  picture.src = renderer.domElement.toDataURL('image/png')
  document.body.append(picture)
}
document.body.dataset.ready = 'yes'
