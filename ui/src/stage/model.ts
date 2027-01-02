// Finished creatures (PRD section 7.8). The scripts in `assets/blender` make the files, and this reads them.

import { type Group, MeshBasicMaterial, type MeshStandardMaterial, SkinnedMesh } from 'three'
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js'
import { clone } from 'three/addons/utils/SkeletonUtils.js'
import type { Who } from './cast'
import type { Face } from './faces'
import { LIVES } from './lives'
import { type Figure, partOf } from './shapes'
import { lit, skin, withoutOutline } from './toon'

const files = import.meta.glob<string>('../../../assets/models/*.glb', { query: '?url', import: 'default', eager: true })
/** Where the model of each creature is. */
export const FINISHED = Object.fromEntries(
  Object.entries(files).map(([path, file]) => [path.slice(path.lastIndexOf('/') + 1, -'.glb'.length), file]),
) as Partial<Record<Who, string>>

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
  const all = Object.entries(FINISHED) as [Who, string][]
  await Promise.all(
    all.map(async ([who, file]) => {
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

/** What a creature is made of in the realistic look: its skin, and for a finer model also steel, glass and rubber. */
export type Solid = (kind: string) => MeshStandardMaterial

/** One figure of a model. `solid` is only for the realistic look. Its shape is in the memory of the graphics card only once, however many sit there. */
export function finished(who: Who, model: Group, face?: Face, solid?: Solid): Figure {
  const group = clone(model)
  const part = partOf(group)
  const glow = withoutOutline(new MeshBasicMaterial({ vertexColors: true }))
  const own = solid?.('skin') ?? skin.clone() // only this one can be dimmed
  const more = new Map<string, MeshStandardMaterial>()
  let [strength, light] = [1, 1]
  const shine = () => glow.color.setScalar(strength * light)
  const meshes: SkinnedMesh[] = []
  group.traverse((one) => one instanceof SkinnedMesh && meshes.push(one))
  const materials = { skin: own, glow, eyes: face?.eyes, mouth: face?.mouth }
  for (const mesh of meshes) {
    const name = (mesh.material as { name: string }).name
    if (solid && !(name in materials)) {
      if (!more.has(name)) more.set(name, solid(name))
      mesh.material = more.get(name)!
      mesh.castShadow = true
      mesh.frustumCulled = false
      continue
    }
    if (!(name in materials)) throw new Error(`the model has an unknown material ${name}`)
    mesh.material = materials[name as keyof typeof materials] ?? mesh.material
    mesh.castShadow = name === 'skin'
    mesh.frustumCulled = false // three.js would have to follow every movement to know when it is out of the picture
  }
  return {
    group,
    legs: part('feet'),
    body: part('body'),
    head: part('head'),
    arms: { left: part('arm_left'), right: part('arm_right') },
    alive: LIVES[who](part, (wanted) => {
      strength = wanted
      shine()
    }),
    light: (now, more) => {
      light = now
      lit(own, now, more)
      shine()
    },
    dispose: () => {
      glow.dispose()
      own.dispose()
      for (const one of more.values()) one.dispose()
      for (const { skeleton } of meshes) skeleton.dispose()
    },
  }
}
