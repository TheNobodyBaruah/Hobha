// The finer characters of the realistic look, without a graphics card. How they look is seen only in the window.

import { Box3, type Group, Mesh, MeshBasicMaterial, MeshStandardMaterial, type Object3D, type SkinnedMesh, Texture } from 'three'
import { afterEach, expect, test, vi } from 'vitest'
import { CAST, type Who } from '../cast'
import { Creature } from '../creature'
import { cell, Face } from '../faces'
import { finished, read } from '../model'
import { nobody } from '../scene'
import { Figures, FINE, openFigures } from './figures'
import { isSkin, skinOf } from './skins'

const files = import.meta.glob<string>(['../../../../assets/fine/*.glb', '../../../../assets/models/*.glb', '../../../../assets/room/living.glb'], { query: '?inline', import: 'default', eager: true })
const bytes = (name: string) => Uint8Array.from(atob(files[`../../../../assets/${name}.glb`]!.split(',')[1]!), (letter) => letter.charCodeAt(0)).buffer
const file = (name: string) => read(bytes(name))
const meshes = (group: Object3D) => {
  const all: SkinnedMesh[] = []
  group.traverse((one) => one instanceof Mesh && all.push(one as SkinnedMesh))
  return all
}
const triangles = (group: Group) => meshes(group).reduce((sum, { geometry }) => sum + geometry.index!.count / 3, 0)
const kindOf = ({ material }: Mesh) => (material as { name: string }).name

afterEach(() => vi.restoreAllMocks())

test('stg-16 the finer characters have all parts that move, a recipe for every surface, and the height of the drawn ones', async () => {
  expect([...FINE].sort()).toEqual(Object.keys(CAST).sort())
  for (const who of FINE) {
    const [fine, drawn] = [await file(`fine/${who}`), await file(`models/${who}`)]
    for (const mesh of meshes(fine)) expect(isSkin(kindOf(mesh)) || ['glow', 'eyes', 'mouth'].includes(kindOf(mesh)), `${who}: ${kindOf(mesh)}`).toBe(true)
    expect(meshes(fine).some((mesh) => kindOf(mesh) === 'skin'), `${who}: \`skin\` is painted steel`).toBe(who === 'clankcub')
    finished(who, fine, undefined, (kind) => skinOf(kind, {})).dispose() // throws if a part is missing
    const high = (one: Group) => new Box3().setFromObject(one).max.y
    expect(Math.abs(high(fine) - high(drawn)), who).toBeLessThan(0.05)
    const bones = (one: Group) => meshes(one)[0]!.skeleton.bones.map(({ name }) => name).sort()
    expect(bones(fine), who).toEqual(bones(drawn))
  }
})

test('stg-07 the finer characters and the whole scene stay below what the owner allowed', async () => {
  let all = triangles(await file('room/living'))
  for (const who of Object.keys(CAST) as Who[]) {
    const fine = FINE.includes(who)
    const count = triangles(await file(`${fine ? 'fine' : 'models'}/${who}`))
    if (fine) expect(count, who).toBeLessThanOrEqual(who === 'clankcub' ? 52_000 : 25_000)
    all += count
  }
  expect(all).toBeLessThan(400_000)
})

test('stg-16 a finer character whose file is broken keeps its drawn shape, and all others are finer', async () => {
  const problems = vi.spyOn(console, 'error').mockImplementation(() => {})
  const figures = await openFigures(true, async (name) => {
    const who = FINE.find((one) => name.includes(one))!
    return who === 'dewdrop' ? new ArrayBuffer(8) : bytes(`fine/${who}`)
  })
  expect(figures.modelOf('dewdrop')).toBeUndefined()
  expect(figures.eyesOf('dewdrop'), 'its usual eyes').toBeUndefined()
  for (const who of ['clankcub', 'frostpip', 'pebblepuff'] as const) expect(figures.modelOf(who), who).toBeDefined()
  expect(problems).toHaveBeenCalledOnce()
  expect(figures.solid('dewdrop')('skin')).toBeInstanceOf(MeshStandardMaterial)
  expect(figures.eyesOf('clankcub'), 'its eyes are on a screen').toBeUndefined()
  figures.dispose()
})

test('stg-16 each kind of surface has a program of its own, and works without its pictures', () => {
  const pictures = { stains: new Texture(), wet: new Texture(), rock: new Texture(), velvet: new Texture() }
  const kinds = ['wet', 'rock', 'velvet', 'crystal', 'ice', 'water', 'fin', 'mist', 'skin', 'steel', 'rubber', 'hide', 'hair', 'cloth', 'wing']
  const keys = kinds.map((kind) => skinOf(kind, pictures).customProgramCacheKey())
  expect(new Set(keys).size, 'three.js would draw two of them in the same way').toBe(kinds.length)
  for (const kind of kinds) expect(skinOf(kind, {}).name).toBe(kind)
  expect(() => skinOf('wool', pictures)).toThrow('no recipe')
})

test('elm-07 stg-16 one who only listens gets darker everywhere, and not only its skin', async () => {
  const model = await file('fine/pebblepuff')
  const figures = new Figures(new Map([['pebblepuff', model]]), {})
  const draw = () => new Texture()
  const one = new Creature('pebblepuff', { x: 0, z: 3 } as never, 0, { draw, model, solid: figures.solid('pebblepuff'), wet: figures.eyesOf('pebblepuff') })
  one.live({ time: 0, mood: 'idle', talking: false, moves: false, blinks: false }, 0, 1, { ...nobody('idle'), dim: 1 })
  const seen = new Map(meshes(one.group).map(({ material }) => [(material as MeshStandardMaterial).name || 'face', (material as MeshStandardMaterial).color.r]))
  for (const kind of ['rock', 'crystal', 'horn', 'face']) expect(seen.get(kind), kind).toBe(0.5)
  one.dispose()
})

test('elm-07 stg-16 clankcub gets darker everywhere, but its black glass, steel and rubber do not light up in a flash', async () => {
  const figure = finished('clankcub', await file('fine/clankcub'), undefined, (kind) => skinOf(kind, {}))
  figure.light(0.5, 0.4)
  const seen = new Map(meshes(figure.group).map(({ material }) => [(material as MeshStandardMaterial).name, material as MeshStandardMaterial]))
  for (const kind of ['skin', 'steel', 'rubber', 'glass']) {
    expect(seen.get(kind)!.color.r, kind).toBe(0.5)
    expect(seen.get(kind)!.emissive.r, kind).toBe(kind === 'skin' ? 0.4 : 0)
  }
  figure.dispose()
})

test.each(['rock', 'horn'])('stg-12 stg-16 %s gets a brighter colour while it floats, and white only in the flash of a hit', async (kind) => {
  const figure = finished('pebblepuff', await file('fine/pebblepuff'), undefined, (kind) => skinOf(kind, {}))
  const one = meshes(figure.group).find((mesh) => kindOf(mesh) === kind)!.material as unknown as MeshStandardMaterial
  figure.light(1, 0.07)
  expect([one.color.r, one.emissive.r]).toEqual([1.28, 0])
  figure.light(1, 0.4)
  expect(one.emissive.r).toBeCloseTo(0.33)
  figure.light(1, 0)
  expect([one.color.r, one.emissive.r]).toEqual([1, 0])
  figure.dispose()
})

test('stg-14 stg-16 wet eyes show the same expressions, and only they are lit by the room', () => {
  const [drawn, wet] = [new Face(new Texture()), new Face(new Texture(), new Texture())]
  expect(drawn.eyes).toBeInstanceOf(MeshBasicMaterial)
  const eyes = wet.eyes as MeshStandardMaterial
  for (const state of ['dizzy', 'half', 'closed'] as const) {
    wet.show(state, 'grin')
    drawn.show(state, 'grin')
    const { column, row } = cell({ eyes: state })
    for (const picture of [eyes.map!, eyes.roughnessMap!, drawn.eyes.map!]) expect(picture.offset.toArray()).toEqual([column / 4, 1 - (row + 1) / 4])
  }
  wet.light(0.5)
  expect(eyes.color.r).toBe(0.5)
  for (const face of [drawn, wet]) face.dispose()
})
