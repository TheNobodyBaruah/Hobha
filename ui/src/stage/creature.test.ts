import { Box3, Color, type Group, Mesh, SkinnedMesh, Texture, Vector3, type Object3D } from 'three'
import { expect, test, vi } from 'vitest'
import { AVATARS } from '../draft'
import { CAST, type Who } from './cast'
import { Creature } from './creature'
import { cell, EYES, MOUTHS } from './faces'
import { finished, FINISHED, loadModels, modelOf, read } from './model'
import { MOODS } from './moods'

const everyone = Object.keys(CAST) as Who[]
const files = import.meta.glob<string>('../../../assets/models/*.glb', { query: '?inline', import: 'default', eager: true })
const bytes = (who: Who): ArrayBuffer => {
  const text = atob(files[`../../../assets/models/${who}.glb`]!.split(',')[1]!)
  return Uint8Array.from(text, (letter) => letter.charCodeAt(0)).buffer
}
const withModel = Object.keys(FINISHED) as Who[]
const models = new Map<Who, Group>()
for (const who of withModel) models.set(who, await read(bytes(who)))

/** Everyone made of simple shapes, and also everyone who has a finished model. */
const all: [name: string, who: Who, model?: Group][] = [
  ...everyone.map((who) => [who, who] as [string, Who]),
  ...withModel.map((who) => [`${who} (model)`, who, models.get(who)] as [string, Who, Group]),
]
/** Nothing can be drawn in a test, so the faces stay empty. */
const make = (who: Who, model?: Group) => new Creature(who, { x: 0, z: -1 }, 0, { draw: () => new Texture(), model })

const triangles = (of: Object3D) => {
  let count = 0
  of.traverse((one) => {
    if (one instanceof Mesh) count += (one.geometry.index ?? one.geometry.getAttribute('position')).count / 3
  })
  return count
}

test('agt-03 there is a figure for each of the ten avatars, and one for the user', () => {
  expect(new Set(everyone)).toEqual(new Set([...AVATARS, 'user']))
})

test('stg-11 all ten creatures and the user have a finished model', () => {
  expect(new Set(withModel)).toEqual(new Set(everyone)) // without a file, the simple shapes would be used silently
})

test('stg-03 no creature is wider than its seat allows, whatever it does', () => {
  const tooWide: string[] = []
  for (const [name, who, model] of all) {
    for (const mood of MOODS) {
      const one = make(who, model)
      let widest = 0
      for (let time = 0; time < 12; time += model ? 0.5 : 0.25) {
        const turn = [0, 1.25, -1.25][Math.floor(time / 4)]! // also while it looks to a side
        one.live({ time, mood, talking: true, moves: true, blinks: true }, turn, 0.5)
        one.group.updateMatrixWorld(true)
        widest = Math.max(widest, new Box3().setFromObject(one.group, true).getSize(new Vector3()).x)
      }
      if (widest >= 1.1) tooWide.push(`${name} ${mood} ${widest.toFixed(3)}`)
    }
  }
  expect(tooWide).toEqual([])
}, 60_000)

test('stg-07 every creature stays within its share of the triangles', () => {
  for (const [name, who, model] of all) {
    const count = triangles(make(who, model).group)
    expect(count, name).toBeGreaterThan(1000)
    expect(count, name).toBeLessThanOrEqual(15_000)
  }
})

test('stg-14 each eye and each mouth has its own place on the sheet', () => {
  const cells = [...EYES.map((eyes) => cell({ eyes })), ...MOUTHS.map((mouth) => cell({ mouth }))]
  expect(new Set(cells.map(({ column, row }) => `${column} ${row}`)).size).toBe(16)
  for (const { column, row } of cells) {
    expect(column).toBeLessThan(4)
    expect(row).toBeLessThan(4)
  }
})

/** Which of 40 x 40 pixels a head covers, seen from the front. */
function shadow(who: Who, model?: Group): Set<number> {
  const { group } = make(who, model)
  group.rotation.set(0, 0, 0)
  group.updateMatrixWorld(true)
  const corners: Vector3[] = []
  group.traverse((one) => {
    if (!(one instanceof Mesh)) return
    const points = one.geometry.getAttribute('position')
    const order = one.geometry.index
    for (let i = 0; i < (order ?? points).count; i++) {
      corners.push(one.getVertexPosition(order ? order.getX(i) : i, new Vector3()).applyMatrix4(one.matrixWorld))
    }
  })
  const head = new Set<number>()
  const size = 1.2 / 40
  for (let i = 0; i < corners.length; i += 3) {
    const [a, b, c] = [corners[i]!, corners[i + 1]!, corners[i + 2]!]
    const [left, right] = [Math.min(a.x, b.x, c.x), Math.max(a.x, b.x, c.x)]
    const [low, high] = [Math.max(1.05, Math.min(a.y, b.y, c.y)), Math.max(a.y, b.y, c.y)] // above the neck
    const side = (p: Vector3, q: Vector3, x: number, y: number) => (q.x - p.x) * (y - p.y) - (q.y - p.y) * (x - p.x)
    for (let column = Math.floor((left + 0.6) / size); column <= (right + 0.6) / size; column++) {
      for (let row = Math.floor((low - 1.05) / size); row <= (high - 1.05) / size; row++) {
        const [x, y] = [(column + 0.5) * size - 0.6, (row + 0.5) * size + 1.05]
        const sides = [side(a, b, x, y), side(b, c, x, y), side(c, a, x, y)]
        if (sides.every((one) => one >= 0) || sides.every((one) => one <= 0)) head.add(row * 100 + column)
      }
    }
  }
  return head
}

test('stg-12 no two heads have nearly the same shape at 40 pixels', () => {
  // As they sit at the table: the finished ones instead of their simple shapes.
  const heads = everyone.map((who) => [who, shadow(who, models.get(who))] as const)
  for (const [i, [one, a]] of heads.entries()) {
    for (const [other, b] of heads.slice(i + 1)) {
      const both = [...a].filter((pixel) => b.has(pixel)).length
      const alike = both / (a.size + b.size - both)
      expect(alike, `${one} and ${other}`).toBeLessThan(0.85)
    }
  }
})

test('stg-13 a finished model has the right size, bones, materials and colours', () => {
  for (const who of withModel) {
    expect(bytes(who).byteLength, who).toBeLessThan(1_500_000)
    const kinds = new Set<string>()
    const colours = new Set<string>()
    models.get(who)!.traverse((one) => {
      // Every bone points straight up. Only so do the same angles move models and simple shapes alike.
      expect([one.rotation.x, one.rotation.y, one.rotation.z].every((angle) => Math.abs(angle) < 1e-4), one.name).toBe(true)
      if (!(one instanceof SkinnedMesh)) return
      kinds.add((one.material as { name: string }).name)
      const points = one.geometry.getAttribute('position')
      expect(points.count, 'corners are shared').toBeLessThan(triangles(one) * 1.2)
      const paint = one.geometry.getAttribute('color')
      for (let i = 0; i < (paint?.count ?? 0); i++) {
        colours.add(new Color(paint!.getX(i), paint!.getY(i), paint!.getZ(i)).getHexString())
      }
    })
    for (const kind of ['skin', 'eyes', 'mouth']) expect(kinds, who).toContain(kind)
    const { main, soft, accent } = CAST[who]
    for (const colour of [main, soft, accent]) expect([...colours], who).toContain(new Color(colour).getHexString())
  }
})

test('stg-03 a finished model sits, turns its head and moves its arms like the simple shapes', () => {
  for (const who of withModel) {
    const model = models.get(who)!
    const at = (name: string) => model.getObjectByName(name)!.getWorldPosition(new Vector3()).toArray()
    model.updateMatrixWorld(true)
    expect(at('body')[1], who).toBeCloseTo(0.46)
    expect(at('head')[1], who).toBeCloseTo(1.08)
    expect(at('arm_left')[0], who).toBeGreaterThan(0.2)
    const [simple, own] = [make(who), make(who, model)]
    expect(Math.abs(own.height - simple.height), who).toBeLessThan(0.15) // for the name above it
    // The lowest and the farthest point stay on the stool, also when the body moves.
    for (const one of [simple, own]) one.live({ time: 1, mood: 'hit', talking: false, moves: true, blinks: false }, 1.2, 1)
    const eyes = (one: Creature) => {
      let middle = new Vector3()
      one.group.updateMatrixWorld(true)
      one.group.traverse((part) => {
        if (part instanceof Mesh && part.material.map && !middle.length()) middle = new Box3().setFromObject(part, true).getCenter(new Vector3())
      })
      return middle
    }
    // Both look the same way: the eyes are on the same side of the head.
    expect(Math.sign(eyes(own).x), who).toBe(Math.sign(eyes(simple).x))
  }
})

test('stg-13 the breath of Frostpip is only there while it is calm', () => {
  for (const model of [undefined, models.get('frostpip')]) {
    const one = make('frostpip', model)
    for (const mood of MOODS) {
      one.live({ time: 0.7, mood, talking: true, moves: true, blinks: false }, 0, 1)
      const size = one.group.getObjectByName('breath')!.scale.x
      if (mood === 'idle' || mood === 'listening') expect(size, mood).toBeGreaterThan(0.9)
      else expect(size, mood).toBeLessThan(0.02)
    }
  }
})

test('stg-07 two agents can have the same model, and one can leave without breaking the other', () => {
  for (const who of withModel) {
    const model = models.get(who)!
    const freed = vi.fn()
    model.traverse((one) => one instanceof Mesh && one.geometry.addEventListener('dispose', freed))
    const [one, other] = [make(who, model), make(who, model)]
    one.live({ time: 1, mood: 'hit', talking: false, moves: true, blinks: false }, 1, 1)
    const head = (of: Creature) => of.group.getObjectByName('head')!.rotation.y
    expect(head(one)).toBeGreaterThan(0.5)
    expect(head(other)).toBe(0)
    one.dispose()
    expect(freed).not.toHaveBeenCalled()
    expect(triangles(other.group)).toBeGreaterThan(1000)
  }
})

test('stg-11 a missing or damaged model is replaced by simple shapes, and nobody else notices', async () => {
  const complain = vi.spyOn(console, 'error').mockImplementation(() => {})
  const [broken, ...good] = withModel
  await loadModels(async (url) => {
    const who = withModel.find((one) => url.includes(one))!
    if (who === broken) return bytes(who).slice(0, 5000)
    return bytes(who)
  })
  expect(modelOf(broken!)).toBeUndefined()
  for (const who of good) expect(modelOf(who), who).toBeDefined()
  expect(complain).toHaveBeenCalledTimes(1)
  // Without its model, the creature is still there.
  expect(triangles(new Creature(broken!, { x: 0, z: -1 }, 0, { draw: () => new Texture(), model: modelOf(broken!) }).group)).toBeGreaterThan(1000)

  await loadModels(async () => Promise.reject(new Error('no such file')))
  expect(modelOf(broken!)).toBeUndefined()
  await loadModels(async (url) => bytes(withModel.find((one) => url.includes(one))!)) // the next try works
  expect(modelOf(broken!)).toBeDefined()

  const incomplete = models.get(broken!)!.clone()
  incomplete.getObjectByName('head')!.removeFromParent()
  expect(() => finished(broken!, incomplete)).toThrow('there is no part')
  complain.mockRestore()
})
