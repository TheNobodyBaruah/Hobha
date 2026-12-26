import { Box3, Mesh, Texture, Vector3, type Object3D } from 'three'
import { expect, test } from 'vitest'
import { AVATARS } from '../draft'
import { CAST, type Who } from './cast'
import { Creature } from './creature'
import { cell, EYES, MOUTHS } from './faces'
import { MOODS } from './moods'

const everyone = Object.keys(CAST) as Who[]
/** Nothing can be drawn in a test, so the faces stay empty. */
const make = (who: Who) => new Creature(who, { x: 0, z: -1 }, 0, () => new Texture())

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

test('stg-03 no creature is wider than its seat allows, whatever it does', () => {
  const tooWide: string[] = []
  for (const who of everyone) {
    for (const mood of MOODS) {
      const one = make(who)
      let widest = 0
      for (let time = 0; time < 12; time += 0.25) {
        const turn = [0, 1.25, -1.25][Math.floor(time / 4)]! // also while it looks to a side
        one.live({ time, mood, talking: true, moves: true, blinks: true }, turn, 0.25)
        one.group.updateMatrixWorld(true)
        widest = Math.max(widest, new Box3().setFromObject(one.group, true).getSize(new Vector3()).x)
      }
      if (widest >= 1.1) tooWide.push(`${who} ${mood} ${widest.toFixed(3)}`)
    }
  }
  expect(tooWide).toEqual([])
}, 60_000)

test('stg-07 every creature stays within its share of the triangles', () => {
  for (const who of everyone) {
    const count = triangles(make(who).group)
    expect(count, who).toBeGreaterThan(1000)
    expect(count, who).toBeLessThan(15_000)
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
function shadow(who: Who): Set<number> {
  const { group } = make(who)
  group.rotation.set(0, 0, 0)
  group.updateMatrixWorld(true)
  const corners: Vector3[] = []
  group.traverse((one) => {
    if (!(one instanceof Mesh)) return
    const points = one.geometry.getAttribute('position')
    const order = one.geometry.index
    for (let i = 0; i < (order ?? points).count; i++) {
      corners.push(new Vector3().fromBufferAttribute(points, order ? order.getX(i) : i).applyMatrix4(one.matrixWorld))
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
  const heads = everyone.map((who) => [who, shadow(who)] as const)
  for (const [i, [one, a]] of heads.entries()) {
    for (const [other, b] of heads.slice(i + 1)) {
      const both = [...a].filter((pixel) => b.has(pixel)).length
      const alike = both / (a.size + b.size - both)
      expect(alike, `${one} and ${other}`).toBeLessThan(0.85)
    }
  }
})
