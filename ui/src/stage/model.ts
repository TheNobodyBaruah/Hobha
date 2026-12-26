// Finished creatures (PRD section 7.8). The scripts in `assets/blender` make the files, and this reads them.

import { type Group, MeshBasicMaterial, type Object3D, SkinnedMesh } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { clone } from 'three/addons/utils/SkeletonUtils.js'
import emberling from '../../../assets/models/emberling.glb?url'
import petalmoth from '../../../assets/models/petalmoth.glb?url'
import { type Alive, emberlingLives, petalmothLives, type Who } from './cast'
import type { Face } from './faces'
import type { Figure } from './shapes'
import { skin, withoutOutline } from './toon'

interface Finished {
  file: string
  /** `part` finds a bone by its name. `shine` is for everything that glows. */
  alive: (part: (name: string) => Object3D, shine: (strength: number) => void) => Alive
}

export const FINISHED: Partial<Record<Who, Finished>> = {
  emberling: {
    file: emberling,
    alive: (part, shine) => emberlingLives([part('ear_right'), part('ear_left')], shine, part('tail')),
  },
  petalmoth: {
    file: petalmoth,
    alive: (part) => petalmothLives([part('wing_right'), part('wing_left')], [part('antenna_right'), part('antenna_left')]),
  },
}

/** The models that could be read. */
const models = new Map<Who, Group>()
export const modelOf = (who: Who): Group | undefined => models.get(who)

export async function read(file: ArrayBuffer): Promise<Group> {
  return (await new GLTFLoader().parseAsync(file, '')).scene
}

/**
 * Reads all models once. It never fails: a creature whose file is missing or damaged is made of simple shapes, and
 * the others are not touched by that.
 */
export async function loadModels(get = async (file: string) => (await fetch(file)).arrayBuffer()): Promise<void> {
  const all = Object.entries(FINISHED) as [Who, Finished][]
  await Promise.all(
    all.map(async ([who, { file }]) => {
      if (models.has(who)) return
      try {
        const model = await read(await get(file))
        finished(who, model).dispose() // so that a file without all its parts is noticed now
        models.set(who, model)
      } catch (error) {
        console.error(`the model of ${who} could not be read`, error)
      }
    }),
  )
}

/** One figure of a model. Its shape is in the memory of the graphics card only once, however many sit there. */
export function finished(who: Who, model: Group, face?: Face): Figure {
  const group = clone(model)
  const part = (name: string) => {
    const found = group.getObjectByName(name)
    if (!found) throw new Error(`the model has no part ${name}`)
    return found
  }
  const glow = withoutOutline(new MeshBasicMaterial({ vertexColors: true }))
  const meshes: SkinnedMesh[] = []
  group.traverse((one) => one instanceof SkinnedMesh && meshes.push(one))
  const materials = { skin, glow, eyes: face?.eyes, mouth: face?.mouth }
  for (const mesh of meshes) {
    const name = (mesh.material as { name: string }).name
    if (!(name in materials)) throw new Error(`the model has an unknown material ${name}`)
    mesh.material = materials[name as keyof typeof materials] ?? mesh.material
    mesh.castShadow = name === 'skin'
    mesh.frustumCulled = false // three.js would have to follow every movement to know when it is out of the picture
  }
  return {
    group,
    body: part('body'),
    head: part('head'),
    arms: { left: part('arm_left'), right: part('arm_right') },
    alive: FINISHED[who]!.alive(part, (strength) => glow.color.setScalar(strength)),
    dispose: () => {
      glow.dispose()
      for (const { skeleton } of meshes) skeleton.dispose()
    },
  }
}
