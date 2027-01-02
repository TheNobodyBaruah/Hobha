// The finer characters of the realistic look (STG-16). They are read together with the room.

import { type Group, Mesh, RepeatWrapping, TextureLoader } from 'three'
import type { Who } from '../cast'
import { noisePicture } from '../effects'
import type { FaceColours } from '../faces'
import { finished, read, type Solid } from '../model'
import { skinOf, type SkinPicture, type SkinPictures, toy } from './skins'

const named = (files: Record<string, string>) =>
  Object.fromEntries(Object.entries(files).map(([path, file]) => [path.slice(path.lastIndexOf('/') + 1).split('.')[0]!, file]))
const MODELS = named(import.meta.glob<string>('../../../../assets/fine/*.glb', { query: '?url', import: 'default', eager: true }))
const PICTURES = named(import.meta.glob<string>('../../../../assets/fine/*.jpg', { query: '?url', import: 'default', eager: true }))
/** Who has a finer model. */
export const FINE = Object.keys(MODELS) as Who[]
/** Their eyes are wet, and their lids have the colour of their skin. Clankcub is not here: its eyes are pictures on a screen. */
const EYES: Partial<Record<Who, Partial<FaceColours>>> = {
  dewdrop: { iris: '#3f7fae', lid: '#2766ad', line: '#13243c', shut: '#10203a' },
  pebblepuff: { iris: '#8f5526', lid: '#9a6138', line: '#2f1d10', shut: '#2b1a0e' },
  emberling: { iris: '#b06a24', lid: '#a8442b', line: '#2e130d', shut: '#2a110b' },
  sproutkin: { iris: '#6d8f35', lid: '#4f8a38', line: '#1f2e17', shut: '#1c2a15' },
  voltkit: { iris: '#a8742a', lid: '#3b3634', line: '#141112', shut: '#f3dfae' },
  frostpip: { iris: '#4f93ad', lid: '#d8ecf4', line: '#243a47', shut: '#243a47' },
  wispling: { iris: '#c4841a', lid: '#7a52bd', line: '#221535', shut: '#ffd95e' },
  petalmoth: { iris: '#8a3f5e', lid: '#e07f9f', line: '#3a1524', shut: '#3a1524' },
  starlet: { iris: '#5d6fc4', lid: '#333a86', line: '#10122c', shut: '#c9cdf2' },
  user: { iris: '#6b4428', lid: '#d99c6c', line: '#2b1d18', shut: '#2b1d18' },
}

export class Figures {
  constructor(
    private readonly models: Map<Who, Group>,
    private readonly pictures: SkinPictures,
  ) {}

  /** The finer model of a character, if there is one. */
  modelOf = (who: Who): Group | undefined => this.models.get(who)

  /** What a character is made of. The lamps of the stage light it, and the room is mirrored in it. */
  solid = (who: Who): Solid => (this.models.has(who) ? (kind) => skinOf(kind, this.pictures) : toy)

  eyesOf = (who: Who): Partial<FaceColours> | undefined => (this.models.has(who) ? EYES[who] : undefined)

  dispose(): void {
    for (const [name, picture] of Object.entries(this.pictures)) if (name !== 'stains') picture.dispose()
    for (const model of this.models.values()) model.traverse((one) => one instanceof Mesh && one.geometry.dispose())
  }
}

const fetched = async (file: string) => (await fetch(file)).arrayBuffer()

/** Reads all of them. A character whose file is missing or damaged keeps its drawn shape, and the others are not touched by that.
 * `plain` leaves out the bumps of the skins. */
export async function openFigures(plain: boolean, get = fetched): Promise<Figures> {
  const [models, pictures] = [new Map<Who, Group>(), {} as SkinPictures]
  const noise = noisePicture()
  if (noise) pictures.stains = noise
  const shape = async (who: Who) => {
    try {
      const model = await read(await get(MODELS[who]!))
      finished(who, model, undefined, (kind) => skinOf(kind, {})).dispose() // so that a file without all its parts is noticed now
      models.set(who, model)
    } catch (error) {
      console.error(`the finer model of ${who} could not be read`, error)
    }
  }
  const picture = async (name: string) => {
    try {
      const one = await new TextureLoader().loadAsync(PICTURES[name]!)
      one.wrapS = one.wrapT = RepeatWrapping
      one.anisotropy = 2
      pictures[name as SkinPicture] = one
    } catch (error) {
      console.error(`the picture of ${name} could not be read`, error) // the skin is smooth then
    }
  }
  await Promise.all([...FINE.map(shape), ...(plain ? [] : Object.keys(PICTURES).map(picture))])
  return new Figures(models, pictures)
}
